// coverage_gate binary
// SPDX-License-Identifier: MIT
use anyhow::{bail, Result};
use clap::Parser;
use coverage_gate::{
    lcov::parse_lcov,
    policy::{evaluate, EvaluateOptions, Mode},
};
use std::process::Command;

#[derive(Parser, Debug)]
struct Args {
    /// Path to lcov.info
    #[arg(long, default_value = "lcov.info")]
    lcov: String,
    /// Branch / ref name
    #[arg(long)]
    branch: String,
    /// Comma-separated core modules (paths) override
    #[arg(long)]
    core: Option<String>,
    /// Comma-separated productive modules override
    #[arg(long)]
    productive: Option<String>,
    /// Comma-separated new modules (feature mode)
    #[arg(long)]
    new: Option<String>,
    /// Comma-separated changed modules (feature mode)
    #[arg(long)]
    changed: Option<String>,
    /// Base ref for diff (feature mode)
    #[arg(long, default_value = "origin/main")]
    base: String,
    /// Verbose
    #[arg(short, long)]
    verbose: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let report = parse_lcov(&args.lcov)?;
    let branch = args.branch.clone();
    let mode = if branch.starts_with("feature/") {
        Mode::Feature
    } else if branch == "dev" || branch == "develop" {
        Mode::Dev
    } else if branch.starts_with("release/") || branch.starts_with("release-") {
        Mode::ReleaseBranch
    } else if branch == "main" {
        Mode::Main
    } else {
        Mode::Tag
    };
    let core: Vec<String> = args
        .core
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    let productive: Vec<String> = if let Some(p) = args.productive {
        p.split(',')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect()
    } else {
        core.clone()
    };

    let mut new_modules: Vec<String> = args
        .new
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    let mut changed_modules: Vec<String> = args
        .changed
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();

    if matches!(mode, Mode::Feature) && new_modules.is_empty() && changed_modules.is_empty() {
        // Discover via git diff
        let diff = Command::new("git")
            .args(["diff", "--name-status", &args.base, "--", "src"])
            .output();
        if let Ok(out) = diff {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                for line in txt.lines() {
                    let mut parts = line.split_whitespace();
                    if let (Some(kind), Some(path)) = (parts.next(), parts.next()) {
                        if path.ends_with(".rs") {
                            if kind == "A" {
                                new_modules.push(trim_src(path));
                            } else if kind == "M" || kind == "R" || kind == "C" {
                                changed_modules.push(trim_src(path));
                            }
                        }
                    }
                }
            }
        }
    }

    let outcome = evaluate(
        &report,
        EvaluateOptions {
            mode,
            core_modules: &core.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            productive_modules: &productive.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            new_modules: &new_modules.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            changed_modules: &changed_modules
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>(),
        },
    );
    if args.verbose {
        println!(
            "Coverage line {:.2}% branch {:.2}%",
            outcome.line, outcome.branch
        );
        for m in &outcome.messages {
            println!("- {m}");
        }
    }
    if !outcome.passed {
        bail!("Coverage gate failed: {}", outcome.messages.join("; "));
    }
    Ok(())
}

fn trim_src(p: &str) -> String {
    p.trim_start_matches("src/").to_string()
}
