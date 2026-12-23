//! Shared types and helpers for subnet calculations.

use serde::{Serialize, Serializer};
use serde_json::value::RawValue;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

/// Exact JSON number for usable counts (IPv6 /0 exceeds u128).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsableCount(String);

impl UsableCount {
    pub fn new(value: impl ToString) -> Self {
        Self(value.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Serialize for UsableCount {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let raw = RawValue::from_string(self.0.clone()).map_err(serde::ser::Error::custom)?;
        raw.serialize(serializer)
    }
}

/// Single calculated subnet row for table display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubnetInfo {
    pub network_address: String,
    pub prefix_length: u8,
    pub subnet_mask: Option<String>,
    pub first_usable: Option<String>,
    pub last_usable: Option<String>,
    pub broadcast_address: Option<String>,
    pub usable_count: UsableCount,
    pub name: Option<String>,
}

/// Parsed IPv4 network (host bits already masked off).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4Net {
    pub network: Ipv4Addr,
    pub prefix: u8,
    pub broadcast: Ipv4Addr,
    pub num_addresses: u64,
}

impl Ipv4Net {
    pub fn network_u32(&self) -> u32 {
        u32::from(self.network)
    }

    pub fn broadcast_u32(&self) -> u32 {
        u32::from(self.broadcast)
    }
}

/// Parsed IPv6 network (host bits already masked off).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv6Net {
    pub network: Ipv6Addr,
    pub prefix: u8,
    pub network_u128: u128,
}

/// Either address family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    V4(Ipv4Net),
    V6(Ipv6Net),
}

/// Parse CIDR string. Host bits are allowed and masked off (`strict=False`).
pub fn parse_network(cidr: &str) -> Result<Network, String> {
    let trimmed = cidr.trim();
    if trimmed.is_empty() {
        return Err("Network CIDR is required, e.g. '192.168.1.0/24'.".to_string());
    }
    let (addr_part, prefix_part) = match trimmed.split_once('/') {
        Some((addr, prefix)) => (addr, Some(prefix)),
        None => (trimmed, None),
    };

    if let Ok(addr) = Ipv4Addr::from_str(addr_part) {
        return parse_ipv4(addr, prefix_part, cidr).map(Network::V4);
    }
    if let Ok(addr) = Ipv6Addr::from_str(addr_part) {
        return parse_ipv6(addr, prefix_part, cidr).map(Network::V6);
    }
    Err(format!(
        "Invalid network '{cidr}': '{addr_part}' is not a valid IPv4 or IPv6 address."
    ))
}

fn parse_ipv4(addr: Ipv4Addr, prefix_part: Option<&str>, original: &str) -> Result<Ipv4Net, String> {
    let prefix = match prefix_part {
        None => 32,
        Some(raw) => parse_ipv4_prefix(raw, original)?,
    };
    let addr_u32 = u32::from(addr);
    let root_mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
    let network_u32 = addr_u32 & root_mask;
    let broadcast_u32 = network_u32 | !root_mask;
    Ok(Ipv4Net {
        network: Ipv4Addr::from(network_u32),
        prefix,
        broadcast: Ipv4Addr::from(broadcast_u32),
        num_addresses: 1u64 << (32 - prefix),
    })
}

fn parse_ipv4_prefix(raw: &str, original: &str) -> Result<u8, String> {
    let raw = raw.trim();
    if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
        let value = raw
            .parse::<u32>()
            .map_err(|_| format!("Invalid network '{original}': prefix '{raw}' is out of range."))?;
        if value > 32 {
            return Err(format!(
                "Invalid network '{original}': IPv4 prefix must be 0-32, got {value}."
            ));
        }
        return Ok(value as u8);
    }
    // Accept dotted IPv4 netmasks, e.g. /255.255.255.0.
    if let Ok(mask_addr) = Ipv4Addr::from_str(raw) {
        let mask = u32::from(mask_addr);
        let inverted = !mask;
        if inverted & inverted.wrapping_add(1) == 0 {
            return Ok(mask.leading_ones() as u8);
        }
        return Err(format!(
            "Invalid network '{original}': netmask '{raw}' is not contiguous."
        ));
    }
    Err(format!(
        "Invalid network '{original}': invalid prefix '{raw}'."
    ))
}

fn parse_ipv6(addr: Ipv6Addr, prefix_part: Option<&str>, original: &str) -> Result<Ipv6Net, String> {
    let prefix = match prefix_part {
        None => 128,
        Some(raw) => {
            let raw = raw.trim();
            let value = raw.parse::<u16>().map_err(|_| {
                format!("Invalid network '{original}': invalid IPv6 prefix '{raw}'.")
            })?;
            if value > 128 {
                return Err(format!(
                    "Invalid network '{original}': IPv6 prefix must be 0-128, got {value}."
                ));
            }
            value as u8
        }
    };
    let addr_u128 = u128::from(addr);
    let root_mask = if prefix == 0 { 0 } else { u128::MAX << (128 - prefix) };
    let network_u128 = addr_u128 & root_mask;
    Ok(Ipv6Net {
        network: Ipv6Addr::from(network_u128),
        prefix,
        network_u128,
    })
}

