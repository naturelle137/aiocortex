//! Capture raw inbound HID packets to a timestamped log for reverse engineering / auditing.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::{protocol::*, util::parse_hex_pid, version};
use anyhow::{Context, Result};
use hidapi::HidApi;
use std::{
    fs::File,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};
use tracing::{debug, error, info};

/// Monitor inbound packets with microsecond timestamps until Ctrl+C or optional `max` duration.
///
/// Output format: `<unix_micros> HEX..` one line per packet.
pub fn run(
    api: &HidApi,
    product_id: Option<String>,
    interface: Option<i32>,
    output: Option<PathBuf>,
    interval: Duration,
    max: Option<Duration>,
) -> Result<()> {
    let pid_opt = if let Some(pid_str) = product_id {
        Some(parse_hex_pid(&pid_str)?)
    } else {
        None
    };
    let device_info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == CORSAIR_VENDOR_ID
                && pid_opt.map(|pid| d.product_id() == pid).unwrap_or(true)
                && interface
                    .map(|ifn| d.interface_number() == ifn)
                    .unwrap_or(true)
        })
        .context("No matching device found")?;
    let path = device_info.path().to_string_lossy().into_owned();
    let product_id_v = device_info.product_id();
    let product_name = device_info.product_string().unwrap_or("<unknown>");
    info!(
        path,
        product_id = product_id_v,
        product_name,
        "Opening device"
    );
    let device = api.open_path(device_info.path())?;
    let start = Instant::now();
    let mut file = File::create(output.unwrap_or_else(|| {
        let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
        PathBuf::from(format!("aiocortex-{ts}.log"))
    }))?;
    writeln!(file, "# aiocortex {}", version::version_string())?;
    writeln!(
        file,
        "# Device: VID=0x{:04X} PID=0x{:04X} {product_name}",
        CORSAIR_VENDOR_ID, product_id_v
    )?;
    writeln!(file, "# Start: {}", chrono::Utc::now().to_rfc3339())?;
    let running = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    {
        let r = running.clone();
        ctrlc::set_handler(move || {
            r.store(false, std::sync::atomic::Ordering::SeqCst);
        })?;
    }
    let mut buf = [0u8; 520];
    while running.load(std::sync::atomic::Ordering::SeqCst) {
        match device.read_timeout(&mut buf, interval.as_millis() as i32) {
            Ok(n) if n > 0 => {
                let ts = chrono::Utc::now().timestamp_micros();
                let slice = &buf[..n];
                let hex_line = slice
                    .iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(" ");
                writeln!(file, "{ts} {hex_line}")?;
                debug!(n, "Packet captured");
            }
            Ok(_) => {}
            Err(e) => error!(error=?e, "Read error"),
        }
        if let Some(maxd) = max {
            if start.elapsed() >= maxd {
                break;
            }
        }
    }
    writeln!(file, "# End: {}", chrono::Utc::now().to_rfc3339())?;
    info!("Monitoring ended");
    Ok(())
}
