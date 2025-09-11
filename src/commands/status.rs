//! Query a Commander Core for a one‑shot status snapshot (firmware, fans, temps, LEDs).
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid};
use anyhow::{Context, Result};
use hidapi::HidApi;

/// Retrieve and print a status snapshot.
///
/// Sequence: wake → multiple read transactions (firmware, LED count, connected fans, speeds,
/// temps) → sleep. All I/O errors for optional sections are ignored to maximize partial output.
pub fn run(api: &HidApi, product_id: Option<String>, interface: Option<i32>) -> Result<()> {
    let pid_opt = if let Some(pid_str) = product_id {
        Some(parse_hex_pid(&pid_str)?)
    } else {
        None
    };
    let iface_match = interface.unwrap_or(0);
    let dev_info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == CORSAIR_VENDOR_ID
                && pid_opt.map(|pid| d.product_id() == pid).unwrap_or(true)
                && d.interface_number() == iface_match
        })
        .context("No matching device for status (need protocol interface)")?;
    let device = api.open_path(dev_info.path())?;
    println!(
        "# commander-core status (iface {} path {})",
        dev_info.interface_number(),
        dev_info.path().to_string_lossy()
    );
    cc_send_command(&device, CC_CMD_WAKE, &[])?;
    let fw = cc_send_command(&device, CC_CMD_GET_FIRMWARE, &[])?;
    if fw.len() >= 6 {
        println!("Firmware Version: {}.{}.{}", fw[3], fw[4], fw[5]);
    }
    if let Ok(led) = cc_read_data(&device, CC_MODE_LED_COUNT, CC_DATA_TYPE_LED_COUNT) {
        if !led.is_empty() {
            let num = led[0] as usize;
            println!("LED Channels: {}", num);
            let led_data = &led[1..];
            for i in 0..num {
                if i * 4 + 4 <= led_data.len() {
                    let mode = u16::from_le_bytes([led_data[i * 4], led_data[i * 4 + 1]]);
                    let count = u16::from_le_bytes([led_data[i * 4 + 2], led_data[i * 4 + 3]]);
                    let connected = mode == 0x0002;
                    println!(
                        "  Port {}: connected={} leds={} (mode=0x{:04X})",
                        i, connected, count, mode
                    );
                }
            }
        }
    }
    if let Ok(fcs) = cc_read_data(
        &device,
        CC_MODE_CONNECTED_SPEEDS,
        CC_DATA_TYPE_CONNECTED_SPEEDS,
    ) {
        if !fcs.is_empty() {
            let num = fcs[0] as usize;
            for i in 0..num {
                if i + 1 < fcs.len() {
                    let state = fcs[i + 1];
                    println!("  FanPort {} connected={}", i, state == 0x07);
                }
            }
        }
    }
    if let Ok(spd) = cc_read_data(&device, CC_MODE_GET_SPEEDS, CC_DATA_TYPE_SPEEDS) {
        if !spd.is_empty() {
            let num = spd[0] as usize;
            for i in 0..num {
                let off = 1 + i * 2;
                if off + 1 < spd.len() {
                    let rpm = u16::from_le_bytes([spd[off], spd[off + 1]]);
                    println!("  Speed{}: {} rpm", i, rpm);
                }
            }
        }
    }
    if let Ok(tmp) = cc_read_data(&device, CC_MODE_GET_TEMPS, CC_DATA_TYPE_TEMPS) {
        if !tmp.is_empty() {
            let num = tmp[0] as usize;
            for i in 0..num {
                let off = 1 + i * 3;
                if off + 2 < tmp.len() {
                    let connected = tmp[off] == 0x00;
                    if connected {
                        let t = u16::from_le_bytes([tmp[off + 1], tmp[off + 2]]) as f32 / 10.0;
                        println!("  Temp{}: {:.1} C", i, t);
                    } else {
                        println!("  Temp{}: <disconnected>", i);
                    }
                }
            }
        }
    }
    cc_send_command(&device, CC_CMD_SLEEP, &[])?;
    Ok(())
}
