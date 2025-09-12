# aiocortex

Rust CLI to inspect and control Corsair Commander Core (and related Corsair HID) devices via the low‑level HID protocol.

## Key Features
* List connected Corsair (or all) HID interfaces
* Query structured device status (firmware, fan speeds, temperatures, LED port info)
* Continuous inline live view of fan speeds & temperatures (`watch`) with CSV output option
* Set a fixed hardware PWM duty per channel
* Program hardware temperature→duty curves (2–7 points) per fan channel
* Raw traffic monitoring & packet logging (`monitor`)
* Interface scanning & probing (`scan`, `probe`)
* Arbitrary report sender (`send`) for experimentation
* HID report descriptor dump (Linux hidraw) (`descriptor`)
* Safe wake / sleep sequencing each poll
* Graceful Ctrl+C termination
* Git / CI enriched version string

## Safety Notice
Changing fan speeds or curves directly writes hardware tables. Misconfiguration can cause inadequate cooling. Always monitor temperatures after applying changes. Use conservative curves first; increase aggressiveness gradually.

## Disclaimer
This project is an independent, community effort and is **not affiliated with, endorsed by, or associated with Corsair**. Trademarks and product names belong to their respective owners.

## Commands Overview

```
aiocortex list [--all]
aiocortex status [--product-id 0xPID] [--interface N]
aiocortex watch [--product-id 0xPID] [--interface N] [--interval-ms 1000] [--max-seconds S] [--csv file]
aiocortex set-fixed-speed --channel N --duty P [--product-id 0xPID] [--interface N]
aiocortex set-curve --channel N --sensor S --points "t1:d1,t2:d2,..." [--product-id 0xPID] [--interface N]
aiocortex monitor [--product-id 0xPID] [--interface N] [--interval-ms 50] [--max-seconds S] [-o file]
aiocortex scan [--product-id 0xPID] [--per-interface-seconds S]
aiocortex probe [--product-id 0xPID] [--report-ids 01,02,...] [--read-seconds S]
aiocortex send --data "hex bytes" [--product-id 0xPID] [--interface N] [--feature] [--pad-len L] [--repeat R] [--interval-ms I]
aiocortex descriptor [--product-id 0xPID] [--interface N]
```

`--product-id` defaults to the first matching Corsair device (Vendor 0x1B1C). `--interface` defaults to the protocol interface (usually 0).

### list
Show HID devices. Use `--all` to include non‑Corsair.

### status
Performs a wake, retrieves:
* Firmware version
* LED port connection/count info
* Fan connection states
* Fan speeds (rpm)
* Temperatures (°C) where sensors are connected
Then sleeps the device again.

### watch
Inline updating block (no scrolling) of 7 speed channels + 2 temps every `interval-ms` (default 1000). Press Ctrl+C to stop.
* `--csv file.csv` appends a header (once) + rows: timestamp_iso,elapsed_s,(7 rpms),(2 temps)
* Runs wake → read speeds & temps → sleep per cycle.

### set-fixed-speed
Writes hardware mode tables to put a channel in fixed percent mode then updates duty (0–100). Channel 0 is pump/EXT; 1–6 are fans.

Example:
```
aiocortex set-fixed-speed --channel 3 --duty 55
```

### set-curve
Switches the channel to curve mode and writes a temperature curve (2–7 points, strictly ascending temps).
* `--sensor 0` = internal water/AIO sensor
* `--sensor 1` = external sensor
* Points syntax: `tempC:duty` separated by comma or space

Example (4‑point curve):
```
aiocortex set-curve --channel 2 --sensor 0 --points "30:25,35:40,40:60,50:90"
```

### monitor
Raw packet logger (no protocol decoding). Useful for reverse engineering.
```
aiocortex monitor --max-seconds 10 -o trace.log
```
Log format:
```
# aiocortex <version>
# Device: VID=0x1B1C PID=0xXXXX <name>
# Start: <rfc3339>
<timestamp_micros> <HEX BYTES>
# End: <rfc3339>
```

### scan
Iterates candidate interfaces for a few seconds each and reports number of packets seen (quick activity heuristic).

### probe
Sends FEATURE report queries for given IDs and attempts short reads, printing any returned data.

### send
Send arbitrary OUTPUT or FEATURE reports (helpful for experimentation). Example:
```
aiocortex send --data "08 01 03 00 02" --repeat 3 --interval-ms 200
```
If no report ID (and not feature) a 0x00 is auto‑prepended.

### descriptor (Linux only)
Print the HID report descriptor via `/sys/class/hidraw/*/device/report_descriptor`.

## Windows / ANSI Notes
The `watch` inline refresh uses ANSI escape sequences. On modern Windows (10+ PowerShell / Windows Terminal) this is supported. If you see raw `^[` sequences you may need to enable Virtual Terminal Processing manually or use a different terminal. (A future flag may offer a scroll mode.)

## Building
```
cargo build --release
```
Cross (example Windows GNU target):
```
cargo build --release --target x86_64-pc-windows-gnu
```

## Development Environment
Dev Container includes Rust toolchain, `hidapi` dependencies, and common utilities. Open in VS Code to get immediate IntelliSense and tasks.

