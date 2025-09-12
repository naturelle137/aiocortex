// Policy evaluation
// SPDX-License-Identifier: MIT
use crate::lcov::Report;

#[derive(Debug)]
pub struct Outcome { pub passed: bool, pub messages: Vec<String>, pub line: f64, pub branch: f64 }

pub enum Mode { Feature, Dev, ReleaseBranch, Main, Tag }

pub struct EvaluateOptions<'a> {
    pub mode: Mode,
    pub core_modules: &'a [&'a str],
    pub productive_modules: &'a [&'a str],
    pub new_modules: &'a [&'a str],
    pub changed_modules: &'a [&'a str],
}

pub fn evaluate(report:&Report, opts:EvaluateOptions) -> Outcome {
    let mut messages=Vec::new();
    let total_line = report.total_line_pct();
    let total_branch = report.total_branch_pct();
    let mut passed=true;
    match opts.mode {
        Mode::Feature => {
            // thresholds applied per new/changed groups will be done externally later
            messages.push(format!("Feature branch overall line {:.2} branch {:.2}", total_line, total_branch));
        }
        Mode::Dev => {
            if total_line < 70.0 { passed=false; messages.push(format!("Line coverage {:.2}% < 70%", total_line)); }
            if total_branch < 60.0 { passed=false; messages.push(format!("Branch coverage {:.2}% < 60%", total_branch)); }
        }
        Mode::ReleaseBranch => {
            if total_line < 85.0 { passed=false; messages.push(format!("Line coverage {:.2}% < 85%", total_line)); }
            if total_branch < 70.0 { passed=false; messages.push(format!("Branch coverage {:.2}% < 70%", total_branch)); }
        }
        Mode::Main => {
            if total_line < 90.0 { passed=false; messages.push(format!("Line coverage {:.2}% < 90%", total_line)); }
            if total_branch < 80.0 { passed=false; messages.push(format!("Branch coverage {:.2}% < 80%", total_branch)); }
        }
        Mode::Tag => {
            if total_line < 95.0 { passed=false; messages.push(format!("Line coverage {:.2}% < 95%", total_line)); }
            if total_branch < 85.0 { passed=false; messages.push(format!("Branch coverage {:.2}% < 85%", total_branch)); }
        }
    }
    Outcome { passed, messages, line: total_line, branch: total_branch }
}
