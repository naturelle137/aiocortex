//! Send an arbitrary OUTPUT or FEATURE report to a matching device interface.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{
    protocol::*,
    util::{parse_hex_bytes, parse_hex_pid},
};
use anyhow::{Context, Result};
use hidapi::HidApi;
use std::time::Duration;

/// Options for arbitrary report send (reduces parameter count)
/// Options controlling report transmission.
pub struct SendOptions<'a> {
    pub product_id: Option<String>,
    pub interface: Option<i32>,
    pub data: &'a str,
    pub feature: bool,
    pub pad_len: Option<usize>,
    pub repeat: u32,
    pub interval: Duration,
}

/// Send the configured report one or more times with an optional delay between repeats.
pub fn run(api: &HidApi, opts: SendOptions<'_>) -> Result<()> {
    let SendOptions {
        product_id,
        interface,
        data,
        feature,
        pad_len,
        repeat,
        interval,
    } = opts;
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
        .context("No matching device for send")?;
    let mut bytes = parse_hex_bytes(data)?;
    if !feature && !bytes.is_empty() && bytes[0] != 0x00 {
        bytes.insert(0, 0x00);
    }
    if let Some(target) = pad_len {
        if bytes.len() < target {
            bytes.resize(target, 0);
        } else if bytes.len() > target {
            bytes.truncate(target);
        }
    }
    let device = api.open_path(dev_info.path())?;
    println!(
        "Sending {} byte {} report (repeat {repeat}) to IFACE={} PATH={}:",
        bytes.len(),
        if feature { "FEATURE" } else { "OUTPUT" },
        dev_info.interface_number(),
        dev_info.path().to_string_lossy()
    );
    let hex = bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ");
    println!("  DATA: {hex}");
    for i in 0..repeat {
        let res = match feature {
            true => device.send_feature_report(&bytes).map(|_| bytes.len()),
            false => device.write(&bytes),
        };
        match res {
            Ok(n) => println!("  [{}] sent {} bytes", i + 1, n),
            Err(e) => println!("  [{}] error: {e}", i + 1),
        }
        if i + 1 < repeat {
            std::thread::sleep(interval);
        }
    }
    Ok(())
}
