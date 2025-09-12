// coverage_gate binary
// SPDX-License-Identifier: MIT
use anyhow::{Result, bail};
use clap::Parser;
use coverage_gate::{lcov::parse_lcov, policy::{evaluate, Mode, EvaluateOptions}};

#[derive(Parser, Debug)]
struct Args {
    /// Path to lcov.info
    #[arg(long, default_value = "lcov.info")] lcov: String,
    /// Branch / ref name
    #[arg(long)] branch: String,
    /// Comma-separated core modules (paths) override
    #[arg(long)] core: Option<String>,
    /// Comma-separated productive modules override
    #[arg(long)] productive: Option<String>,
    /// Comma-separated new modules (feature mode)
    #[arg(long)] new: Option<String>,
    /// Comma-separated changed modules (feature mode)
    #[arg(long)] changed: Option<String>,
    /// Verbose
    #[arg(short, long)] verbose: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let report = parse_lcov(&args.lcov)?;
    let branch = args.branch;
    let mode = if branch.starts_with("feature/") { Mode::Feature }
        else if branch == "dev" || branch == "develop" { Mode::Dev }
        else if branch.starts_with("release/") || branch.starts_with("release-") { Mode::ReleaseBranch }
        else if branch == "main" { Mode::Main }
        else { Mode::Tag };
    let core: Vec<String> = args.core.unwrap_or_default().split(',').filter(|s|!s.is_empty()).map(|s|s.to_string()).collect();
    let productive: Vec<String> = args.productive.unwrap_or_else(|| core.join(",")).split(',').filter(|s|!s.is_empty()).map(|s|s.to_string()).collect();
    let new_modules: Vec<String> = args.new.unwrap_or_default().split(',').filter(|s|!s.is_empty()).map(|s|s.to_string()).collect();
    let changed_modules: Vec<String> = args.changed.unwrap_or_default().split(',').filter(|s|!s.is_empty()).map(|s|s.to_string()).collect();

    let outcome = evaluate(&report, EvaluateOptions { mode, core_modules: &core.iter().map(|s|s.as_str()).collect::<Vec<_>>(), productive_modules: &productive.iter().map(|s|s.as_str()).collect::<Vec<_>>(), new_modules: &new_modules.iter().map(|s|s.as_str()).collect::<Vec<_>>(), changed_modules: &changed_modules.iter().map(|s|s.as_str()).collect::<Vec<_>>() });
    if args.verbose { println!("Coverage line {:.2}% branch {:.2}%", outcome.line, outcome.branch); for m in &outcome.messages { println!("- {m}"); } }
    if !outcome.passed { bail!("Coverage gate failed: {}", outcome.messages.join("; ")); }
    Ok(())
}
