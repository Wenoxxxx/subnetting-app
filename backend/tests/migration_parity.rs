//! Parity tests carried over from the Python backend plus CLI protocol tests.

use serde_json::{json, Value};
use subnet_cli::ipv4_flsm::calculate_flsm;
use subnet_cli::ipv6_subnet::calculate_ipv6_subnets;
use subnet_cli::network::{describe_network, nth_usable_ip, parse_network, Network};
use subnet_cli::vlsm::{calculate_vlsm, prefix_for_hosts, VlsmRequirement};
use subnet_cli::handle_request;

fn req(value: Value) -> Value {
    handle_request(&value)
}

#[test]
fn flsm_split_24_into_26s() {
    let result = calculate_flsm("192.168.1.0/24", Some(26), None).unwrap();
    assert_eq!(result.len(), 4);
    assert_eq!(result[0].network_address, "192.168.1.0");
    assert_eq!(result[1].network_address, "192.168.1.64");
    assert_eq!(result[0].subnet_mask.as_deref(), Some("255.255.255.192"));
    assert_eq!(result[0].first_usable.as_deref(), Some("192.168.1.1"));
    assert_eq!(result[0].last_usable.as_deref(), Some("192.168.1.62"));
    assert_eq!(result[0].broadcast_address.as_deref(), Some("192.168.1.63"));
    assert_eq!(result[0].usable_count.as_str(), "62");
}

#[test]
fn flsm_split_by_count_rounds_up() {
    let result = calculate_flsm("10.0.0.0/24", None, Some(4)).unwrap();
    assert_eq!(result.len(), 4);
    assert_eq!(result[0].prefix_length, 26);

    let rounded = calculate_flsm("10.0.0.0/24", None, Some(5)).unwrap();
    assert_eq!(rounded.len(), 8);
}

#[test]
fn flsm_rejects_both_or_neither_option() {
    assert!(calculate_flsm("10.0.0.0/24", None, None).is_err());
    assert!(calculate_flsm("10.0.0.0/24", Some(26), Some(4)).is_err());
}

#[test]
fn flsm_rejects_shorter_prefix_and_bad_cidr() {
    assert!(calculate_flsm("10.0.0.0/24", Some(16), None).is_err());
    assert!(calculate_flsm("not-an-ip", Some(26), None).is_err());
}

#[test]
fn flsm_guards_against_huge_generation() {
    assert!(calculate_flsm("10.0.0.0/8", Some(25), None).is_err());
    assert_eq!(calculate_flsm("0.0.0.0/0", None, Some(1)).unwrap().len(), 1);
}

#[test]
fn describe_slash32_and_slash31() {
    let Network::V4(net32) = parse_network("10.0.0.5/32").unwrap() else {
        panic!("expected IPv4");
    };
    let info32 = describe_network(Network::V4(net32), None);
    assert_eq!(info32.usable_count.as_str(), "1");
    assert_eq!(info32.first_usable.as_deref(), Some("10.0.0.5"));
    assert!(info32.broadcast_address.is_none());

    let Network::V4(net31) = parse_network("10.0.0.0/31").unwrap() else {
        panic!("expected IPv4");
    };
    let info31 = describe_network(Network::V4(net31), None);
    assert_eq!(info31.usable_count.as_str(), "2");
    assert_eq!(info31.first_usable.as_deref(), Some("10.0.0.0"));
    assert_eq!(info31.last_usable.as_deref(), Some("10.0.0.1"));
}

#[test]
fn parse_masks_host_bits_and_accepts_netmask() {
    let Network::V4(net) = parse_network("192.168.1.55/24").unwrap() else {
        panic!("expected IPv4");
    };
    assert_eq!(net.network.to_string(), "192.168.1.0");
    let Network::V4(mask_net) = parse_network("192.168.1.55/255.255.255.192").unwrap() else {
        panic!("expected IPv4");
    };
    assert_eq!(mask_net.prefix, 26);
    assert_eq!(mask_net.network.to_string(), "192.168.1.0");
    assert!(parse_network("").is_err());
}

#[test]
fn vlsm_allocates_largest_first() {
    let requirements = vec![
        VlsmRequirement {
            name: "Small".into(),
            hosts_needed: 10,
        },
        VlsmRequirement {
            name: "Big".into(),
            hosts_needed: 50,
        },
    ];
    let result = calculate_vlsm("10.0.0.0/24", &requirements).unwrap();
    assert_eq!(result[0].name.as_deref(), Some("Big"));
    assert_eq!(result[0].prefix_length, 26);
    assert_eq!(result[1].name.as_deref(), Some("Small"));
    assert_eq!(result[1].prefix_length, 28);
    assert_ne!(result[0].network_address, result[1].network_address);
}

#[test]
fn vlsm_exhaustion_raises() {
    let requirements = vec![VlsmRequirement {
        name: "A".into(),
        hosts_needed: 50,
    }];
    assert!(calculate_vlsm("10.0.0.0/30", &requirements).is_err());
}

