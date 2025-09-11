//! List connected HID devices (filtered to Corsair by default).
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::protocol::CORSAIR_VENDOR_ID;
use anyhow::Result;
use hidapi::HidApi;

/// List HID devices.
///
/// When `all` is false the output is restricted to entries whose vendor id matches
/// `CORSAIR_VENDOR_ID`. Each line includes path, VID/PID, interface, usage page, usage and
/// the (optional) product string.
///
/// Example:
/// ```text
/// PATH=/dev/hidraw3 VID=0x1B1C PID=0x0C1A IFACE=0 USAGE_PAGE=0xFF00 USAGE=0x0002 Commander Core
/// ```
pub fn run(api: &HidApi, all: bool) -> Result<()> {
    for dev in api.device_list() {
        if !all && dev.vendor_id() != CORSAIR_VENDOR_ID {
            continue;
        }
        let name = dev.product_string().unwrap_or("<unknown>");
        let iface = dev.interface_number();
        let usage_page = dev.usage_page();
        let usage = dev.usage();
        let usage_page_s = if usage_page != 0 {
            format!("0x{usage_page:04X}")
        } else {
            "?".into()
        };
        let usage_s = if usage != 0 {
            format!("0x{usage:04X}")
        } else {
            "?".into()
        };
        println!(
            "PATH={} VID=0x{:04X} PID=0x{:04X} IFACE={} USAGE_PAGE={} USAGE={} {}",
            dev.path().to_string_lossy(),
            dev.vendor_id(),
            dev.product_id(),
            iface,
            usage_page_s,
            usage_s,
            name
        );
    }
    Ok(())
}
