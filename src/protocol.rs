//! Low‑level protocol constants and helpers for interacting with the Corsair Commander Core.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use anyhow::{Context, Result};
use hidapi::HidDevice;
use tracing::debug;

/// USB vendor ID for Corsair.
pub const CORSAIR_VENDOR_ID: u16 = 0x1B1C;

// Report lengths
/// Device payload size (excluding initial report ID byte).
pub const CC_REPORT_LEN: usize = 96;
/// Total write length including the HID report ID prefix.
pub const CC_WRITE_TOTAL: usize = CC_REPORT_LEN + 1;

// Core command tuples
/// Transition device from low-power / idle into active state.
pub const CC_CMD_WAKE: &[u8] = &[0x01, 0x03, 0x00, 0x02];
pub const CC_CMD_SLEEP: &[u8] = &[0x01, 0x03, 0x00, 0x01];
pub const CC_CMD_GET_FIRMWARE: &[u8] = &[0x02, 0x13];
pub const CC_CMD_OPEN_ENDPOINT: &[u8] = &[0x0d, 0x00];
pub const CC_CMD_CLOSE_ENDPOINT: &[u8] = &[0x05, 0x01, 0x00];
pub const CC_CMD_READ_INITIAL: &[u8] = &[0x08, 0x00, 0x01];
pub const CC_CMD_READ_MORE: &[u8] = &[0x08, 0x00, 0x02];
pub const CC_CMD_READ_FINAL: &[u8] = &[0x08, 0x00, 0x03];

// Modes & data types
pub const CC_MODE_LED_COUNT: &[u8] = &[0x20];
pub const CC_DATA_TYPE_LED_COUNT: &[u8] = &[0x0f, 0x00];
pub const CC_MODE_GET_SPEEDS: &[u8] = &[0x17];
pub const CC_DATA_TYPE_SPEEDS: &[u8] = &[0x06, 0x00];
pub const CC_MODE_CONNECTED_SPEEDS: &[u8] = &[0x1a];
pub const CC_DATA_TYPE_CONNECTED_SPEEDS: &[u8] = &[0x09, 0x00];
pub const CC_MODE_GET_TEMPS: &[u8] = &[0x21];
pub const CC_DATA_TYPE_TEMPS: &[u8] = &[0x10, 0x00];
pub const CC_MODE_HW_SPEED_MODE: &[u8] = &[0x60, 0x6d];
pub const CC_DATA_TYPE_HW_SPEED_MODE: &[u8] = &[0x03, 0x00];
pub const CC_MODE_HW_FIXED_PERCENT: &[u8] = &[0x61, 0x6d];
pub const CC_DATA_TYPE_HW_FIXED_PERCENT: &[u8] = &[0x04, 0x00];
pub const CC_CMD_WRITE: &[u8] = &[0x06, 0x00];
pub const CC_CMD_WRITE_MORE: &[u8] = &[0x07, 0x00];
pub const CC_MODE_HW_CURVE_PERCENT: &[u8] = &[0x62, 0x6d];
pub const CC_DATA_TYPE_HW_CURVE_PERCENT: &[u8] = &[0x05, 0x00];

/// Send a raw command frame and wait for the first valid response packet.
///
/// The helper automatically writes a padded 97‑byte report (1 report id + 96 payload) and then
/// polls a small number of times for a response whose first byte is the report id (0x00) and whose
/// second byte echoes the command family. A vector containing the raw response bytes (including
/// report id) is returned.
pub fn cc_send_command(device: &HidDevice, command: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; CC_WRITE_TOTAL];
    buf[1] = 0x08; // header
    let cmd_start = 2;
    let data_start = cmd_start + command.len();
    if data_start + data.len() > CC_WRITE_TOTAL {
        anyhow::bail!("command+data exceed report length");
    }
    buf[cmd_start..cmd_start + command.len()].copy_from_slice(command);
    buf[data_start..data_start + data.len()].copy_from_slice(data);
    device.write(&buf).context("write command")?;
    let mut resp = vec![0u8; CC_WRITE_TOTAL];
    for _ in 0..10 {
        match device.read_timeout(&mut resp, 200) {
            Ok(n) if n > 0 => {
                let slice = &resp[..n];
                if slice[0] == 0x00 && slice.len() > 2 {
                    if slice[1] != command[0] {
                        debug!(
                            "response command mismatch: got {:02X} expected {:02X}",
                            slice[1], command[0]
                        );
                    }
                    return Ok(slice.to_vec());
                }
            }
            Ok(_) => {}
            Err(e) => return Err(e).context("read response"),
        }
    }
    anyhow::bail!(
        "no valid response after retries for command 0x{:02X}",
        command[0]
    );
}

