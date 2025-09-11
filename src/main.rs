// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use anyhow::Result;
use clap::Parser;
use hidapi::HidApi;

use aiocortex::commands::{
    curve, descriptor, fixed_speed, list, monitor, probe, scan, send, status, watch,
};
use aiocortex::{
    cli::{Cli, Commands},
    util::init_tracing,
};
use std::time::Duration;

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_tracing(cli.verbose);
    let api = HidApi::new()?;
    match cli.command {
        Commands::List { all } => list::run(&api, all)?,
        Commands::Status {
            product_id,
            interface,
        } => status::run(&api, product_id, interface)?,
        Commands::SetFixedSpeed {
            product_id,
            interface,
            channel,
            duty,
        } => fixed_speed::run(&api, product_id, interface, channel, duty)?,
        Commands::SetCurve {
            product_id,
            interface,
            channel,
            sensor,
            points,
        } => curve::run(&api, product_id, interface, channel, sensor, &points)?,
        Commands::Watch {
            product_id,
            interface,
            interval_ms,
            max_seconds,
            csv,
            mock,
            force_inline,
        } => {
            let interval = Duration::from_millis(interval_ms);
            let max = if max_seconds == 0 {
                None
            } else {
                Some(Duration::from_secs(max_seconds))
            };
            watch::run(
                &api,
                watch::WatchOptions {
                    product_id,
                    interface,
                    interval,
                    max,
                    csv,
                    mock,
                    force_inline,
                },
            )?;
        }
        Commands::Monitor {
            product_id,
            interface,
            output,
            interval_ms,
            max_seconds,
        } => {
            let interval = Duration::from_millis(interval_ms);
            let max = if max_seconds == 0 {
                None
            } else {
                Some(Duration::from_secs(max_seconds))
            };
            monitor::run(&api, product_id, interface, output, interval, max)?;
        }
        Commands::Scan {
            product_id,
            per_interface_seconds,
        } => scan::run(&api, product_id, Duration::from_secs(per_interface_seconds))?,
        Commands::Probe {
            product_id,
            report_ids,
            read_seconds,
        } => probe::run(&api, product_id, &report_ids, read_seconds)?,
        Commands::Send {
            product_id,
            interface,
            data,
            feature,
            pad_len,
            repeat,
            interval_ms,
        } => {
            send::run(
                &api,
                send::SendOptions {
                    product_id,
                    interface,
                    data: &data,
                    feature,
                    pad_len,
                    repeat,
                    interval: Duration::from_millis(interval_ms),
                },
            )?;
        }
        Commands::Descriptor {
            product_id,
            interface,
        } => descriptor::run(&api, product_id, interface)?,
    }
    Ok(())
}
