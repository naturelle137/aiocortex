//! Quick per-interface traffic scan counting packets over a fixed window.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid};
use anyhow::Result;
use hidapi::HidApi;
use std::time::{Duration, Instant};

/// For each matching interface read with a short timeout loop and count packets.
pub fn run(api: &HidApi, product_id: Option<String>, per_interface: Duration) -> Result<()> {
    let pid_opt = if let Some(pid_str) = product_id {
        Some(parse_hex_pid(&pid_str)?)
    } else {
        None
    };
    let mut candidates: Vec<_> = api
        .device_list()
        .filter(|d| {
            d.vendor_id() == CORSAIR_VENDOR_ID
                && pid_opt.map(|pid| d.product_id() == pid).unwrap_or(true)
        })
        .collect();
    if candidates.is_empty() {
        anyhow::bail!("No matching devices");
    }
    println!(
        "Scanning {} interface(s) for {} seconds each...",
        candidates.len(),
        per_interface.as_secs()
    );
    for dev in candidates.drain(..) {
        let path = dev.path().to_string_lossy().into_owned();
        let iface = dev.interface_number();
        let usage_page = dev.usage_page();
        let usage = dev.usage();
        print!("IFACE={iface} USAGE_PAGE=0x{usage_page:04X} USAGE=0x{usage:04X} PATH={path} ... ");
        use std::io::Write as _;
        std::io::stdout().flush().ok();
        match api.open_path(dev.path()) {
            Ok(device) => {
                let start = Instant::now();
                let mut buf = [0u8; 520];
                let mut packets = 0u64;
                while start.elapsed() < per_interface {
                    match device.read_timeout(&mut buf, 50) {
                        Ok(n) if n > 0 => {
                            packets += 1;
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                println!("{packets} packets");
            }
            Err(e) => println!("open error: {e}"),
        }
    }
    Ok(())
}
