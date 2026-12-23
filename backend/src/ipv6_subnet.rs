//! IPv6 subnetting (equal-size splits).

use crate::network::{describe_network, parse_network, Ipv6Net, Network, SubnetInfo};
use std::net::Ipv6Addr;

/// Maximum prefix growth guarded in one split (2^16 max subnets).
pub const MAX_IPV6_SPLIT_BITS: u8 = 16;

/// Split IPv6 network into equal-size subnets.
pub fn calculate_ipv6_subnets(
    network_cidr: &str,
    new_prefix: i64,
) -> Result<Vec<SubnetInfo>, String> {
    let base = match parse_network(network_cidr)? {
        Network::V6(net) => net,
        Network::V4(_) => {
            return Err(format!(
                "Expected IPv6 network, got '{network_cidr}'."
            ))
        }
    };
    if !(0..=128).contains(&new_prefix) {
        return Err(format!("new_prefix must be 0-128, got {new_prefix}."));
    }
    let new_prefix = new_prefix as u8;
    if new_prefix < base.prefix {
        return Err(format!(
            "new_prefix /{new_prefix} cannot be shorter than base /{}.",
            base.prefix
        ));
    }
    let diff = new_prefix - base.prefix;
    if diff > MAX_IPV6_SPLIT_BITS {
        let count = 1u128 << diff;
        return Err(format!(
            "Split /{} -> /{new_prefix} would create {count} subnets; limit prefix growth to {MAX_IPV6_SPLIT_BITS} bits.",
            base.prefix
        ));
    }
    if new_prefix == 0 {
        // /0 contains 2^128 addresses: a single subnet, handled without shift overflow.
        return Ok(vec![describe_network(Network::V6(base), None)]);
    }

    let count = 1u64 << diff;
    let size = 1u128 << (128 - new_prefix);
    let mut results = Vec::with_capacity(count as usize);
    for index in 0..count {
        let network_u128 = base.network_u128 + (index as u128) * size;
        let subnet = Ipv6Net {
            network: Ipv6Addr::from(network_u128),
            prefix: new_prefix,
            network_u128,
        };
        results.push(describe_network(Network::V6(subnet), None));
    }
    Ok(results)
}
