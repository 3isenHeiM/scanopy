//! A Proxmox VE node's bridges, read from `/nodes/{node}/network`, for
//! [`hypervisor::reach`](crate::daemon::discovery::integration::hypervisor::reach).

use std::collections::{BTreeMap, BTreeSet};

use crate::daemon::discovery::integration::hypervisor::reach::HypervisorBridge;

use super::types::NodeNetworkEntry;

/// The node's bridges, Linux and OVS. Other entries (NICs, bonds, VLANs) carry no guests.
pub fn node_bridges(entries: &[NodeNetworkEntry]) -> Vec<HypervisorBridge> {
    let by_name = entries.iter().map(|entry| (entry.iface.as_str(), entry)).collect();
    entries
        .iter()
        .filter(|e| e.bridge_ports.is_some() || e.ovs_ports.is_some())
        .map(|entry| {
            let mut paths = Vec::new();
            let mut path = vec![entry.iface.as_str()];
            let ports = lower_interfaces(entry);
            let uplinked = !ports.is_empty();
            for port in ports {
                collect_paths(port, &by_name, &mut path, &mut paths);
            }
            HypervisorBridge {
                iface: entry.iface.clone(),
                uplinked,
                addressed: entry.address.is_some() || entry.address6.is_some(),
                uplink_paths: paths,
            }
        })
        .collect()
}

fn lower_interfaces(entry: &NodeNetworkEntry) -> BTreeSet<&str> {
    [
        &entry.bridge_ports,
        &entry.ovs_ports,
        &entry.bond_slaves,
        &entry.ovs_bonds,
        &entry.vlan_raw_device,
    ]
    .into_iter()
    .filter_map(|value| value.as_deref())
    .flat_map(str::split_whitespace)
    .filter(|port| *port != "none")
    .collect()
}

fn collect_paths<'a>(
    iface: &'a str,
    entries: &BTreeMap<&'a str, &'a NodeNetworkEntry>,
    path: &mut Vec<&'a str>,
    paths: &mut Vec<Vec<String>>,
) {
    if path.contains(&iface) || path.len() > 16 || paths.len() >= 128 {
        return;
    }
    path.push(iface);
    let children = entries.get(iface).copied().map_or_else(BTreeSet::new, lower_interfaces);
    if children.is_empty() {
        paths.push(path[1..].iter().map(|iface| (*iface).to_owned()).collect());
    }
    for lower in children {
        collect_paths(lower, entries, path, paths);
    }
    path.pop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daemon::discovery::integration::proxmox::types::PveEnvelope;

    // Recorded from the `pve` lab node (PVE 8.4.21) with the discovery token.
    const NODE_NETWORK: &str = include_str!("../../../../tests/proxmox/pve84_node_network.json");

    /// The lab node's `vmbr0`, plus the two internal shapes the lab doesn't have: a bridge with no
    /// ports the node routes and NATs for (`vmbr1`, 10.10.10.1/24), and one with no ports and no
    /// node address (`vmbr2`).
    #[test]
    fn the_lab_bridges_read_as_uplinked_routed_and_isolated() {
        let mut entries: Vec<NodeNetworkEntry> =
            serde_json::from_str::<PveEnvelope<Vec<NodeNetworkEntry>>>(NODE_NETWORK)
                .unwrap()
                .data;
        entries.push(NodeNetworkEntry {
            iface: "vmbr1".to_string(),
            address: Some("10.10.10.1".to_string()),
            bridge_ports: Some("none".to_string()),
            ..Default::default()
        });
        entries.push(NodeNetworkEntry {
            iface: "vmbr2".to_string(),
            bridge_ports: Some(String::new()),
            ..Default::default()
        });
        let bridges = node_bridges(&entries);
        let by_name = |name: &str| bridges.iter().find(|b| b.iface == name).unwrap().clone();
        assert!(by_name("vmbr0").uplinked && by_name("vmbr0").addressed);
        assert!(!by_name("vmbr1").uplinked && by_name("vmbr1").addressed);
        assert!(!by_name("vmbr2").uplinked && !by_name("vmbr2").addressed);
        // A NIC is not a bridge.
        assert!(bridges.iter().all(|b| b.iface != "enp1s0"));
    }

    #[test]
    fn bridges_follow_vlan_and_bond_layers_without_looping() {
        let entries = [
            NodeNetworkEntry { iface: "vmbr0".into(), bridge_ports: Some("bond0.20 vmbr0".into()), ..Default::default() },
            NodeNetworkEntry { iface: "bond0.20".into(), vlan_raw_device: Some("bond0".into()), ..Default::default() },
            NodeNetworkEntry { iface: "bond0".into(), bond_slaves: Some("eno2 eno1".into()), ..Default::default() },
        ];
        assert_eq!(node_bridges(&entries)[0].uplink_paths, [
            ["bond0.20", "bond0", "eno1"],
            ["bond0.20", "bond0", "eno2"],
        ]);
    }
}
