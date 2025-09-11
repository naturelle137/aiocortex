//! Display raw HID report descriptor (Linux only helper).
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use anyhow::Result;
use hidapi::HidApi;

#[cfg(target_os = "linux")]
use crate::{protocol::*, util::parse_hex_pid};
#[cfg(target_os = "linux")]
use anyhow::Context;

#[cfg(target_os = "linux")]
pub fn run(api: &HidApi, product_id: Option<String>, interface: Option<i32>) -> Result<()> {
    let pid_opt = if let Some(pid_str) = product_id {
        Some(parse_hex_pid(&pid_str)?)
    } else {
        None
    };
    let dev_info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == CORSAIR_VENDOR_ID
                && pid_opt.map(|pid| d.product_id() == pid).unwrap_or(true)
                && interface
                    .map(|ifn| d.interface_number() == ifn)
                    .unwrap_or(true)
        })
        .context("No matching device for descriptor")?;
    let path = dev_info.path().to_string_lossy().into_owned();
    if !path.starts_with("/dev/hidraw") {
        println!("Path {path} is not a hidraw device; cannot read descriptor directly");
        return Ok(());
    }
    let fname = std::path::Path::new(&path)
        .file_name()
        .and_then(|s| s.to_str())
        .context("Bad hidraw path")?;
    let sys_path = format!("/sys/class/hidraw/{}/device/report_descriptor", fname);
    match std::fs::read(&sys_path) {
        Ok(bytes) => {
            println!("Report descriptor ({} bytes):", bytes.len());
            for (i, chunk) in bytes.chunks(16).enumerate() {
                let offs = i * 16;
                let hex = chunk
                    .iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("  {:04X}: {hex}", offs);
            }
        }
        Err(e) => println!("Failed to read {sys_path}: {e}"),
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn run(_api: &HidApi, _product_id: Option<String>, _interface: Option<i32>) -> Result<()> {
    println!("Descriptor retrieval currently only implemented for Linux hidraw paths");
    Ok(())
}
