//! Define or update a hardware temperature → duty curve for one channel.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid};
use anyhow::{Context, Result};
use hidapi::HidApi;
use tracing::debug;

/// Parse a list of `temp:duty` points separated by space or comma.
///
/// Rules:
/// * 2–7 points
/// * temperature strictly ascending, 0–120°C
/// * duty 0–100%
fn parse_curve_points(spec: &str) -> Result<Vec<(u16, u16)>> {
    let mut pts = Vec::new();
    for tok in spec.replace(',', " ").split_whitespace() {
        let mut parts = tok.split(':');
        let t = parts.next().context("missing temperature")?;
        let d = parts.next().context("missing duty")?;
        if parts.next().is_some() {
            anyhow::bail!("too many ':' in point '{tok}'");
        }
        let temp: u16 = t.parse()?;
        let duty: u16 = d.parse()?;
        if duty > 100 {
            anyhow::bail!("duty > 100 in '{tok}'");
        }
        if temp > 120 {
            anyhow::bail!("temperature >120C in '{tok}'");
        }
        pts.push((temp, duty));
    }
    if pts.len() < 2 || pts.len() > 7 {
        anyhow::bail!("need 2..7 points, got {}", pts.len());
    }
    for w in pts.windows(2) {
        if w[0].0 >= w[1].0 {
            anyhow::bail!("temperatures must be strictly ascending");
        }
    }
    Ok(pts)
}

/// Apply a hardware curve for `channel` using `sensor` (0 or 1).
/// Existing curve blocks are read, the target channel block is replaced, then written back.
pub fn run(
    api: &HidApi,
    product_id: Option<String>,
    interface: Option<i32>,
    channel: u8,
    sensor: u8,
    points_spec: &str,
) -> Result<()> {
    if channel > 6 {
        anyhow::bail!("channel must be 0..6");
    }
    if sensor > 1 {
        anyhow::bail!("sensor must be 0 or 1");
    }
    let points = parse_curve_points(points_spec)?;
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
        .context("No matching device for SetCurve")?;
    let device = api.open_path(dev_info.path())?;
    println!(
        "# set-curve iface={} channel={} sensor={} points={}",
        dev_info.interface_number(),
        channel,
        sensor,
        points.len()
    );
    cc_send_command(&device, CC_CMD_WAKE, &[])?;
    let mut modes = cc_read_data(&device, CC_MODE_HW_SPEED_MODE, CC_DATA_TYPE_HW_SPEED_MODE)
        .unwrap_or_default();
    if modes.is_empty() {
        modes = vec![7, 0, 0, 0, 0, 0, 0, 0];
    }
    let device_count = *modes.first().unwrap_or(&7) as usize;
    let expected_len = device_count + 1;
    if modes.len() > expected_len {
        modes.truncate(expected_len);
    }
    if channel as usize >= device_count {
        anyhow::bail!("channel {channel} >= device_count {device_count}");
    }
    modes[channel as usize + 1] = 0x02;
    debug!("writing modes slice for curve: {:02X?}", modes);
    cc_write_data(
        &device,
        CC_MODE_HW_SPEED_MODE,
        CC_DATA_TYPE_HW_SPEED_MODE,
        &modes,
    )?;
    let mut curve = cc_read_data(
        &device,
        CC_MODE_HW_CURVE_PERCENT,
        CC_DATA_TYPE_HW_CURVE_PERCENT,
    )
    .unwrap_or_default();
    if curve.is_empty() {
        let ports = device_count;
        curve = vec![ports as u8];
        for _ in 0..ports {
            curve.extend_from_slice(&[sensor, 2, 20, 0, 20, 0]);
        }
    }
    let ports = curve[0] as usize;
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    let mut i = 1;
    for _p in 0..ports {
        if i + 2 > curve.len() {
            anyhow::bail!("malformed existing curve table");
        }
        let cnt = curve[i + 1] as usize;
        let blen = 2 + cnt * 4;
        if i + blen > curve.len() {
            anyhow::bail!("truncated curve block");
        }
        blocks.push(curve[i..i + blen].to_vec());
        i += blen;
    }
    if channel as usize >= blocks.len() {
        anyhow::bail!(
            "channel {channel} outside parsed blocks {}/{}",
            channel,
            blocks.len()
        );
    }
    let mut new_block = Vec::new();
    new_block.push(sensor);
    new_block.push(points.len() as u8);
    for (t, d) in &points {
        let t10 = t * 10;
        new_block.extend_from_slice(&t10.to_le_bytes());
        new_block.extend_from_slice(&d.to_le_bytes());
    }
    blocks[channel as usize] = new_block;
    let mut out = Vec::with_capacity(1 + blocks.iter().map(|b| b.len()).sum::<usize>());
    out.push(ports as u8);
    for b in &blocks {
        out.extend_from_slice(b);
    }
    cc_write_data(
        &device,
        CC_MODE_HW_CURVE_PERCENT,
        CC_DATA_TYPE_HW_CURVE_PERCENT,
        &out,
    )?;
    if let Ok(ver) = cc_read_data(
        &device,
        CC_MODE_HW_CURVE_PERCENT,
        CC_DATA_TYPE_HW_CURVE_PERCENT,
    ) {
        debug!("post-write curve payload: {:02X?}", ver);
    }
    cc_send_command(&device, CC_CMD_SLEEP, &[])?;
    println!("Curve applied ({} points).", points.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_curve_points;

    #[test]
    fn curve_valid_min_two() {
        let pts = parse_curve_points("20:10 30:50").unwrap();
        assert_eq!(pts, vec![(20, 10), (30, 50)]);
    }

    #[test]
    fn curve_valid_max_seven() {
        let spec = "10:0 20:10 30:20 40:30 50:40 60:50 70:60";
        let pts = parse_curve_points(spec).unwrap();
        assert_eq!(pts.len(), 7);
    }

    #[test]
    fn curve_reject_too_few() {
        assert!(parse_curve_points("10:0").is_err());
    }

    #[test]
    fn curve_reject_too_many() {
        let spec = "10:0 20:10 30:20 40:30 50:40 60:50 70:60 80:70";
        assert!(parse_curve_points(spec).is_err());
    }

    #[test]
    fn curve_reject_non_ascending() {
        assert!(parse_curve_points("10:0 10:5").is_err());
        assert!(parse_curve_points("20:0 10:5").is_err());
    }

    #[test]
    fn curve_reject_temp_high() {
        assert!(parse_curve_points("130:10 140:20").is_err());
    }

    #[test]
    fn curve_reject_duty_high() {
        assert!(parse_curve_points("10:101 20:100").is_err());
    }

    #[test]
    fn curve_reject_missing_parts() {
        assert!(parse_curve_points("10:").is_err());
        assert!(parse_curve_points(":10").is_err());
    }
}
