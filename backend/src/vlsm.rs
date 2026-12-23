//! VLSM (variable-size) allocation for IPv4.

use crate::network::{describe_network, parse_network, Ipv4Net, Network, SubnetInfo};
use std::net::Ipv4Addr;

/// One allocation request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlsmRequirement {
    pub name: String,
    pub hosts_needed: u64,
}

/// Smallest prefix length fitting `hosts_needed` usable hosts.
/// Accounts for network+broadcast overhead, with /31 and /32 specials.
pub fn prefix_for_hosts(hosts_needed: u64) -> Result<u8, String> {
    if hosts_needed < 1 {
        return Err(format!(
            "hosts_needed must be >= 1, got {hosts_needed}."
        ));
    }
    if hosts_needed == 1 {
        return Ok(32);
    }
    if hosts_needed == 2 {
        return Ok(31);
    }
    let total = hosts_needed
        .checked_add(2)
        .ok_or_else(|| format!("hosts_needed {hosts_needed} is too large for IPv4."))?;
    let host_bits = 64 - (total - 1).leading_zeros();
    if host_bits > 32 {
        return Err(format!(
            "hosts_needed {hosts_needed} is too large for IPv4."
        ));
    }
    Ok((32 - host_bits) as u8)
}

/// Allocate subnets largest-first inside base network.
pub fn calculate_vlsm(
    base_cidr: &str,
    requirements: &[VlsmRequirement],
) -> Result<Vec<SubnetInfo>, String> {
    let base = match parse_network(base_cidr)? {
        Network::V4(net) => net,
        Network::V6(_) => {
            return Err(format!(
                "VLSM expects an IPv4 base network, got '{base_cidr}'."
            ))
        }
    };
    if requirements.is_empty() {
        return Err("At least one VLSM requirement is needed.".to_string());
    }
    // Largest first minimizes fragmentation; stable sort keeps input order on ties.
    let mut ordered = requirements.to_vec();
    ordered.sort_by(|a, b| b.hosts_needed.cmp(&a.hosts_needed));

    let base_start = base.network_u32() as u64;
    let base_size = base.num_addresses;
    let base_end = base_start + base_size;
    let mut cursor = base_start;
    let mut results = Vec::with_capacity(ordered.len());

    for req in &ordered {
        let prefix = prefix_for_hosts(req.hosts_needed)?;
        let size = 1u64 << (32 - prefix);
        let offset = cursor - base_start;
        let remainder = offset % size;
        if remainder != 0 {
            cursor += size - remainder;
        }
        if cursor + size > base_end {
            return Err(format!(
                "Insufficient space in {}: '{}' needs /{prefix} ({size} addresses).",
                base_display(base),
                req.name
            ));
        }
        let network_u32 = cursor as u32;
        let broadcast_u32 = (cursor + size - 1) as u32;
        let subnet = Ipv4Net {
            network: Ipv4Addr::from(network_u32),
            prefix,
            broadcast: Ipv4Addr::from(broadcast_u32),
            num_addresses: size,
        };
        results.push(describe_network(Network::V4(subnet), Some(req.name.clone())));
        cursor += size;
    }
    Ok(results)
}

fn base_display(base: Ipv4Net) -> String {
    format!("{}/{}", base.network, base.prefix)
}
