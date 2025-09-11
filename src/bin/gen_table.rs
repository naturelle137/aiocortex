// aiocortex - command table generator
// SPDX-License-Identifier: MIT
// Generates the README command reference between markers.

use aiocortex::cli::Cli;
use clap::CommandFactory;
use std::{fs, path::Path};

fn main() {
    let root = Cli::command();
    let mut rows = Vec::new();
    for sc in root.get_subcommands() {
        let name = sc.get_name().to_string();
        let about = sc.get_about().map(|s| s.to_string()).unwrap_or_default();
        // collect long option flags (skip auto help/version)
        let mut opts = Vec::new();
        for arg in sc.get_arguments() {
            if let Some(l) = arg.get_long() {
                if !arg.is_hide_set() && l != "help" && l != "version" {
                    opts.push(format!("--{l}"));
                }
            }
        }
        let key_opts = if opts.is_empty() {
            "-".to_string()
        } else {
            opts.join(", ")
        };
        rows.push((name, about, key_opts));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut table =
        String::from("| Command | Purpose | Key Options |\n|---------|---------|-------------|\n");
    for (n, a, o) in rows {
        let about_cell = if a.is_empty() {
            String::new()
        } else {
            a.replace('|', "\\|")
        };
        table.push_str(&format!("| `{}` | {} | {} |\n", n, about_cell, o));
    }

    let begin = "<!-- COMMANDS:BEGIN -->";
    let end = "<!-- COMMANDS:END -->";
    let readme_path = Path::new("README.md");
    let original = fs::read_to_string(readme_path).expect("read README");
    // Block without forced extra trailing newline to avoid duplicate blank lines when followed by existing newline
    let new_block = format!("{begin}\n{table}{end}");
    let updated = if let (Some(bi), Some(ei)) = (original.find(begin), original.find(end)) {
        let after_end = ei + end.len();
        let before = &original[..bi];
        let after = &original[after_end..];
        // Normalize: ensure at most one blank line immediately after the block; also normalize CRLF -> LF
        let mut combined = format!("{before}{new_block}{after}");
        if let Some(pos) = combined.find(end) {
            let tail = &combined[pos + end.len()..];
            let mut rest = tail.replace("\r\n", "\n");
            while rest.starts_with("\n\n") {
                rest = rest[1..].to_string();
            }
            combined = format!("{}{}", &combined[..pos + end.len()], rest);
        }
        combined
    } else {
        // Append if markers missing
        format!("{original}\n\n## Command Reference (Auto‑Synced Summary)\n\n{new_block}")
    };
    if updated != original {
        fs::write(readme_path, updated).expect("write README");
        eprintln!("README command table updated");
    } else {
        eprintln!("README command table already up-to-date");
    }
}
