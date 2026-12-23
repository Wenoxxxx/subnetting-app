//! JSON stdin/stdout bridge so Electron can call the Rust backend.
//!
//! Protocol: one JSON request object per stdin line, one JSON response
//! object per stdout line: {"ok": true, ...} or {"ok": false, "error": "..."}.

use std::io::{self, BufRead, Write};
use subnet_cli::handle_request;

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for (line_number, line) in stdin.lock().lines().enumerate() {
        let line = match line {
            Ok(line) => line,
            Err(err) => {
                write_response(
                    &mut out,
                    &serde_json::json!({
                        "ok": false,
                        "error": format!("Failed to read stdin: {err}")
                    }),
                );
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(request) => handle_request(&request),
            Err(err) => serde_json::json!({
                "ok": false,
                "error": format!("Line {}: invalid JSON: {err}", line_number + 1)
            }),
        };
        write_response(&mut out, &response);
    }
}

fn write_response(out: &mut impl Write, response: &serde_json::Value) {
    let text = serde_json::to_string(response)
        .unwrap_or_else(|err| format!("{{\"ok\":false,\"error\":\"Serialization failed: {err}\"}}"));
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}
