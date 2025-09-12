// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use anyhow::Result;
use tracing_subscriber::{fmt, EnvFilter};

/// Initialize `tracing-subscriber` with an environment override and a fallback level
/// derived from a verbosity counter (0=info,1=debug,>=2=trace).
pub fn init_tracing(verbosity: u8) {
    let level = match verbosity {
        0 => "info",
        1 => "debug",
        _ => "trace",
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level));
    fmt().with_env_filter(filter).init();
}

/// Parse a product id string accepting an optional `0x` prefix (hexadecimal).
pub fn parse_hex_pid(s: &str) -> Result<u16> {
    Ok(u16::from_str_radix(s.trim_start_matches("0x"), 16)?)
}

/// Parse a loose sequence of hex byte tokens separated by space and/or comma.
///
/// Example: `"01, 02 0A 0x0b"` → `[0x01,0x02,0x0A,0x0B]`.
pub fn parse_hex_bytes(s: &str) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    for tok in s.replace(',', " ").split_whitespace() {
        v.push(u8::from_str_radix(tok.trim_start_matches("0x"), 16)?);
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_pid_basic() {
        assert_eq!(parse_hex_pid("1b1c").unwrap(), 0x1b1c);
        assert_eq!(parse_hex_pid("0x1B1C").unwrap(), 0x1b1c);
    }

    #[test]
    fn parse_hex_pid_error() {
        assert!(parse_hex_pid("zzzz").is_err());
    }

    #[test]
    fn parse_hex_bytes_mixed() {
        let v = parse_hex_bytes("01, 02 0A 0x0b").unwrap();
        assert_eq!(v, vec![0x01, 0x02, 0x0A, 0x0B]);
    }

    #[test]
    fn parse_hex_bytes_error() {
        assert!(parse_hex_bytes("01 gg").is_err());
    }
}