## Versioning Logic
Priority (GitHub Actions aware):
1. Tagged build (`GITHUB_REF_TYPE=tag`): use `GITHUB_REF_NAME` exactly (e.g. `v0.3.1`).
2. Branch build (`GITHUB_REF_TYPE=branch`): `CARGO_PKG_VERSION-<sanitized-branch>[.<shortsha>]` (short SHA = first 8 of `GITHUB_SHA`).
3. Fallback: `VERGEN_GIT_DESCRIBE` (from `git describe --tags --always --dirty` in build script) else `CARGO_PKG_VERSION` else `0.0.0`.

Sanitization keeps only `[A-Za-z0-9-]`; others become `-` and consecutive dashes collapse (empty becomes `dev`).

Example matrix:
* Tag `v1.2.0` -> `v1.2.0`
* Branch `feature/new led` at `abcdef1234...` & pkg `0.0.0` -> `0.0.0-feature-new-led.abcdef12`
* Local build (no env) with latest annotated tag `v0.5.0-3-gabc1234` -> `v0.5.0-3-gabc1234`

GitHub Actions snippet for releases (push tag starting with `v`):
```yaml
name: release
on:
	push:
		tags: [ 'v*' ]
jobs:
	build:
		runs-on: ubuntu-latest
		steps:
			- uses: actions/checkout@v4
			- uses: dtolnay/rust-toolchain@stable
			- name: Build
				run: cargo build --release
			- name: Package
				run: |
					mkdir -p dist
					cp target/release/aiocortex dist/
			- uses: actions/upload-artifact@v4
				with:
					name: aiocortex-${{ github.ref_name }}
					path: dist/
```

## Roadmap / Potential Enhancements
* JSON output (`status`, `watch`)
* Export / import fan curves
* Multi-channel batch updates
* Snapshot & restore original tables
* Prometheus exporter / REST bridge
* LED mode decoding

## Contributing
PRs with protocol findings, decoding tables, or additional safety checks are welcome. Please keep writes minimal and well‑logged.

### Pre-commit Hooks

This repo provides an optional Git pre-commit hook that enforces formatting, clippy (no warnings), and fast tests before allowing a commit.

Enable it locally:
```
git config core.hooksPath .githooks
chmod +x .githooks/pre-commit
```

Skip for an emergency commit (not recommended):
```
SKIP_PRECOMMIT=1 git commit -m "wip: hotfix"
```

The hook runs:
1. cargo fmt -- --check
2. cargo clippy --workspace --all-targets -D warnings
3. cargo test --workspace --lib (fast subset)

If formatting fails, run `cargo fmt` and re-stage. For a full test matrix use the CI workflows or run `cargo test --all` manually.

## License
MIT © 2025

## Coverage & Quality Gates

The project enforces branch / release specific coverage thresholds using a custom `coverage_gate` crate over `cargo llvm-cov` (LCOV format):

| Context | Line Cov (>=) | Branch Cov (>=) | Additional Rules |
|---------|---------------|-----------------|------------------|
| feature/* (new files) | 60% | 40% | Each newly added Rust module must individually meet thresholds |
| feature/* (changed files) | 60% | 40% | Each changed module must meet thresholds (best-effort detection) |
| dev | 70% | 60% | >=80% core modules at >=70% line |
| release/* | 85% | 70% | All productive modules included in coverage |
| main | 90% | 80% | All productive modules included |
| tag (v*) / GitHub Release | 95% | 85% | Doctests included; all modules covered |

Core / productive module lists are currently derived via explicit arguments (future: automatic classification). Feature branch new / changed modules are inferred via `git diff --name-status origin/main` unless overridden.

Local reproduction (Linux):
```
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
cargo llvm-cov --workspace --lcov --output-path lcov.info
cargo run -q -p coverage_gate -- --lcov lcov.info --branch $(git rev-parse --abbrev-ref HEAD) --verbose
```

For a release (includes doctests):
```
cargo llvm-cov --workspace --doctests --lcov --output-path lcov.info
cargo run -q -p coverage_gate -- --lcov lcov.info --branch main --verbose
```

The gate fails the CI job with a clear summary on threshold violations.

## Command Reference (Auto‑Synced Summary)

<!-- COMMANDS:BEGIN -->
| Command | Purpose | Key Options |
|---------|---------|-------------|
| `descriptor` | Show HID report descriptor (Linux only) | --product-id, --interface |
| `list` | List detected HID devices (filters to Corsair by default) | --all |
| `monitor` | Monitor traffic and log packets | --product-id, --interface, --output, --interval-ms, --max-seconds |
| `probe` | Probe feature reports & quick reads | --product-id, --report-ids, --read-seconds |
| `scan` | Scan all matching interfaces | --product-id, --per-interface-seconds |
| `send` | Send an arbitrary report | --product-id, --interface, --data, --feature, --pad-len, --repeat, --interval-ms |
| `set-curve` | Set a hardware temperature -> duty curve (2-7 points) | --product-id, --interface, --channel, --sensor, --points |
| `set-fixed-speed` | Set a fixed speed percentage for a single channel | --product-id, --interface, --channel, --duty |
| `status` | Query device using Commander Core protocol (wake, gather status, sleep) | --product-id, --interface |
| `watch` | Continuously poll speeds and temperatures | --product-id, --interface, --interval-ms, --max-seconds, --csv, --mock, --force-inline |
<!-- COMMANDS:END -->
> Source‑of‑truth details live in the Rust doc comments (`cargo doc --open`). The `gen-table` helper rewrites this block.
