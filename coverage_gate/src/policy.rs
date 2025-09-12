// Policy evaluation
// SPDX-License-Identifier: MIT
use crate::lcov::{FileCoverage, Report};

#[derive(Debug)]
pub struct Outcome {
    pub passed: bool,
    pub messages: Vec<String>,
    pub line: f64,
    pub branch: f64,
}

pub enum Mode {
    Feature,
    Dev,
    ReleaseBranch,
    Main,
    Tag,
}

pub struct EvaluateOptions<'a> {
    pub mode: Mode,
    pub core_modules: &'a [&'a str],
    pub productive_modules: &'a [&'a str],
    pub new_modules: &'a [&'a str],
    pub changed_modules: &'a [&'a str],
}

fn pct(v: f64) -> String {
    format!("{v:.2}%")
}

pub fn evaluate(report: &Report, opts: EvaluateOptions) -> Outcome {
    let mut messages = Vec::new();
    let total_line = report.total_line_pct();
    let total_branch = report.total_branch_pct();
    let mut passed = true;

    match opts.mode {
        Mode::Feature => {
            // Evaluate new modules
            if !opts.new_modules.is_empty() {
                for m in opts.new_modules {
                    if let Some(fc) = match_file(report, m) {
                        if fc.line_pct() < 60.0 {
                            passed = false;
                            messages
                                .push(format!("New module {m} line {} < 60%", pct(fc.line_pct())));
                        }
                        if fc.branch_pct() < 40.0 {
                            passed = false;
                            messages.push(format!(
                                "New module {m} branch {} < 40%",
                                pct(fc.branch_pct())
                            ));
                        }
                    } else {
                        passed = false;
                        messages.push(format!("New module {m} missing from coverage"));
                    }
                }
            }
            // Evaluate changed modules
            if !opts.changed_modules.is_empty() {
                for m in opts.changed_modules {
                    if let Some(fc) = match_file(report, m) {
                        if fc.line_pct() < 60.0 {
                            passed = false;
                            messages.push(format!(
                                "Changed module {m} line {} < 60%",
                                pct(fc.line_pct())
                            ));
                        }
                        if fc.branch_pct() < 40.0 {
                            passed = false;
                            messages.push(format!(
                                "Changed module {m} branch {} < 40%",
                                pct(fc.branch_pct())
                            ));
                        }
                    } else {
                        messages.push(format!(
                            "Changed module {m} not found in coverage (ignored)"
                        ));
                    }
                }
            }
            messages.push(format!(
                "Feature overall line {} branch {} (informational)",
                pct(total_line),
                pct(total_branch)
            ));
        }
        Mode::Dev => {
            if total_line < 70.0 {
                passed = false;
                messages.push(format!("Line coverage {} < 70%", pct(total_line)));
            }
            if total_branch < 60.0 {
                passed = false;
                messages.push(format!("Branch coverage {} < 60%", pct(total_branch)));
            }
            // core modules coverage presence
            let mut covered_core = 0usize;
            for m in opts.core_modules {
                if let Some(fc) = match_file(report, m) {
                    if fc.line_pct() >= 70.0 {
                        covered_core += 1;
                    }
                }
            }
            if !opts.core_modules.is_empty() {
                let pct_core = covered_core as f64 / opts.core_modules.len() as f64 * 100.0;
                if pct_core < 80.0 {
                    passed = false;
                    messages.push(format!("Core modules >=70% line {:.2}% < 80%", pct_core));
                }
            }
        }
        Mode::ReleaseBranch => {
            if total_line < 85.0 {
                passed = false;
                messages.push(format!("Line coverage {} < 85%", pct(total_line)));
            }
            if total_branch < 70.0 {
                passed = false;
                messages.push(format!("Branch coverage {} < 70%", pct(total_branch)));
            }
            // all productive must appear
            for m in opts.productive_modules {
                if match_file(report, m).is_none() {
                    passed = false;
                    messages.push(format!("Productive module {m} missing from coverage"));
                }
            }
        }
        Mode::Main => {
            if total_line < 90.0 {
                passed = false;
                messages.push(format!("Line coverage {} < 90%", pct(total_line)));
            }
            if total_branch < 80.0 {
                passed = false;
                messages.push(format!("Branch coverage {} < 80%", pct(total_branch)));
            }
            for m in opts.productive_modules {
                if match_file(report, m).is_none() {
                    passed = false;
                    messages.push(format!("Productive module {m} missing from coverage"));
                }
            }
        }
        Mode::Tag => {
            if total_line < 95.0 {
                passed = false;
                messages.push(format!("Line coverage {} < 95%", pct(total_line)));
            }
            if total_branch < 85.0 {
                passed = false;
                messages.push(format!("Branch coverage {} < 85%", pct(total_branch)));
            }
            for m in opts.productive_modules {
                if match_file(report, m).is_none() {
                    passed = false;
                    messages.push(format!("Productive module {m} missing from coverage"));
                }
            }
        }
    }
    Outcome {
        passed,
        messages,
        line: total_line,
        branch: total_branch,
    }
}

fn match_file<'a>(report: &'a Report, module: &str) -> Option<&'a FileCoverage> {
    report.files.iter().find(|f| f.path.ends_with(module))
}