/// Read a multi‑segment data response for a given logical `mode`.
///
/// The Commander Core exposes a small framing protocol: open endpoint → initial / more / final
/// packets → close endpoint. Each stage is requested with a dedicated command. The data bytes after
/// the small headers are concatenated and returned.
pub fn cc_read_data(device: &HidDevice, mode: &[u8], expected_data_type: &[u8]) -> Result<Vec<u8>> {
    cc_send_command(device, CC_CMD_OPEN_ENDPOINT, mode)?;
    let initial = cc_send_command(device, CC_CMD_READ_INITIAL, &[])?;
    let more = cc_send_command(device, CC_CMD_READ_MORE, &[])?;
    let final_part = cc_send_command(device, CC_CMD_READ_FINAL, &[])?;
    cc_send_command(device, CC_CMD_CLOSE_ENDPOINT, &[])?;
    if initial.len() >= 5
        && (initial[3] != expected_data_type[0] || initial[4] != expected_data_type[1])
    {
        debug!("data type mismatch for mode 0x{:02X}: expected {:02X} {:02X} got {:02X} {:02X} (continuing)", mode[0], expected_data_type[0], expected_data_type[1], initial[3], initial[4]);
    }
    let mut out = Vec::new();
    if initial.len() > 5 {
        out.extend_from_slice(&initial[5..]);
    }
    if more.len() > 3 {
        out.extend_from_slice(&more[3..]);
    }
    if final_part.len() > 3 {
        out.extend_from_slice(&final_part[3..]);
    }
    Ok(out)
}

/// Write a payload for a given `mode` and `data_type` using chunked write frames.
///
/// The first write includes length + data type headers; subsequent chunks are streamed with the
/// `CC_CMD_WRITE_MORE` command until the full payload is transmitted.
pub fn cc_write_data(
    device: &HidDevice,
    mode: &[u8],
    data_type: &[u8],
    payload: &[u8],
) -> Result<()> {
    let _ = cc_read_data(device, mode, data_type)?; // validate
    cc_send_command(device, CC_CMD_OPEN_ENDPOINT, mode)?;
    let max_first = CC_REPORT_LEN - 9;
    let total_len = payload.len();
    let mut offset = 0usize;
    let first_chunk = if total_len < max_first {
        total_len
    } else {
        max_first
    };
    let mut buf = Vec::with_capacity(2 + 2 + data_type.len() + first_chunk);
    let total_with_type = (payload.len() + data_type.len()) as u16;
    buf.extend_from_slice(&total_with_type.to_le_bytes());
    buf.extend_from_slice(&[0x00, 0x00]);
    buf.extend_from_slice(data_type);
    buf.extend_from_slice(&payload[..first_chunk]);
    cc_send_command(device, CC_CMD_WRITE, &buf)?;
    offset += first_chunk;
    let max_more = CC_REPORT_LEN - 3;
    while offset < total_len {
        let end = (offset + max_more).min(total_len);
        cc_send_command(device, CC_CMD_WRITE_MORE, &payload[offset..end])?;
        offset = end;
    }
    cc_send_command(device, CC_CMD_CLOSE_ENDPOINT, &[])?;
    Ok(())
}