#[test]
fn vlsm_prefix_for_hosts() {
    assert_eq!(prefix_for_hosts(1).unwrap(), 32);
    assert_eq!(prefix_for_hosts(2).unwrap(), 31);
    assert_eq!(prefix_for_hosts(50).unwrap(), 26);
    assert!(prefix_for_hosts(0).is_err());
}

#[test]
fn nth_usable_ip_cases() {
    assert_eq!(nth_usable_ip("192.168.1.0/24", 100).unwrap(), "192.168.1.100");
    assert!(nth_usable_ip("192.168.1.0/30", 3).is_err());
    assert!(nth_usable_ip("192.168.1.0/24", 0).is_err());
    assert_eq!(nth_usable_ip("10.0.0.0/31", 2).unwrap(), "10.0.0.1");
    assert_eq!(nth_usable_ip("10.0.0.5/32", 1).unwrap(), "10.0.0.5");
}

#[test]
fn ipv6_split_and_guard() {
    let result = calculate_ipv6_subnets("2001:db8::/48", 56).unwrap();
    assert_eq!(result.len(), 256);
    assert!(result[0].broadcast_address.is_none());
    assert!(result[0].subnet_mask.is_none());
    assert_eq!(result[0].usable_count.as_str(), "4722366482869645213696");
    assert!(calculate_ipv6_subnets("2001:db8::/32", 64).is_err());
}

#[test]
fn ipv6_zero_prefix_counts_exact() {
    let result = calculate_ipv6_subnets("::/0", 0).unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(
        result[0].usable_count.as_str(),
        "340282366920938463463374607431768211456"
    );
}

#[test]
fn router_rejects_non_object_and_unknown_action() {
    for bad in [json!([1, 2]), json!("flsm"), json!(42), Value::Null] {
        let res = req(bad);
        assert_eq!(res["ok"], false);
        assert!(res["error"].as_str().unwrap().contains("JSON object"));
    }
    let res = req(json!({ "action": "nope" }));
    assert_eq!(res["ok"], false);
}

#[test]
fn router_returns_errors_for_malformed_requests() {
    let missing_network = req(json!({ "action": "flsm" }));
    assert_eq!(missing_network["ok"], false);
    let bad_n = req(json!({ "action": "nth", "network": "10.0.0.0/24", "n": "abc" }));
    assert_eq!(bad_n["ok"], false);
    let bad_req = req(json!({ "action": "vlsm", "network": "10.0.0.0/24", "requirements": [{"name": "A", "hosts_needed": 0}] }));
    assert_eq!(bad_req["ok"], false);
}

#[test]
fn router_valid_actions() {
    let flsm = req(json!({ "action": "flsm", "network": "10.0.0.0/24", "new_prefix": 26 }));
    assert_eq!(flsm["ok"], true);
    assert_eq!(flsm["subnets"].as_array().unwrap().len(), 4);

    let vlsm = req(json!({
        "action": "vlsm",
        "network": "10.0.0.0/24",
        "requirements": [
            {"name": "A", "hosts_needed": 10},
            {"name": "B", "hosts_needed": 50}
        ]
    }));
    assert_eq!(vlsm["ok"], true);
    assert_eq!(vlsm["subnets"][0]["name"], "B");
    assert_eq!(vlsm["subnets"][0]["prefix_length"], 26);

    let ipv6 = req(json!({ "action": "ipv6", "network": "2001:db8::/48", "new_prefix": 56 }));
    assert_eq!(ipv6["ok"], true);
    assert_eq!(ipv6["subnets"].as_array().unwrap().len(), 256);
    assert_eq!(ipv6["subnets"][0]["usable_count"].to_string(), "4722366482869645213696");

    let nth = req(json!({ "action": "nth", "network": "192.168.1.0/24", "n": 100 }));
    assert_eq!(nth["ok"], true);
    assert_eq!(nth["ip"], "192.168.1.100");

    let described = req(json!({ "action": "describe", "network": "192.168.1.0/24" }));
    assert_eq!(described["ok"], true);
    assert_eq!(described["subnet"]["network_address"], "192.168.1.0");
    assert_eq!(described["subnet"]["usable_count"].to_string(), "254");
}

#[test]
fn cli_bridge_handles_lines_and_recovers_from_bad_json() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_subnet-cli"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn subnet-cli");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(stdin, "{}", json!({ "action": "flsm", "network": "10.0.0.0/24", "subnet_count": 4 })).unwrap();
        writeln!(stdin, "not json").unwrap();
        writeln!(stdin).unwrap();
        writeln!(stdin, "{}", json!({ "action": "describe", "network": "2001:db8::/48" })).unwrap();
    }
    let output = child.wait_with_output().expect("output");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("valid response json"))
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["ok"], true);
    assert_eq!(lines[0]["subnets"].as_array().unwrap().len(), 4);
    assert_eq!(lines[1]["ok"], false);
    assert!(lines[1]["error"].as_str().unwrap().contains("invalid JSON"));
    assert_eq!(lines[2]["ok"], true);
    assert_eq!(lines[2]["subnet"]["usable_count"].to_string(), "1208925819614629174706176");
}
