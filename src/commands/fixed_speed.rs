//! Set a fixed hardware duty percentage for a single channel.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid};
use anyhow::{Context, Result};
use hidapi::HidApi;
use tracing::debug;

// Internal abstraction to allow unit testing without real HID hardware.
trait HwOps {
    fn send_command(&self, cmd: &[u8], data: &[u8]) -> Result<Vec<u8>>;
    fn read_data(&self, mode: &[u8], data_type: &[u8]) -> Result<Vec<u8>>;
    fn write_data(&self, mode: &[u8], data_type: &[u8], payload: &[u8]) -> Result<()>;
}

struct RealOps<'a> {
    device: &'a hidapi::HidDevice,
}

impl<'a> HwOps for RealOps<'a> {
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
    validate_inputs(channel, duty)?;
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
    let ops = RealOps { device: &device };
    apply_fixed_speed(&ops, channel, duty)?;
    Ok(())
}

fn apply_fixed_speed<O: HwOps>(ops: &O, channel: u8, duty: u16) -> Result<()> {
    ops.send_command(CC_CMD_WAKE, &[])?;
    let mut modes = match ops.read_data(CC_MODE_HW_SPEED_MODE, CC_DATA_TYPE_HW_SPEED_MODE) {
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
        ops.write_data(
            CC_MODE_HW_SPEED_MODE,
            CC_DATA_TYPE_HW_SPEED_MODE,
            &modes,
        )?;
    }
    let mut fixed = match ops.read_data(CC_MODE_HW_FIXED_PERCENT, CC_DATA_TYPE_HW_FIXED_PERCENT) {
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
        ops.write_data(
            CC_MODE_HW_FIXED_PERCENT,
            CC_DATA_TYPE_HW_FIXED_PERCENT,
            &fixed,
        )?;
    }
    if let Ok(spd) = ops.read_data(CC_MODE_GET_SPEEDS, CC_DATA_TYPE_SPEEDS) {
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
    ops.send_command(CC_CMD_SLEEP, &[])?;
    Ok(())
}

fn validate_inputs(channel: u8, duty: u16) -> Result<()> {
    if duty > 100 {
        anyhow::bail!("duty must be 0..100");
    }
    if channel > 6 {
        anyhow::bail!("channel must be 0..6 (0 pump/EXT, 1..6 fans)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{apply_fixed_speed, run, validate_inputs, HwOps};
    use crate::protocol::{CC_MODE_GET_SPEEDS, CC_MODE_HW_FIXED_PERCENT, CC_MODE_HW_SPEED_MODE};
    use anyhow::Result;
    use hidapi::HidApi;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeOps {
        modes_written: RefCell<Option<Vec<u8>>>,
        fixed_written: RefCell<Option<Vec<u8>>>,
        speeds_return: RefCell<Vec<u8>>,
    }

    impl HwOps for FakeOps {
        fn send_command(&self, _cmd: &[u8], _data: &[u8]) -> Result<Vec<u8>> { Ok(vec![]) }
        fn read_data(&self, mode: &[u8], _data_type: &[u8]) -> Result<Vec<u8>> {
            if mode == CC_MODE_HW_SPEED_MODE {
                return Ok(vec![7, 1, 2, 3, 4, 5, 6, 7]);
            }
            if mode == CC_MODE_HW_FIXED_PERCENT {
                return Ok(Vec::new());
            }
            if mode == CC_MODE_GET_SPEEDS {
                return Ok(self.speeds_return.borrow().clone());
            }
            Ok(Vec::new())
        }
        fn write_data(&self, mode: &[u8], _data_type: &[u8], payload: &[u8]) -> Result<()> {
            if mode == CC_MODE_HW_SPEED_MODE {
                *self.modes_written.borrow_mut() = Some(payload.to_vec());
            } else if mode == CC_MODE_HW_FIXED_PERCENT {
                *self.fixed_written.borrow_mut() = Some(payload.to_vec());
            }
            Ok(())
        }
    }

    #[test]
    fn fixed_speed_reject_too_high_duty() {
        let result = validate_inputs(1, 150);
        assert!(result.is_err());
    }

    #[test]
    fn fixed_speed_reject_too_high_channel() {
        let result = validate_inputs(7, 50);
        assert!(result.is_err());
    }

    #[test]
    fn fixed_speed_accept_valid_duty() {
        let duty = rand::random::<u8>() % 100;
        let result = validate_inputs(2, duty as u16);
        assert!(result.is_ok());
    }

    #[test]
    fn fixed_speed_accept_valid_channel() {
        let channel = rand::random::<u8>() % 6 + 1;
        let result = validate_inputs(channel, 75);
        assert!(result.is_ok());
    }

    #[test]
    fn fixed_speed_accept_channel_zero() {
        let result = validate_inputs(0, 75);
        assert!(result.is_ok());
    }

    #[test]
    fn apply_fixed_speed_updates_tables() {
    let fake = FakeOps::default();
        // create speeds vector with room for channel 2 rpm (index offset = 1 + 2*2 =5, need bytes up to 6)
        let mut speeds = vec![7u8; 1 + 2 * 2 + 2];
        let rpm = 1234u16.to_le_bytes();
        let off = 1 + 2 * 2; // channel 2
        speeds[off] = rpm[0];
        speeds[off + 1] = rpm[1];
    *fake.speeds_return.borrow_mut() = speeds;
        apply_fixed_speed(&fake, 2, 55).unwrap();
    let modes = fake.modes_written.borrow().clone().expect("modes write");
        assert_eq!(modes[0], 7);
        assert_eq!(modes[3], 0x00); // channel 2 set to fixed mode
    let fixed = fake.fixed_written.borrow().clone().expect("fixed write");
        // first byte count, then pairs
        assert_eq!(fixed[0], 7);
        let idx = 2 * 2 + 1; // little endian duty position
        let duty_le = 55u16.to_le_bytes();
        assert_eq!(fixed[idx], duty_le[0]);
        assert_eq!(fixed[idx + 1], duty_le[1]);
    }

    #[test]
    fn run_errors_without_device() {
        let api = HidApi::new().unwrap();
        let err = run(&api, None, None, 1, 50).unwrap_err();
        assert!(err.to_string().contains("No matching device"));
    }
}