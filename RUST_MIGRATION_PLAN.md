# Rust Migration Plan

Status: **Planned** — execute phases in order.

## Goal

Replace the Python calculation backend with a Rust backend while keeping the existing Electron UI, JSON-lines bridge protocol, and packaged Windows `.exe` workflow. The migration must preserve every current behaviour and stay testable at each step.

## Non-goals (for this migration)

- Rewriting the Electron shell in Tauri. This is tracked as a future option in Phase 6, not required to remove Python.
- Changing the JSON-lines request/response contract consumed by the renderer.
- Adding network calls, telemetry, or new runtime services.

## Current architecture

```text
frontend/ (Electron)
  main.js            spawns backend child process
  python-bridge.js   newline-delimited JSON over stdin/stdout
  src/               renderer + HTML/CSS
backend/ (Python stdlib)
  src/subnet_calc/
    common.py        CIDR parse, describe, nth usable IP
    ipv4_flsm.py     equal-size IPv4 splits
    vlsm.py          variable-size IPv4 allocation (largest first)
    ipv6_subnet.py   equal-size IPv6 splits (max 16-bit growth)
    cli.py           JSON-lines bridge
  tests/test_subnet_calc.py
```

Protocol actions: `flsm`, `vlsm`, `ipv6`, `nth`, `describe`. Responses always contain `ok`, plus `subnets`, `subnet`, `ip`, or `error`.

## Target architecture

```text
backend/ (Rust crate `subnet-cli`)
  Cargo.toml
  src/
    main.rs          stdin/stdout JSON-lines loop
    lib.rs           public API + request router
    network.rs       CIDR parse, SubnetInfo, describe, nth usable
    ipv4_flsm.rs     FLSM splits
    vlsm.rs          VLSM allocation
    ipv6_subnet.rs   IPv6 splits
  tests/             integration tests (cargo test)

frontend/
  main.js            resolves backend/target/{release,debug}/subnet-cli.exe
  backend-bridge.js  generic line-delimited JSON child process bridge
  electron-builder.yml packages the Rust binary under resources/subnet-cli
```

The Rust binary is a drop-in replacement for the Python CLI. Electron keeps `contextIsolation: true` and talks to the child process only through the preload IPC bridge.

## Execution phases

### Phase 0 — Plan and baseline
- [ ] Document current modules, protocol, and expected edge cases (`/31`, `/32`, IPv6 no broadcast, VLSM largest-first).
- [ ] Keep a small dependency boundary: Rust core uses `std::net`; only JSON uses `serde` + `serde_json`.
- [ ] Preserve the line-delimited JSON protocol so frontend callers do not change contracts.

### Phase 1 — Rust core
- [ ] Create `backend/Cargo.toml` with binary `subnet-cli`.
- [ ] Port CIDR parsing/validation (IPv4 + IPv6, `strict=false` host-bit masking, IPv4 dotted netmask support).
- [ ] Port `SubnetInfo` JSON shape with exact field names:
  `network_address`, `prefix_length`, `subnet_mask`, `first_usable`, `last_usable`, `broadcast_address`, `usable_count`, `name`.
- [ ] Port FLSM: exactly one of `new_prefix` / `subnet_count`; round subnet count up to power of two; reject shorter prefixes; cap generation at 16 growth bits.
- [ ] Port VLSM: IPv4 only, validate requirements, stable largest-first sort, alignment to subnet boundary, exhaustion error.
- [ ] Port IPv6 equal-size splits with 16-bit growth guard and exact large usable counts.
- [ ] Port `/31`, `/32`, and nth usable IP behaviour.
- [ ] Preserve decimal error strings for bad input, malformed JSON lines, and unknown actions.

### Phase 2 — Bridge and packaging
- [ ] Add request router and JSON-lines loop with per-line error recovery.
- [ ] Add Rust unit + CLI integration tests covering the old Python test suite and protocol failures.
- [ ] Rename `python-bridge.js` to `backend-bridge.js`; remove Python-specific naming and messages.
- [ ] Resolve the Rust binary from `backend/target/release` (fallback debug) in dev; `resources/subnet-cli/subnet-cli.exe` when packaged.
- [ ] Update `frontend/package.json` scripts to build the Rust release binary before `start` and `dist`.
- [ ] Update `electron-builder.yml` to package the Rust binary instead of PyInstaller output.
- [ ] Remove tracked Python backend files and PyInstaller spec; update README.

### Phase 3 — UI refresh
- [ ] Install shared brand preset (`npm install github:Wenoxxxx/OJ-branding-preset`).
- [ ] Adopt preset theme variables (light + dark), Poppins UI font, JetBrains Mono numeric font, and OJ logo mark.
- [ ] Modernize layout, tab controls, form fields, result table, empty/error/loading states, and scrollbars.
- [ ] Keep all renderer element IDs and behaviours intact; improve accessibility state on tabs.

### Phase 4 — Verification
- [ ] `cargo test` passes.
- [ ] `cargo build --release` produces `backend/target/release/subnet-cli.exe`.
- [ ] JSON protocol smoke test (FLSM, VLSM, IPv6, nth, describe, malformed input).
- [ ] `npm start` launches Electron with the Rust backend (manual launch check).
- [ ] `npm run dist` packaging check (requires Windows signing/packaging environment; run before release).

### Phase 5 — Cleanup
- [ ] Update README setup/structure/packaging commands for Rust.
- [ ] Remove unused Python tooling references from the app flow.
- [ ] Note rollback path: previous Python backend remains in git history before this migration commit.

### Phase 6 — Future options (not implemented)
- [ ] Optional Tauri shell migration to drop Electron/Node runtime from the installer.
- [ ] Optional Rust/WASM core shared with browser build.
- [ ] CI workflow running `cargo test`, `cargo build --release`, and `npm run dist`.

## Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| JSON numeric type mismatch (IPv6 usable counts > u64) | Serialize counts as exact JSON numbers, not floats/strings; test `/0` and `/48`. |
| Huge subnet generation hangs app | Same 16-bit growth guard for FLSM and IPv6; error instead of allocating billions of rows. |
| Windows binary path differs in dev vs packaged | Resolve in `main.js` with explicit release → debug → packaged order; fail with actionable error. |
| Frontend contract regressions | Keep protocol and element IDs unchanged; port all legacy tests to Rust. |
| Broken font/asset path after install | Reference preset files from `node_modules` relative to `src/`; explicitly include preset in `electron-builder.yml`. |

## Definition of done

- No Python source or PyInstaller config is needed to build or run the app.
- Rust backend passes parity tests and serves the same JSON-lines protocol.
- Electron starts against the Rust binary in dev and packages it as `resources/subnet-cli/subnet-cli.exe`.
- UI uses the shared brand preset and works in both dark and light themes.
- README and plan reflect the shipped structure.
