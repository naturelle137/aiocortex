//! Set a fixed hardware duty percentage for a single channel.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid};
use anyhow::{Context, Result};
use hidapi::HidApi;
use tracing::debug;

/// Apply a fixed duty cycle (0–100%) to a given channel.
///
/// The command rewrites the speed mode table marking the selected channel as fixed (0x00) then
/// updates the fixed percent table. A quick speed snapshot (if available) is printed.
pub fn run(
    api: &HidApi,
    product_id: Option<String>,
    interface: Option<i32>,
    channel: u8,
    duty: u16,
) -> Result<()> {
    if duty > 100 {
        anyhow::bail!("duty must be 0..100");
    }
    if channel > 6 {
        anyhow::bail!("channel must be 0..6 (0 pump/EXT, 1..6 fans)");
    }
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
        .context("No matching device for SetFixedSpeed")?;
    let device = api.open_path(dev_info.path())?;
    println!(
        "# set-fixed-speed iface={} channel={} duty={}%",
        dev_info.interface_number(),
        channel,
        duty
    );
    cc_send_command(&device, CC_CMD_WAKE, &[])?;
    let mut modes = match cc_read_data(&device, CC_MODE_HW_SPEED_MODE, CC_DATA_TYPE_HW_SPEED_MODE) {
        Ok(v) => v,
        Err(e) => {
            debug!("failed reading speed mode data: {e:?}");
            Vec::new()
        }
    };
    if modes.is_empty() {
        modes = vec![7, 0, 0, 0, 0, 0, 0, 0];
        debug!("constructed fallback modes table: {:?}", modes);
    }
    if !modes.is_empty() {
        let device_count = modes[0] as usize;
        let expected_len = device_count + 1;
        if modes.len() > expected_len {
            modes.truncate(expected_len);
        }
        if channel as usize >= device_count {
            anyhow::bail!("channel index {channel} >= device_count {device_count}");
        }
        modes[channel as usize + 1] = 0x00;
        debug!("writing modes slice: {:02X?}", modes);
        cc_write_data(
            &device,
            CC_MODE_HW_SPEED_MODE,
            CC_DATA_TYPE_HW_SPEED_MODE,
            &modes,
        )?;
    }
    let mut fixed = match cc_read_data(
        &device,
        CC_MODE_HW_FIXED_PERCENT,
        CC_DATA_TYPE_HW_FIXED_PERCENT,
    ) {
        Ok(v) => v,
        Err(e) => {
            debug!("failed reading fixed percent table: {e:?}");
            Vec::new()
        }
    };
    if fixed.is_empty() {
        let ports = *modes.first().unwrap_or(&7) as usize;
        fixed = Vec::with_capacity(1 + ports * 2);
        fixed.push(ports as u8);
        for _ in 0..ports {
            fixed.extend_from_slice(&0u16.to_le_bytes());
        }
    }
    if !fixed.is_empty() {
        let device_count = fixed[0] as usize;
        let expected_len = 1 + device_count * 2;
        if fixed.len() > expected_len {
            fixed.truncate(expected_len);
        }
        if channel as usize >= device_count {
            anyhow::bail!("channel index {channel} >= device_count {device_count} (fixed table)");
        }
        let idx = channel as usize * 2 + 1;
        let duty_le = duty.to_le_bytes();
        fixed[idx] = duty_le[0];
        fixed[idx + 1] = duty_le[1];
        cc_write_data(
            &device,
            CC_MODE_HW_FIXED_PERCENT,
            CC_DATA_TYPE_HW_FIXED_PERCENT,
            &fixed,
        )?;
    }
    if let Ok(spd) = cc_read_data(&device, CC_MODE_GET_SPEEDS, CC_DATA_TYPE_SPEEDS) {
        if !spd.is_empty() && spd.len() >= (1 + (channel as usize * 2) + 2) {
            let off = 1 + channel as usize * 2;
            let rpm = u16::from_le_bytes([spd[off], spd[off + 1]]);
            println!("Applied duty {duty}% -> immediate rpm snapshot: {rpm}");
        } else {
            println!("Applied duty {duty}% (speed table length insufficient to read channel rpm)");
        }
    } else {
        println!("Applied duty {duty}% (could not re-read speeds)");
    }
    cc_send_command(&device, CC_CMD_SLEEP, &[])?;
    Ok(())
}
