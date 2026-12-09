use super::*;
use crate::server::interfaces::r#impl::base::if_type;
use std::collections::{BTreeMap, BTreeSet};

/// IF-MIB ifStackStatus, indexed by higher and lower ifIndex (RFC 2863).
const IF_STACK_STATUS: &str = "1.3.6.1.2.1.31.1.2.1.3";

#[derive(Default)]
pub(in super::super) struct LinkAggregations(BTreeMap<i32, BTreeSet<i32>>);

pub(in super::super) async fn query_link_aggregations<T: SnmpWalkTransport>(
    session: &mut T,
    ip: IpAddr,
    interfaces: &[IfTableEntry],
) -> Option<LinkAggregations> {
    let lags: BTreeSet<_> = interfaces
        .iter()
        .filter(|entry| entry.if_type == Some(if_type::IEEE8023AD_LAG))
        .map(|entry| entry.if_index)
        .collect();
    let mut groups = LinkAggregations::default();
    if lags.is_empty() {
        return Some(groups);
    }

    let result = tokio::time::timeout(
        super::super::SNMP_WALK_TIMEOUT,
        walk_subtree(session, ip, IF_STACK_STATUS, |suffix, status| {
            let [higher, lower] = suffix else { return };
            let (Ok(lag), Ok(member)) = (i32::try_from(*higher), i32::try_from(*lower)) else {
                return;
            };
            if lags.contains(&lag) && member > 0 && lag != member && value_to_i32(status) == Some(1) {
                groups.0.entry(lag).or_default().insert(member);
            }
        }),
    )
    .await;
    matches!(result, Ok(Ok(stop)) if stop.is_complete() && !stop.is_unsupported())
        .then_some(groups)
}

impl LinkAggregations {
    pub(in super::super) fn member_indexes(&self, aggregate: i32) -> Vec<i32> {
        self.0.get(&aggregate).into_iter().flatten().copied().collect()
    }

    /// Explicit aggregate VLANs take precedence. Infer missing ones only when every member agrees.
    pub(in super::super) fn infer_vlans(&self, memberships: &mut Vec<PortVlanMembership>) {
        let read = |index| {
            memberships.iter().find(|row| row.if_index == index).map(|row| {
                (row.native_vlan, row.tagged_vlans.iter().copied().collect::<BTreeSet<_>>())
            })
        };
        let inferred: Vec<_> = self.0.iter().filter_map(|(&lag, ports)| {
            if read(lag).is_some() {
                return None;
            }
            let mut ports = ports.iter().copied();
            let (native_vlan, tagged_vlans) = read(ports.next()?)?;
            let agreed = ports.all(|port| read(port).is_some_and(|(native, tagged)| {
                native == native_vlan && tagged == tagged_vlans
            }));
            agreed.then(|| PortVlanMembership {
                if_index: lag,
                native_vlan,
                tagged_vlans: tagged_vlans.into_iter().collect(),
            })
        }).collect();
        memberships.extend(inferred);
    }

    /// Show the logical uplink only when all members name one common LLDP chassis. The evidence
    /// identifies the peer device, so the aggregate points there without claiming a remote port.
    pub(in super::super) fn infer_neighbors(&self, neighbors: &mut Vec<LldpNeighbor>) {
        let inferred: Vec<_> = self.0.iter().filter_map(|(&lag, ports)| {
            if neighbors.iter().any(|entry| entry.local_port_index == lag) {
                return None;
            }
            let mut observed = ports.iter().map(|port| {
                let mut entries = neighbors.iter().filter(|entry| entry.local_port_index == *port);
                let entry = entries.next()?;
                (entries.next().is_none()
                    && entry.remote_chassis_id_subtype.is_some()
                    && entry
                        .remote_chassis_id_bytes
                        .as_ref()
                        .is_some_and(|id| !id.is_empty()))
                .then_some(entry)
            });
            let first = observed.next()??;
            if !observed.all(|entry| entry.is_some_and(|entry| {
                entry.remote_chassis_id_subtype == first.remote_chassis_id_subtype
                    && entry.remote_chassis_id_bytes == first.remote_chassis_id_bytes
            })) {
                return None;
            }
            Some(LldpNeighbor {
                local_port_index: lag,
                remote_port_id_subtype: None,
                remote_port_id_bytes: None,
                remote_port_desc: None,
                ..first.clone()
            })
        }).collect();
        neighbors.extend(inferred);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn membership(if_index: i32, tagged_vlans: &[u16]) -> PortVlanMembership {
        PortVlanMembership {
            if_index,
            native_vlan: Some(1),
            tagged_vlans: tagged_vlans.to_vec(),
        }
    }

    #[test]
    fn aggregate_vlans_require_agreement_and_preserve_explicit_reports() {
        let groups = LinkAggregations(BTreeMap::from([(10, BTreeSet::from([1, 2]))]));

        let mut incomplete = vec![membership(1, &[2, 3])];
        groups.infer_vlans(&mut incomplete);
        assert_eq!(incomplete.len(), 1);

        let mut conflict = vec![membership(1, &[2, 3]), membership(2, &[2])];
        groups.infer_vlans(&mut conflict);
        assert_eq!(conflict.len(), 2);

        let mut agreed = vec![membership(1, &[2, 3]), membership(2, &[3, 2])];
        groups.infer_vlans(&mut agreed);
        assert_eq!(agreed[2].if_index, 10);
        assert_eq!(agreed[2].tagged_vlans, [2, 3]);

        agreed[2].tagged_vlans = vec![4];
        groups.infer_vlans(&mut agreed);
        assert_eq!(agreed.len(), 3);
        assert_eq!(agreed[2].tagged_vlans, [4]);
    }
}
