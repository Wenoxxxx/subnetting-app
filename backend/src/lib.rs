//! JSON-lines subnet calculator backend.

pub mod ipv4_flsm;
pub mod ipv6_subnet;
pub mod network;
pub mod vlsm;

use crate::ipv4_flsm::calculate_flsm;
use crate::ipv6_subnet::calculate_ipv6_subnets;
use crate::network::{describe_network, nth_usable_ip, parse_network, SubnetInfo};
use crate::vlsm::{calculate_vlsm, VlsmRequirement};
use serde_json::{json, Value};

/// Execute one parsed JSON request and return its JSON response.
pub fn handle_request(request: &Value) -> Value {
    let Some(object) = request.as_object() else {
        return error("Request must be a JSON object.");
    };
    let action = object.get("action").and_then(Value::as_str);
    let result = match action {
        Some("flsm") => handle_flsm(request),
        Some("vlsm") => handle_vlsm(request),
        Some("ipv6") => handle_ipv6(request),
        Some("nth") => handle_nth(request),
        Some("describe") => handle_describe(request),
        other => Err(format!(
            "Unknown action {}. Use flsm|vlsm|ipv6|nth|describe.",
            match other {
                Some(name) => format!("'{name}'"),
                None => "None".to_string(),
            }
        )),
    };
    match result {
        Ok(response) => response,
        Err(message) => error(&message),
    }
}

fn error(message: &str) -> Value {
    json!({ "ok": false, "error": message })
}

fn required_string<'a>(request: &'a Value, field: &str) -> Result<&'a str, String> {
    match request.get(field) {
        Some(Value::String(value)) => Ok(value.as_str()),
        Some(_) => Err(format!("'{field}' must be a string.")),
        None => Err(format!("Missing required field '{field}'.")),
    }
}

fn optional_integer(request: &Value, field: &str) -> Result<Option<i64>, String> {
    match request.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => integer_from_value(value)
            .map(Some)
            .ok_or_else(|| format!("'{field}' must be an integer.")),
    }
}

fn integer_from_value(value: &Value) -> Option<i64> {
    if let Some(number) = value.as_i64() {
        return Some(number);
    }
    value.as_str().and_then(|s| s.trim().parse::<i64>().ok())
}

fn subnets_response(subnets: Vec<SubnetInfo>) -> Result<Value, String> {
    let values = subnets
        .into_iter()
        .map(info_to_value)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "ok": true, "subnets": values }))
}

fn info_to_value(info: SubnetInfo) -> Result<Value, String> {
    // Round-trip through serde_json so RawValue counts remain exact JSON numbers.
    let text = serde_json::to_string(&info).map_err(|e| format!("Internal error: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("Internal error: {e}"))
}

fn handle_flsm(request: &Value) -> Result<Value, String> {
    let network = required_string(request, "network")?;
    let new_prefix = optional_integer(request, "new_prefix")?;
    let subnet_count = optional_integer(request, "subnet_count")?;
    let subnets = calculate_flsm(network, new_prefix, subnet_count)?;
    subnets_response(subnets)
}

fn handle_vlsm(request: &Value) -> Result<Value, String> {
    let network = required_string(request, "network")?;
    let requirements = parse_requirements(request)?;
    let subnets = calculate_vlsm(network, &requirements)?;
    subnets_response(subnets)
}

fn parse_requirements(request: &Value) -> Result<Vec<VlsmRequirement>, String> {
    let Some(value) = request.get("requirements") else {
        return Ok(Vec::new());
    };
    let Some(items) = value.as_array() else {
        return Err("'requirements' must be an array.".to_string());
    };
    let mut requirements = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(object) = item.as_object() else {
            return Err(format!(
                "Requirement #{} must be an object, got {}.",
                index + 1,
                item
            ));
        };
        let name = match object.get("name") {
            None | Some(Value::Null) => format!("Net{}", index + 1),
            Some(Value::String(name)) => name.clone(),
            Some(other) => other.to_string(),
        };
        let hosts_value = object.get("hosts_needed").or_else(|| object.get("hosts"));
        let hosts = hosts_value
            .and_then(integer_from_value)
            .ok_or_else(|| format!("Requirement '{name}' needs an integer hosts_needed >= 1."))?;
        if hosts < 1 {
            return Err(format!(
                "Requirement '{name}' needs hosts_needed >= 1, got {hosts}."
            ));
        }
        requirements.push(VlsmRequirement {
            name,
            hosts_needed: hosts as u64,
        });
    }
    Ok(requirements)
}

fn handle_ipv6(request: &Value) -> Result<Value, String> {
    let network = required_string(request, "network")?;
    let new_prefix = match request.get("new_prefix") {
        Some(value) => integer_from_value(value)
            .ok_or_else(|| "'new_prefix' must be an integer.".to_string())?,
        None => return Err("Missing required field 'new_prefix'.".to_string()),
    };
    let subnets = calculate_ipv6_subnets(network, new_prefix)?;
    subnets_response(subnets)
}

fn handle_nth(request: &Value) -> Result<Value, String> {
    let network = required_string(request, "network")?;
    let n = match request.get("n") {
        Some(value) => integer_from_value(value)
            .ok_or_else(|| format!("Position n must be a positive integer, got {value}."))?,
        None => return Err("Missing required field 'n'.".to_string()),
    };
    if n < 1 {
        return Err(format!("Position n must be a positive integer, got {n}."));
    }
    let ip = nth_usable_ip(network, n)?;
    Ok(json!({ "ok": true, "ip": ip }))
}

fn handle_describe(request: &Value) -> Result<Value, String> {
    let network = required_string(request, "network")?;
    let parsed = parse_network(network)?;
    let info = describe_network(parsed, None);
    Ok(json!({ "ok": true, "subnet": info_to_value(info)? }))
}
