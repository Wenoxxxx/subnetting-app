//! FLSM (equal-size) subnetting for IPv4.

use crate::network::{describe_network, parse_network, Ipv4Net, Network, SubnetInfo};
use std::net::Ipv4Addr;

/// Maximum prefix growth guarded in one split (matches IPv6 limit).
pub const MAX_SPLIT_BITS: u8 = 16;

/// Split IPv4 network into equal-size subnets.
/// Caller provides exactly one of `new_prefix` or `subnet_count`.
pub fn calculate_flsm(
    network_cidr: &str,
    new_prefix: Option<i64>,
    subnet_count: Option<i64>,
) -> Result<Vec<SubnetInfo>, String> {
    let base = match parse_network(network_cidr)? {
        Network::V4(net) => net,
        Network::V6(_) => {
            return Err(format!(
                "FLSM expects an IPv4 network, got '{network_cidr}'."
            ))
        }
    };
    let target_prefix = resolve_target_prefix(base, new_prefix, subnet_count)?;
    let diff = (target_prefix - base.prefix) as usize;
    let count = 1u64 << diff;
    let size = 1u64 << (32 - target_prefix);
    let base_start = base.network_u32() as u64;

    let mut results = Vec::with_capacity(count as usize);
    for index in 0..count {
        let net_start = base_start + index * size;
        let network_u32 = net_start as u32;
        let broadcast_u32 = (net_start + size - 1) as u32;
        let subnet = Ipv4Net {
            network: Ipv4Addr::from(network_u32),
            prefix: target_prefix,
            broadcast: Ipv4Addr::from(broadcast_u32),
            num_addresses: size,
        };
        results.push(describe_network(Network::V4(subnet), None));
    }
    Ok(results)
}

fn resolve_target_prefix(
    base: Ipv4Net,
    new_prefix: Option<i64>,
    subnet_count: Option<i64>,
) -> Result<u8, String> {
    match (new_prefix, subnet_count) {
        (None, None) | (Some(_), Some(_)) => {
            return Err("Provide exactly one of new_prefix or subnet_count.".to_string())
        }
        (Some(prefix), None) => resolve_new_prefix(base, prefix),
        (None, Some(count)) => resolve_subnet_count(base, count),
    }
}

fn resolve_new_prefix(base: Ipv4Net, new_prefix: i64) -> Result<u8, String> {
    if !(0..=32).contains(&new_prefix) {
        return Err(format!("new_prefix must be 0-32, got {new_prefix}."));
    }
    let prefix = new_prefix as u8;
    if prefix < base.prefix {
        return Err(format!(
            "new_prefix /{prefix} cannot be shorter than base /{}.",
            base.prefix
        ));
    }
    if prefix - base.prefix > MAX_SPLIT_BITS {
        let count = 1u64 << (prefix - base.prefix);
        return Err(format!(
            "Split /{} -> /{prefix} would create {count} subnets; limit prefix growth to {MAX_SPLIT_BITS} bits.",
            base.prefix
        ));
    }
    Ok(prefix)
}

fn resolve_subnet_count(base: Ipv4Net, subnet_count: i64) -> Result<u8, String> {
    if subnet_count < 1 {
        return Err(format!(
            "subnet_count must be a positive integer, got {subnet_count}."
        ));
    }
    let count = subnet_count as u64;
    let bits_needed = if count <= 1 { 0 } else { 64 - (count - 1).leading_zeros() };
    let target = base.prefix as u64 + bits_needed as u64;
    if target > 32 {
        return Err(format!(
            "Cannot fit {count} subnets inside {}: needs /{target}.",
            base_display(base)
        ));
    }
    let target = target as u8;
    if target - base.prefix > MAX_SPLIT_BITS {
        let created = 1u64 << (target - base.prefix);
        return Err(format!(
            "Split /{} -> /{target} would create {created} subnets; limit prefix growth to {MAX_SPLIT_BITS} bits.",
            base.prefix
        ));
    }
    Ok(target)
}

fn base_display(base: Ipv4Net) -> String {
    format!("{}/{}", base.network, base.prefix)
}
