//! Periodically sample fan speeds & temperatures with inline updating or CSV logging.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid};
use anyhow::{Context, Result};
use chrono;
use hidapi::HidApi;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::{
    io::{self, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

/// Options for the watch command.
/// * `interval` – poll period
/// * `max` – optional total runtime limit
/// * `csv` – append CSV of samples when provided
/// * `mock` – generate synthetic data (no device required)
/// * `force_inline` – force in‑place terminal updates even if stdout not a TTY
pub struct WatchOptions {
    pub product_id: Option<String>,
    pub interface: Option<i32>,
    pub interval: Duration,
    pub max: Option<Duration>,
    pub csv: Option<PathBuf>,
    pub mock: bool,
    pub force_inline: bool,
}

pub fn run(api: &HidApi, opts: WatchOptions) -> Result<()> {
    let WatchOptions {
        product_id,
        interface,
        interval,
        max,
        csv,
        mock,
        force_inline,
    } = opts;
    let pid_opt = if let Some(pid_str) = product_id {
        Some(parse_hex_pid(&pid_str)?)
    } else {
        None
    };
    let iface_match = interface.unwrap_or(0);
    let (dev_info_opt, device_opt) = if mock {
        (None, None)
    } else {
        let dev_info = api
            .device_list()
            .find(|d| {
                d.vendor_id() == CORSAIR_VENDOR_ID
                    && pid_opt.map(|pid| d.product_id() == pid).unwrap_or(true)
                    && d.interface_number() == iface_match
            })
            .context("No matching device for watch")?;
        let device = api.open_path(dev_info.path())?;
        (Some(dev_info.clone()), Some(device))
    };
    let start = Instant::now();
    let running = Arc::new(AtomicBool::new(true));
    {
        let r = running.clone();
        ctrlc::set_handler(move || {
            r.store(false, Ordering::SeqCst);
        })
        .ok();
    }
    let mut file = if let Some(p) = csv.clone() {
        Some(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)?,
        )
    } else {
        None
    };
    if let Some(f) = file.as_mut() {
        if f.metadata()?.len() == 0 {
            writeln!(f, "timestamp_iso,elapsed_s,pump_or_fan0_rpm,fan1_rpm,fan2_rpm,fan3_rpm,fan4_rpm,fan5_rpm,fan6_rpm,temp0_c,temp1_c")?;
        }
    }
    if mock {
        println!("Watching speeds & temps (MOCK MODE), Ctrl+C to stop...");
    } else {
        println!(
            "Watching speeds & temps (iface {}), Ctrl+C to stop...",
            dev_info_opt.unwrap().interface_number()
        );
    }
    let env_force = std::env::var("AIOCORTEX_FORCE_INLINE")
        .ok()
        .map(|v| matches!(v.as_str(), "1" | "true" | "TRUE" | "yes" | "on"));
    let is_tty = atty::is(atty::Stream::Stdout);
    let inline_mode = force_inline || env_force.unwrap_or(false) || is_tty;
    #[cfg(windows)]
    if is_tty {
        use windows_sys::Win32::System::Console::{
            GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
            STD_OUTPUT_HANDLE,
        };
        unsafe {
            // Clippy (windows): unnecessary cast (STD_OUTPUT_HANDLE already u32)
            let handle = GetStdHandle(STD_OUTPUT_HANDLE);
            let mut mode: u32 = 0;
            if GetConsoleMode(handle, &mut mode) != 0 {
                SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    }
    const BLOCK_LINES: usize = 9; // 7 speeds + 2 temps
    let mut first_cycle = true;
    let mut iter_counter: u64 = 0;
    // Remember last plausible values to mask transient nonsense readings
    let mut last_speed: [Option<u16>; 7] = [None; 7];
    let mut last_temp: [Option<f32>; 2] = [None; 2];
    if inline_mode {
        print!("\x1b[?25l");
        io::stdout().flush().ok();
    }
    while running.load(Ordering::SeqCst) {
        let iter_start = Instant::now();
        let mut speeds_out: [Option<u16>; 7] = [None; 7];
        let mut temps_out: [Option<f32>; 2] = [None; 2];
        if mock {
            // Deterministic pseudo-random-ish pattern
            for (i, slot) in speeds_out.iter_mut().enumerate() {
                let base = 500 + i as u16 * 150;
                let wiggle = (iter_counter as u16 * 37 + i as u16 * 53) % 400;
                *slot = Some(base + wiggle);
            }
            temps_out[0] = Some(30.0 + ((iter_counter % 25) as f32) * 0.1);
            temps_out[1] = Some(31.5 + ((iter_counter % 30) as f32) * 0.1);
        } else if let Some(ref device) = device_opt {
            cc_send_command(device, CC_CMD_WAKE, &[]).ok();
            if let Ok(spd) = cc_read_data(device, CC_MODE_GET_SPEEDS, CC_DATA_TYPE_SPEEDS) {
                if let Some((&count, rest)) = spd.split_first() {
                    for (i, slot) in speeds_out.iter_mut().enumerate().take(count as usize) {
                        let off = i * 2;
                        if off + 1 < rest.len() {
                            *slot = Some(u16::from_le_bytes([rest[off], rest[off + 1]]));
                        }
                    }
                }
            }
            if let Ok(tmp) = cc_read_data(device, CC_MODE_GET_TEMPS, CC_DATA_TYPE_TEMPS) {
                if let Some((&count, rest)) = tmp.split_first() {
                    for (i, slot) in temps_out.iter_mut().enumerate().take(count as usize) {
                        let off = i * 3;
                        if off + 2 < rest.len() && rest[off] == 0x00 {
                            *slot = Some(
                                u16::from_le_bytes([rest[off + 1], rest[off + 2]]) as f32 / 10.0,
                            );
                        }
                    }
                }
            }
            cc_send_command(device, CC_CMD_SLEEP, &[]).ok();
        }
        iter_counter = iter_counter.wrapping_add(1);
        // Filtering helpers
        fn plausible_speed(rpm: Option<u16>) -> Option<u16> {
            match rpm {
                Some(r) if r > 100 && r < 10_000 => Some(r),
                _ => None,
            }
        }
        fn plausible_temp(t: Option<f32>) -> Option<f32> {
            match t {
                Some(v) if (0.0..95.0).contains(&v) => Some(v),
                _ => None,
            }
        }

        // Apply plausibility & smoothing (fallback to last good value if current invalid)
        for i in 0..7 {
            let cur = plausible_speed(speeds_out[i]);
            if let Some(v) = cur {
                last_speed[i] = Some(v);
            } else if last_speed[i].is_some() {
                speeds_out[i] = last_speed[i];
            } else {
                speeds_out[i] = None;
            }
        }
        for i in 0..2 {
            let cur = plausible_temp(temps_out[i]);
            if let Some(v) = cur {
                last_temp[i] = Some(v);
            } else if last_temp[i].is_some() {
                temps_out[i] = last_temp[i];
            } else {
                temps_out[i] = None;
            }
        }

        let now = chrono::Utc::now();
        let elapsed = start.elapsed().as_secs_f32();
        if let Some(f) = file.as_mut() {
            writeln!(
                f,
                "{},{:.3},{}",
                now.to_rfc3339(),
                elapsed,
                [
                    speeds_out[0].map(|v| v.to_string()).unwrap_or_default(),
                    speeds_out[1].map(|v| v.to_string()).unwrap_or_default(),
                    speeds_out[2].map(|v| v.to_string()).unwrap_or_default(),
                    speeds_out[3].map(|v| v.to_string()).unwrap_or_default(),
                    speeds_out[4].map(|v| v.to_string()).unwrap_or_default(),
                    speeds_out[5].map(|v| v.to_string()).unwrap_or_default(),
                    speeds_out[6].map(|v| v.to_string()).unwrap_or_default(),
                    temps_out[0]
                        .map(|v| format!("{:.1}", v))
                        .unwrap_or_default(),
                    temps_out[1]
                        .map(|v| format!("{:.1}", v))
                        .unwrap_or_default(),
                ]
                .join(",")
            )?;
        } else {
            let mut lines: [String; BLOCK_LINES] = Default::default();
            for i in 0..7 {
                lines[i] = match speeds_out[i] {
                    Some(rpm) => format!("  Speed{}: {:4} rpm", i, rpm),
                    None => format!("  Speed{}:    - rpm", i),
                };
            }
            for i in 0..2 {
                lines[7 + i] = match temps_out[i] {
                    Some(t) => format!("  Temp{}: {:4.1} C", i, t),
                    None => format!("  Temp{}:   -   C", i),
                };
            }
            if inline_mode {
                if first_cycle {
                    first_cycle = false;
                } else {
                    // Move cursor back up to start of block
                    print!("\x1b[{}A", BLOCK_LINES);
                }
                for l in lines.iter() {
                    // Clear line, print, newline
                    print!("\x1b[2K{}\r\n", l);
                }
                io::stdout().flush().ok();
            } else {
                if first_cycle {
                    first_cycle = false;
                }
                for l in &lines {
                    println!("{}", l);
                }
            }
        }
        if let Some(maxd) = max {
            if start.elapsed() >= maxd {
                break;
            }
        }
        let work = iter_start.elapsed();
        if work < interval {
            std::thread::sleep(interval - work);
        }
    }
    if inline_mode {
        println!("\x1b[?25h");
        io::stdout().flush().ok();
    }
    Ok(())
}
