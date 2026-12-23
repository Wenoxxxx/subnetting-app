# Subnetting App

FLSM/VLSM subnet calculator for IPv4 and IPv6. Table-form solutions with network address, prefix, mask, usable range, broadcast, plus nth-usable-IP lookup. Ships as a local Windows `.exe`.

## Features

- IPv4 FLSM (equal-size split by new prefix or subnet count)
- IPv4 VLSM (variable-size allocation by hosts needed, largest-first)
- IPv6 equal-size splits
- Solution table: network address, subnet prefix, subnet mask, first usable, last usable, broadcast address, usable count
- Nth usable IP query, e.g. "What is the 100th IP in this range?"
- Edge cases: `/31` (RFC 3021, both usable), `/32` (single host)

## Tech Stack

- Frontend: Electron (`frontend/`), shared OJ brand preset (`oj-branding-preset`)
- Backend: Rust (`backend/`, crate `subnet-cli`), std networking + `serde`/`serde_json`
- Bridge: line-delimited JSON over stdin/stdout (`src/main.rs` <-> `backend-bridge.js`)
- Packaging: `cargo build --release` (backend) + electron-builder (`.exe`)

## UI Theme

Uses the shared [`oj-branding-preset`](https://github.com/Wenoxxxx/OJ-branding-preset) light/dark tokens, Poppins for UI text, JetBrains Mono for addresses, and the OJ icon mark. Default mode is dark; the toggle persists in `localStorage`.

## Project Structure

```text
backend/
  Cargo.toml
  src/
    main.rs          # JSON-lines stdin/stdout bridge
    lib.rs           # request router + public API
    network.rs       # CIDR parse, describe, nth usable
    ipv4_flsm.rs     # equal-size IPv4 splits
    vlsm.rs          # variable-size allocation
    ipv6_subnet.rs   # IPv6 splits
  tests/migration_parity.rs
frontend/
  main.js            # Electron entry, spawns Rust binary
  preload.js         # contextBridge subnetApi
  backend-bridge.js  # JSON-lines child_process wrapper
  src/index.html | styles.css | renderer.js
```

## Setup

### Backend

```powershell
cd backend
cargo test
cargo build --release
# -> backend/target/release/subnet-cli.exe
```

### Frontend

```powershell
cd frontend
npm install
npm start
# build:backend runs automatically before Electron starts
```

## Usage

FLSM: enter `192.168.1.0/24` + new prefix `26` -> 4 x `/26` subnets.

VLSM: enter base `10.0.0.0/24` + requirements one per line:

```text
A:50
B:20
C:10
```

IPv6: enter `2001:db8::/48` + new prefix `56` -> 256 subnets.

Nth IP: enter subnet `192.168.1.0/24` + `100` -> `192.168.1.100` (1-indexed within usable range).

## Backend CLI Protocol

One JSON object per stdin line, one JSON response per stdout line.

Requests:

```json
{"action": "flsm", "network": "192.168.1.0/24", "new_prefix": 26}
{"action": "vlsm", "network": "10.0.0.0/24", "requirements": [{"name": "A", "hosts_needed": 50}]}
{"action": "ipv6", "network": "2001:db8::/48", "new_prefix": 56}
{"action": "nth", "network": "192.168.1.0/24", "n": 100}
{"action": "describe", "network": "192.168.1.0/24"}
```

Responses:

```json
{"ok": true, "subnets": [...]}
{"ok": true, "ip": "192.168.1.100"}
{"ok": false, "error": "..."}
```

## Packaging (.exe)

```powershell
cd frontend
npm run dist
# builds Rust release binary, then frontend/dist/*.exe (NSIS + portable)
```

In packaged mode Electron runs `resources/subnet-cli/subnet-cli.exe`. In dev it runs `backend/target/release/subnet-cli.exe`.

## Testing

```powershell
cd backend
cargo test
```

Covers FLSM splits, VLSM allocation order, exhaustion errors, `/31`/`/32`, nth-IP, IPv6 splits, huge-count precision, JSON protocol, malformed input, and CLI line recovery.

## Migration Plan

See [RUST_MIGRATION_PLAN.md](./RUST_MIGRATION_PLAN.md) for the Python-to-Rust migration plan and status.

## Author

Wenoxxxx
