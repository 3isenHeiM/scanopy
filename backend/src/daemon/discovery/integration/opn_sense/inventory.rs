use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use cidr::IpInet;
use mac_address::MacAddress;
use serde::Deserialize;
use serde::de::IgnoredAny;
use uuid::Uuid;

use crate::daemon::discovery::service::ops::HostData;
use crate::server::interfaces::r#impl::base::{
    IfAdminStatus, IfOperStatus, Interface, InterfaceBase, InterfaceDataComplete, if_type,
};
use crate::server::ip_addresses::r#impl::base::{IPAddress, MacEvidence, MacEvidenceValue};
use crate::server::lldp::is_usable_identity_address;
use crate::server::services::r#impl::patterns::ClientProbe;
use crate::server::shared::attribution::AttributeSource;
use crate::server::shared::storage::traits::Storable;
use crate::server::shared::types::entities::EntitySource;
use crate::server::subnets::r#impl::base::{
    Subnet, SubnetBase, SubnetCidr, SubnetCidrValue, SubnetName,
};
use crate::server::subnets::r#impl::inference::is_inferrable_space;

use super::super::{
    CollectionShortfall, Completeness, InterfaceSource, ReportedRange, ShortfallCause,
    held_subnets, place_reported_range,
};

const SOURCE: AttributeSource = AttributeSource::Probe(ClientProbe::OpnSense);

