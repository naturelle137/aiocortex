// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use crate::version;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, about, version = version::version_string())]
pub struct Cli {
    /// Increase verbosity (-v, -vv)
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// List detected HID devices (filters to Corsair by default)
    List {
        #[arg(long)]
        all: bool,
    },
    /// Query device using Commander Core protocol (wake, gather status, sleep)
    Status {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long)]
        interface: Option<i32>,
    },
    /// Set a fixed speed percentage for a single channel
    SetFixedSpeed {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long)]
        interface: Option<i32>,
        #[arg(long)]
        channel: u8,
        #[arg(long)]
        duty: u16,
    },
    /// Set a hardware temperature -> duty curve (2-7 points)
    SetCurve {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long)]
        interface: Option<i32>,
        #[arg(long)]
        channel: u8,
        #[arg(long, default_value_t = 0)]
        sensor: u8,
        #[arg(long)]
        points: String,
    },
    /// Continuously poll speeds and temperatures
    Watch {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long)]
        interface: Option<i32>,
        #[arg(long, default_value_t = 1000)]
        interval_ms: u64,
        #[arg(long, default_value_t = 0)]
        max_seconds: u64,
        #[arg(long)]
        csv: Option<PathBuf>,
        #[arg(long, default_value_t = false)]
        mock: bool,
        #[arg(
            long,
            default_value_t = false,
            help = "Force inline (in-place) updating even if stdout not detected as TTY"
        )]
        force_inline: bool,
    },
    /// Monitor traffic and log packets
    Monitor {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long)]
        interface: Option<i32>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, default_value_t = 50)]
        interval_ms: u64,
        #[arg(long, default_value_t = 0)]
        max_seconds: u64,
    },
    /// Scan all matching interfaces
    Scan {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long, default_value_t = 3)]
        per_interface_seconds: u64,
    },
    /// Probe feature reports & quick reads
    Probe {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long, default_value = "01,02,03,04,05,06,07,08,09,0A,0B,0C")]
        report_ids: String,
        #[arg(long, default_value_t = 2)]
        read_seconds: u64,
    },
    /// Send an arbitrary report
    Send {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long)]
        interface: Option<i32>,
        #[arg(long)]
        data: String,
        #[arg(long, default_value_t = false)]
        feature: bool,
        #[arg(long)]
        pad_len: Option<usize>,
        #[arg(long, default_value_t = 1)]
        repeat: u32,
        #[arg(long, default_value_t = 100)]
        interval_ms: u64,
    },
    /// Show HID report descriptor (Linux only)
    Descriptor {
        #[arg(long)]
        product_id: Option<String>,
        #[arg(long)]
        interface: Option<i32>,
    },
}
