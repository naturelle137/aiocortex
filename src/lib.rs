//! aiocortex — a lightweight, cross‑platform CLI for interacting with the Corsair *Commander Core*.
//!
//! # Overview
//! This crate exposes a command line interface (binary) and a small internal library for
//! experimenting with and automating the Commander Core USB HID protocol. While the main
//! consumption path is the compiled CLI, the internal modules are documented so that advanced
//! users can build custom tooling or integrate select pieces (e.g. version metadata or protocol
//! helpers) into other projects.
//!
//! # Features
//! * Device enumeration (`list`)
//! * Status snapshot (firmware, fans, temps, LEDs)
//! * Set fixed duty cycle per channel
//! * Upload / modify hardware temperature → duty curves
//! * Continuous watch with inline terminal updating or CSV logging
//! * Raw packet monitor & protocol probe utilities
//! * Arbitrary HID report send helper (feature / output)
//! * Minimal version metadata logic optimized for GitHub Actions environments
//!
//! # Safety & Stability
//! The reverse‑engineered protocol portions are intentionally narrow and conservative; they avoid
//! unsafe code and attempt only the minimal writes required (wake → action → sleep). The interface
//! is not yet considered stable — symbols outside of the documented `version_string` may change.
//!
//! # Module Guide
//! * `protocol` – low level HID framing helpers and constants.
//! * `commands::*` – implementations backing each CLI subcommand.
//! * `util` – tracing setup & small parsing helpers.
//! * `version` – runtime semantic / pseudo‑semantic version resolution.
//!
//! # License
//! MIT – see the repository `LICENSE` file for details.
//!
//! # Minimum Supported Rust Version (MSRV)
//! Matches the toolchain used in CI (Rust 1.77+ expected). Earlier versions may work but are not
//! guaranteed.
//!
//! # Example: obtain version string
//! ```rust
//! let ver = aiocortex::version_string();
//! assert!(!ver.is_empty());
//! ```
//!
//! # Binary Usage (excerpt)
//! ```text
//! aiocortex list
//! aiocortex status --interface 0
//! aiocortex set-fixed-speed --interface 0 --channel 1 --duty 55
//! aiocortex watch --interval-ms 500 --csv log.csv
//! ```
//!
//! # Disclaimer
//! This project is unrelated to / unaffiliated with Corsair. Use at your own risk.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

/// Runtime version string construction utilities.
pub mod version;
/// CLI argument parsing (re-exported for the binary only; subject to change).
pub mod cli;
/// Low-level HID protocol constants & framing helpers.
pub mod protocol;
/// Utility helpers (logging / parsing).
pub mod util;
pub mod commands {
	pub mod list;
	pub mod status;
	pub mod fixed_speed;
	pub mod curve;
	pub mod watch;
	pub mod monitor;
	pub mod scan;
	pub mod probe;
	pub mod send;
	pub mod descriptor;
}

pub use version::version_string;
