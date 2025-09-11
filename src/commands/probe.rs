//! Probe feature reports and short live traffic for exploratory analysis.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid};
use anyhow::Result;
use hidapi::HidApi;
use std::time::Instant;

fn parse_report_ids(spec: &str) -> Vec<u8> {
    spec.split(',')
        .filter_map(|s| u8::from_str_radix(s.trim_start_matches("0x").trim(), 16).ok())
        .collect()
}

/// Retrieve the specified feature report IDs (comma-separated hex) and then read traffic for
/// `read_seconds`, printing each non-empty packet.
pub fn run(
    api: &HidApi,
    product_id: Option<String>,
    report_ids: &str,
    read_seconds: u64,
) -> Result<()> {
    let pid_opt = if let Some(pid_str) = product_id {
        Some(parse_hex_pid(&pid_str)?)
    } else {
        None
    };
    let ids = parse_report_ids(report_ids);
    let mut any = false;
    for dev in api.device_list().filter(|d| {
        d.vendor_id() == CORSAIR_VENDOR_ID
            && pid_opt.map(|pid| d.product_id() == pid).unwrap_or(true)
    }) {
        any = true;
        println!(
            "Probing IFACE={} PID=0x{:04X} PATH={}",
            dev.interface_number(),
            dev.product_id(),
            dev.path().to_string_lossy()
        );
        match api.open_path(dev.path()) {
            Ok(device) => {
                for id in &ids {
                    let mut buf = [0u8; 65];
                    buf[0] = *id;
                    match device.get_feature_report(&mut buf) {
                        Ok(n) => {
                            if n > 1 {
                                let data = &buf[1..n];
                                let hex = data
                                    .iter()
                                    .map(|b| format!("{b:02X}"))
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                println!("  FEATURE 0x{id:02X}: {hex}");
                            } else {
                                println!("  FEATURE 0x{id:02X}: <empty>");
                            }
                        }
                        Err(e) => println!("  FEATURE 0x{id:02X}: error {e}"),
                    }
                }
                let mut buf = [0u8; 520];
                let start = Instant::now();
                let mut total = 0u32;
                while start.elapsed().as_secs() < read_seconds {
                    match device.read_timeout(&mut buf, 50) {
                        Ok(n) if n > 0 => {
                            total += 1;
                            let data = &buf[..n];
                            let hex = data
                                .iter()
                                .map(|b| format!("{b:02X}"))
                                .collect::<Vec<_>>()
                                .join(" ");
                            println!("  IN: {} bytes: {hex}", n);
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                println!("  Total input packets: {total}");
            }
            Err(e) => println!("  Open error: {e}"),
        }
    }
    if !any {
        println!("No matching devices found for probe");
    }
    Ok(())
}