/// The overview API returns the first page (up to 9999 rows) and the total on an unfiltered GET.
#[derive(Deserialize)]
pub(super) struct InterfaceInventory {
    total: usize,
    rows: Vec<InventoryRow>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum InventoryRow {
    Interface(InterfaceRow),
    Invalid(IgnoredAny),
}

#[derive(Deserialize)]
struct InterfaceRow {
    device: String,
    description: Option<String>,
    enabled: Option<bool>,
    status: Option<String>,
    is_physical: Option<bool>,
    macaddr: Option<String>,
    vlan_tag: Option<IgnoredAny>,
    vlan: Option<IgnoredAny>,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    ipv4: Vec<InterfaceAddress>,
    #[serde(default)]
    ipv6: Vec<InterfaceAddress>,
}

#[derive(Deserialize)]
struct InterfaceAddress {
    ipaddr: String,
    // Assigned interfaces use "address/prefix"; unassigned devices use the raw ifconfig shape.
    subnetbits: Option<u8>,
    // CARP virtual addresses can be shared by two firewalls.
    vhid: Option<IgnoredAny>,
    #[serde(default)]
    tentative: bool,
    #[serde(default)]
    detached: bool,
}

impl InterfaceAddress {
    fn address(&self) -> Option<IpInet> {
        match self.subnetbits {
            Some(prefix) => IpInet::new(self.ipaddr.parse().ok()?, prefix).ok(),
            None => self.ipaddr.parse().ok(),
        }
    }
}

impl InterfaceInventory {
    pub(super) fn apply(
        &self,
        host_data: &mut HostData,
        interface_source: InterfaceSource,
        known_subnets: &[Subnet],
    ) -> Completeness {
        let site_id = host_data.host.base.site_id;
        let mut held = held_subnets(known_subnets, None);
        let mut address_ids: HashMap<IpAddr, Uuid> = host_data
            .ip_addresses
            .iter()
            .map(|record| (record.base.ip_address, record.id))
            .collect();
        let mut interfaces = Vec::new();
        let mut names = HashSet::new();
        let mut collected = 0;
        for row in &self.rows {
            let InventoryRow::Interface(row) = row else {
                continue;
            };
            if row.device.trim().is_empty() || !names.insert(row.device.as_str()) {
                continue;
            }
            let mut interface = row.to_interface(site_id);
            let mut row_valid = true;
            for entry in row.ipv4.iter().chain(&row.ipv6) {
                if entry.vhid.is_some() || entry.tentative || entry.detached {
                    continue;
                }
                let Some(address) = entry.address() else {
                    row_valid = false;
                    continue;
                };
                let ip = address.address();
                if !is_usable_identity_address(&ip) {
                    continue;
                }
                interface.base.ip_configured = true;
                let range = address.network();
                let host_prefix = if ip.is_ipv4() { 32 } else { 128 };
                if (1..host_prefix).contains(&range.network_length())
                    && is_inferrable_space(&range.first_address())
                    && is_inferrable_space(&range.last_address())
                {
                    match place_reported_range(&range, ip, &held) {
                        ReportedRange::New => {
                            let subnet = Subnet::new(SubnetBase {
                                cidr: SubnetCidr::new(SubnetCidrValue(range), SOURCE),
                                name: SubnetName::unattributed(range.to_string()),
                                site_id,
                                source: EntitySource::Discovery,
                                ..Default::default()
                            });
                            held.push(subnet.clone());
                            host_data.add_subnet(subnet);
                        }
                        ReportedRange::Held(_) => {}
                        ReportedRange::Unplaced => continue,
                    }
                }
                let id = address_ids.get(&ip).copied().or_else(|| {
                    let record = IPAddress::discovered(site_id, &held, ip, SOURCE, None, None, 0)?;
                    let id = record.id;
                    address_ids.insert(ip, id);
                    host_data.add_ip_address(record);
                    Some(id)
                });
                if interface.base.ip_address_id.is_none() {
                    interface.base.ip_address_id = id;
                }
            }
            interfaces.push(interface);
            if row_valid {
                collected += 1;
            }
        }

        // The API omits some system interfaces and supplies no LLDP, CDP, FDB or port membership.
        host_data.contribute_interfaces(
            interface_source,
            interfaces,
            false,
            InterfaceDataComplete::none(),
        );
        let expected = self.total.max(self.rows.len());
        if collected == expected {
            Completeness::Complete
        } else {
            Completeness::Partial(CollectionShortfall::new(
                "OPNsense interfaces",
                collected,
                expected,
                ShortfallCause::ReadFailed,
            ))
        }
    }
}

impl InterfaceRow {
    fn to_interface(&self, site_id: Uuid) -> Interface {
        let mac_address = self
            .macaddr
            .as_deref()
            .and_then(|mac| mac.parse::<MacAddress>().ok())
            .filter(|mac| mac.bytes() != [0; 6])
            .map(|mac| MacEvidence::new(MacEvidenceValue(mac), SOURCE));
        let if_type = if self.flags.iter().any(|flag| flag == "loopback") {
            Some(if_type::SOFTWARE_LOOPBACK)
        } else if self.vlan_tag.is_some() || self.vlan.is_some() {
            Some(if_type::L2_VLAN)
        } else if self.is_physical == Some(false) {
            Some(if_type::PROP_VIRTUAL)
        } else {
            None
        };
        let admin_status = self.enabled.map(|enabled| {
            if enabled {
                IfAdminStatus::Up
            } else {
                IfAdminStatus::Down
            }
        });
        let oper_status = match self.status.as_deref() {
            Some("up" | "active" | "running") => Some(IfOperStatus::Up),
            Some("down" | "no carrier") => Some(IfOperStatus::Down),
            _ => None,
        };
        Interface::new(InterfaceBase {
            site_id,
            if_name: Some(self.device.clone()),
            if_descr: self.description.clone(),
            if_type,
            admin_status,
            oper_status,
            mac_address,
            interface_source: SOURCE,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::credentials::r#impl::mapping::CredentialQueryPayloadDiscriminants;
    use crate::server::credentials::r#impl::types::{CredentialIntegration, InterfaceViewScope};
    use crate::server::hosts::r#impl::base::{Host, HostBase};

    fn inventory() -> InterfaceInventory {
        serde_json::from_str(include_str!("fixtures/interfaces.json")).unwrap()
    }

    fn source() -> InterfaceSource {
        InterfaceSource {
            credential: CredentialQueryPayloadDiscriminants::OpnSense,
            scope: CredentialIntegration::OpnSense.interface_view_scope(),
        }
    }

    fn host_data() -> HostData {
        HostData::new(
            Host::new(HostBase::default()),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
    }

    #[test]
    fn opnsense_inventory_preserves_identity_on_repeat() {
        let mut host = host_data();
        let inventory = inventory();
        let management = IPAddress::discovered(
            host.host.base.site_id,
            &[],
            "10.44.0.1".parse().unwrap(),
            AttributeSource::Unspecified,
            None,
            None,
            0,
        )
        .unwrap();
        let management_id = management.id;
        host.add_ip_address(management);
        assert!(matches!(
            inventory.apply(&mut host, source(), &[]),
            Completeness::Complete
        ));

        assert_eq!(host.interfaces.len(), 4);
        assert_eq!(host.interfaces[0].base.ip_address_id, Some(management_id));
        assert_eq!(host.interfaces[1].base.if_type, Some(if_type::L2_VLAN));
        assert!(host.interfaces[3].base.mac_address.is_none());
        assert!(!host.interfaces_complete);
        assert_eq!(host.interface_data_complete, InterfaceDataComplete::none());
        let ranges: HashSet<_> = host
            .subnets
            .iter()
            .map(|s| s.base.cidr.to_string())
            .collect();
        assert_eq!(
            ranges,
            ["10.44.0.0/24", "10.44.20.0/24", "fd44::/64"]
                .map(str::to_string)
                .into()
        );
        let mut addresses: Vec<_> = host
            .ip_addresses
            .iter()
            .map(|a| a.base.ip_address.to_string())
            .collect();
        addresses.sort();
        assert_eq!(addresses, ["10.44.0.1", "10.44.20.1", "fd44::1"]);

        let subnets = host.subnets.clone();
        let address_ids: Vec<_> = host.ip_addresses.iter().map(|a| a.id).collect();
        inventory.apply(&mut host, source(), &subnets);
        assert_eq!(host.subnets.len(), 3);
        assert_eq!(host.interfaces.len(), 4);
        assert_eq!(
            host.ip_addresses.iter().map(|a| a.id).collect::<Vec<_>>(),
            address_ids
        );
    }

    #[test]
    fn opnsense_partial_inventory_preserves_other_sources() {
        let mut host = host_data();
        let existing = Interface::new(InterfaceBase {
            if_name: Some("igc0".into()),
            if_alias: Some("existing SNMP alias".into()),
            ..Default::default()
        });
        host.contribute_interfaces(
            InterfaceSource {
                credential: CredentialQueryPayloadDiscriminants::Snmp,
                scope: InterfaceViewScope::FullIfTable,
            },
            vec![existing],
            true,
            InterfaceDataComplete::default(),
        );
        let partial: InterfaceInventory = serde_json::from_str(r#"{
            "total":4,"rows":[{"device":"igc0"},{"device":"vlan01","ipv4":[{"ipaddr":"invalid"}]},{}]
        }"#).unwrap();
        let Completeness::Partial(shortfall) = partial.apply(&mut host, source(), &[]) else {
            panic!("expected a partial inventory");
        };
        assert_eq!((shortfall.collected, shortfall.expected), (1, 4));
        assert_eq!(host.interfaces.len(), 2);
        assert!(
            host.interfaces
                .iter()
                .any(|i| i.base.if_alias.as_deref() == Some("existing SNMP alias"))
        );
        assert!(!host.interfaces_complete);
        assert_eq!(host.interface_data_complete, InterfaceDataComplete::none());
    }

    #[test]
    fn opnsense_prefixes_respect_held_subnets_and_private_address_space() {
        let mut host = host_data();
        let known = Subnet::new(SubnetBase {
            cidr: SubnetCidr::new(
                SubnetCidrValue("10.44.0.0/16".parse().unwrap()),
                AttributeSource::Unspecified,
            ),
            site_id: host.host.base.site_id,
            ..Default::default()
        });
        let inventory: InterfaceInventory = serde_json::from_str(
            r#"{"total":2,"rows":[
                {"device":"igc0","ipv4":[{"ipaddr":"10.44.0.1/24"}]},
                {"device":"igc1","ipv4":[{"ipaddr":"172.16.0.1/8"}]}
            ]}"#,
        )
        .unwrap();
        let known_id = known.id;
        inventory.apply(&mut host, source(), &[known]);
        assert!(host.subnets.is_empty());
        assert_eq!(host.ip_addresses[0].base.subnet_id, known_id);
    }
}
