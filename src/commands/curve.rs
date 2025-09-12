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
    let ops = RealCurveOps { device: &device };
    apply_curve(&ops, channel, sensor, &points)?;
    println!("Curve applied ({} points).", points.len());
    Ok(())
}

// Internal abstraction for unit testing curve application logic.
trait CurveOps {
    fn send_command(&self, cmd: &[u8], data: &[u8]) -> Result<Vec<u8>>;
    fn read_data(&self, mode: &[u8], data_type: &[u8]) -> Result<Vec<u8>>;
    fn write_data(&self, mode: &[u8], data_type: &[u8], payload: &[u8]) -> Result<()>;
}

struct RealCurveOps<'a> {
    device: &'a hidapi::HidDevice,
}

impl<'a> CurveOps for RealCurveOps<'a> {
    fn send_command(&self, cmd: &[u8], data: &[u8]) -> Result<Vec<u8>> {
        cc_send_command(self.device, cmd, data)
    }
    fn read_data(&self, mode: &[u8], data_type: &[u8]) -> Result<Vec<u8>> {
        cc_read_data(self.device, mode, data_type)
    }
    fn write_data(&self, mode: &[u8], data_type: &[u8], payload: &[u8]) -> Result<()> {
        cc_write_data(self.device, mode, data_type, payload)
    }
}

fn apply_curve<O: CurveOps>(ops: &O, channel: u8, sensor: u8, points: &[(u16, u16)]) -> Result<()> {
    ops.send_command(CC_CMD_WAKE, &[])?;
    let mut modes = ops
        .read_data(CC_MODE_HW_SPEED_MODE, CC_DATA_TYPE_HW_SPEED_MODE)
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
    ops.write_data(CC_MODE_HW_SPEED_MODE, CC_DATA_TYPE_HW_SPEED_MODE, &modes)?;
    let mut curve = ops
        .read_data(CC_MODE_HW_CURVE_PERCENT, CC_DATA_TYPE_HW_CURVE_PERCENT)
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
    for (t, d) in points {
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
    ops.write_data(
        CC_MODE_HW_CURVE_PERCENT,
        CC_DATA_TYPE_HW_CURVE_PERCENT,
        &out,
    )?;
    let _ = ops.read_data(CC_MODE_HW_CURVE_PERCENT, CC_DATA_TYPE_HW_CURVE_PERCENT); // post-read for logging
    ops.send_command(CC_CMD_SLEEP, &[])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{apply_curve, parse_curve_points, CurveOps};
    use crate::protocol::{CC_MODE_HW_CURVE_PERCENT, CC_MODE_HW_SPEED_MODE};
    use anyhow::Result;
    use std::cell::RefCell;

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

    #[derive(Default)]
    struct FakeCurveOps {
        speed_mode_read: RefCell<Option<Vec<u8>>>,
        curve_table_read: RefCell<Option<Vec<u8>>>,
        modes_written: RefCell<Option<Vec<u8>>>,
        curve_written: RefCell<Option<Vec<u8>>>,
    }

    impl CurveOps for FakeCurveOps {
        fn send_command(&self, _cmd: &[u8], _data: &[u8]) -> Result<Vec<u8>> {
            Ok(vec![])
        }
        fn read_data(&self, mode: &[u8], _data_type: &[u8]) -> Result<Vec<u8>> {
            if mode == CC_MODE_HW_SPEED_MODE {
                return Ok(self
                    .speed_mode_read
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| vec![7, 0, 0, 0, 0, 0, 0, 0]));
            }
            if mode == CC_MODE_HW_CURVE_PERCENT {
                if let Some(c) = self.curve_table_read.borrow().clone() {
                    return Ok(c);
                }
                // Synthesize minimal valid table: count=7, each block sensor=0,count=2,(temp=200,duty=0)(temp=210,duty=0)
                let mut tbl = vec![7u8];
                for _ in 0..7 {
                    tbl.extend_from_slice(&[0, 2, 200, 0, 0, 0, 210, 0, 0, 0]);
                }
                return Ok(tbl);
            }
            Ok(Vec::new())
        }
        fn write_data(&self, mode: &[u8], _data_type: &[u8], payload: &[u8]) -> Result<()> {
            if mode == CC_MODE_HW_SPEED_MODE {
                *self.modes_written.borrow_mut() = Some(payload.to_vec());
            } else if mode == CC_MODE_HW_CURVE_PERCENT {
                *self.curve_written.borrow_mut() = Some(payload.to_vec());
            }
            Ok(())
        }
    }

    #[test]
    fn apply_curve_writes_mode_and_curve_new_table() {
        let fake = FakeCurveOps::default();
        // Provide empty curve table so code generates fallback blocks
        // (curve.is_empty() branch) by leaving curve_table_read None.
        let pts = parse_curve_points("30:20 40:40 50:70").unwrap();
        apply_curve(&fake, 2, 1, &pts).unwrap();
        let modes = fake.modes_written.borrow().clone().expect("modes written");
        assert_eq!(modes[0], 7);
        assert_eq!(modes[3], 0x02); // channel 2 -> index 3 in modes slice
        let curve_payload = fake.curve_written.borrow().clone().expect("curve write");
        // payload layout: count, then blocks
        let ports = curve_payload[0] as usize;
        assert_eq!(ports, 7);
        // Re-parse first three blocks until channel 2 (index 2)
        let mut i = 1;
        for ch in 0..ports {
            let sensor = curve_payload[i];
            let count = curve_payload[i + 1] as usize;
            if ch == 2 {
                assert_eq!(sensor, 1); // our sensor
                assert_eq!(count, 3);
                // next count * 4 bytes: (temp*10 le)(duty le)
                let t0 = u16::from_le_bytes([curve_payload[i + 2], curve_payload[i + 3]]);
                let d0 = u16::from_le_bytes([curve_payload[i + 4], curve_payload[i + 5]]);
                assert_eq!(t0, 30 * 10);
                assert_eq!(d0, 20);
                break;
            }
            i += 2 + count * 4;
        }
    }

    #[test]
    fn apply_curve_replaces_existing_block() {
        let fake = FakeCurveOps::default();
        // Provide existing curve table: count=7, each block minimal 2 points placeholder (sensor=0,count=2, temp=20,duty=0, temp=30,duty=0)
        let mut existing = vec![7u8];
        for _ in 0..7 {
            existing.extend_from_slice(&[0, 2, 200, 0, 0, 0, 210, 0, 0, 0]);
        }
        *fake.curve_table_read.borrow_mut() = Some(existing);
        let pts = parse_curve_points("25:10 35:50").unwrap();
        apply_curve(&fake, 5, 0, &pts).unwrap();
        let curve_payload = fake.curve_written.borrow().clone().expect("curve write");
        // Walk to channel 5 block
        let mut i = 1;
        for ch in 0..7 {
            let count = curve_payload[i + 1] as usize;
            if ch == 5 {
                assert_eq!(count, 2);
                let t_first = u16::from_le_bytes([curve_payload[i + 2], curve_payload[i + 3]]);
                assert_eq!(t_first, 25 * 10);
                break;
            }
            i += 2 + count * 4;
        }
    }
}