/// Build SubnetInfo for one network.
pub fn describe_network(net: Network, name: Option<String>) -> SubnetInfo {
    match net {
        Network::V4(v4) => describe_ipv4(v4, name),
        Network::V6(v6) => describe_ipv6(v6, name),
    }
}

fn describe_ipv4(net: Ipv4Net, name: Option<String>) -> SubnetInfo {
    let mask = if net.prefix == 0 { 0 } else { u32::MAX << (32 - net.prefix) };
    let network_u32 = net.network_u32();
    let broadcast_u32 = net.broadcast_u32();
    let mask_string = Ipv4Addr::from(mask).to_string();
    let network_string = net.network.to_string();

    if net.prefix == 32 {
        // Single-host: address itself is usable, no broadcast range.
        return SubnetInfo {
            network_address: network_string.clone(),
            prefix_length: net.prefix,
            subnet_mask: Some(mask_string),
            first_usable: Some(network_string.clone()),
            last_usable: Some(network_string),
            broadcast_address: None,
            usable_count: UsableCount::new(1),
            name,
        };
    }
    if net.prefix == 31 {
        // RFC 3021 point-to-point: both addresses usable, no broadcast.
        return SubnetInfo {
            network_address: network_string.clone(),
            prefix_length: net.prefix,
            subnet_mask: Some(mask_string),
            first_usable: Some(network_string),
            last_usable: Some(net.broadcast.to_string()),
            broadcast_address: None,
            usable_count: UsableCount::new(2),
            name,
        };
    }
    SubnetInfo {
        network_address: network_string,
        prefix_length: net.prefix,
        subnet_mask: Some(mask_string),
        first_usable: Some(Ipv4Addr::from(network_u32 + 1).to_string()),
        last_usable: Some(Ipv4Addr::from(broadcast_u32 - 1).to_string()),
        broadcast_address: Some(net.broadcast.to_string()),
        usable_count: UsableCount::new(net.num_addresses - 2),
        name,
    }
}

fn ipv6_last_usable(net: Ipv6Net) -> Ipv6Addr {
    let last = if net.prefix == 0 {
        u128::MAX
    } else {
        net.network_u128 + (1u128 << (128 - net.prefix)) - 1
    };
    Ipv6Addr::from(last)
}

fn ipv6_usable_count(net: Ipv6Net) -> UsableCount {
    if net.prefix == 0 {
        // 2^128 does not fit in u128; keep exact decimal for JSON output.
        return UsableCount::new("340282366920938463463374607431768211456");
    }
    UsableCount::new(1u128 << (128 - net.prefix))
}

fn describe_ipv6(net: Ipv6Net, name: Option<String>) -> SubnetInfo {
    // IPv6 has no broadcast; every address is usable.
    SubnetInfo {
        network_address: net.network.to_string(),
        prefix_length: net.prefix,
        subnet_mask: None,
        first_usable: Some(net.network.to_string()),
        last_usable: Some(ipv6_last_usable(net).to_string()),
        broadcast_address: None,
        usable_count: ipv6_usable_count(net),
        name,
    }
}

/// Return nth usable IP (1-indexed) inside usable range.
pub fn nth_usable_ip(cidr: &str, n: i64) -> Result<String, String> {
    if n < 1 {
        return Err(format!("Position n must be a positive integer, got {n}."));
    }
    let n = n as u128;
    match parse_network(cidr)? {
        Network::V4(net) => nth_usable_ipv4(cidr, net, n),
        Network::V6(net) => nth_usable_ipv6(cidr, net, n),
    }
}

fn nth_usable_ipv4(cidr: &str, net: Ipv4Net, n: u128) -> Result<String, String> {
    let count_from_prefix = if net.prefix <= 30 {
        net.num_addresses - 2
    } else {
        net.num_addresses
    };
    if n > count_from_prefix as u128 {
        return Err(format!(
            "Position {n} out of range: subnet '{cidr}' has {count_from_prefix} usable addresses."
        ));
    }
    let network = net.network_u32() as u128;
    let offset = if net.prefix == 32 {
        0
    } else if net.prefix == 31 {
        n - 1
    } else {
        n
    };
    Ok(Ipv4Addr::from((network + offset) as u32).to_string())
}

fn nth_usable_ipv6(cidr: &str, net: Ipv6Net, n: u128) -> Result<String, String> {
    if net.prefix > 0 {
        let usable = 1u128 << (128 - net.prefix);
        if n > usable {
            return Err(format!(
                "Position {n} out of range: subnet '{cidr}' has {usable} usable addresses."
            ));
        }
    }
    Ok(Ipv6Addr::from(net.network_u128 + (n - 1)).to_string())
}
