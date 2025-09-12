// Minimal LCOV parser
// SPDX-License-Identifier: MIT
use anyhow::{anyhow, Result};
use std::{fs, path::Path};

#[derive(Debug, Clone, Default)]
pub struct FileCoverage {
    pub path: String,
    pub lines_found: u64,
    pub lines_hit: u64,
    pub branches_found: u64,
    pub branches_hit: u64,
}

impl FileCoverage {
    pub fn line_pct(&self) -> f64 {
        if self.lines_found == 0 {
            100.0
        } else {
            (self.lines_hit as f64 / self.lines_found as f64) * 100.0
        }
    }
    pub fn branch_pct(&self) -> f64 {
        if self.branches_found == 0 {
            100.0
        } else {
            (self.branches_hit as f64 / self.branches_found as f64) * 100.0
        }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub files: Vec<FileCoverage>,
}

impl Report {
    pub fn total_line_pct(&self) -> f64 {
        let mut found = 0u64;
        let mut hit = 0u64;
        for f in &self.files {
            found += f.lines_found;
            hit += f.lines_hit;
        }
        if found == 0 {
            100.0
        } else {
            (hit as f64 / found as f64) * 100.0
        }
    }
    pub fn total_branch_pct(&self) -> f64 {
        let mut found = 0u64;
        let mut hit = 0u64;
        for f in &self.files {
            found += f.branches_found;
            hit += f.branches_hit;
        }
        if found == 0 {
            100.0
        } else {
            (hit as f64 / found as f64) * 100.0
        }
    }
    pub fn by_file(&self, path: &str) -> Option<&FileCoverage> {
        self.files.iter().find(|f| f.path == path)
    }
}

pub fn parse_lcov<P: AsRef<Path>>(p: P) -> Result<Report> {
    let txt = fs::read_to_string(p)?;
    let mut report = Report::default();
    let mut cur: Option<FileCoverage> = None;
    for line in txt.lines() {
        if line.starts_with("SF:") {
            if let Some(fc) = cur.take() {
                report.files.push(fc);
            }
            cur = Some(FileCoverage {
                path: line[3..].to_string(),
                ..Default::default()
            });
        } else if line.starts_with("DA:") {
            if let Some(fc) = cur.as_mut() {
                fc.lines_found += 1;
                let parts: Vec<_> = line[3..].split(',').collect();
                if parts.len() == 2 {
                    if parts[1] != "0" {
                        fc.lines_hit += 1;
                    }
                }
            }
        } else if line.starts_with("BRDA:") {
            if let Some(fc) = cur.as_mut() {
                fc.branches_found += 1;
                if !line.ends_with(",-") {
                    let parts: Vec<_> = line[5..].split(',').collect();
                    if parts.len() == 4 {
                        if parts[3] != "0" {
                            fc.branches_hit += 1;
                        }
                    }
                }
            }
        } else if line == "end_of_record" {
            if let Some(fc) = cur.take() {
                report.files.push(fc);
            }
        }
    }
    if let Some(fc) = cur.take() {
        report.files.push(fc);
    }
    if report.files.is_empty() {
        return Err(anyhow!("No file coverage records parsed"));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn parse_single_file_counts_lines_and_branches() {
        let mut tmp = NamedTempFile::new().unwrap();
        writeln!(
            tmp,
            "SF:/src/example.rs\nDA:1,1\nDA:2,0\nBRDA:1,0,0,1\nBRDA:1,0,1,0\nend_of_record\n"
        )
        .unwrap();
        let report = parse_lcov(tmp.path()).unwrap();
        assert_eq!(report.files.len(), 1);
        let f = &report.files[0];
        assert_eq!(f.lines_found, 2);
        assert_eq!(f.lines_hit, 1);
        assert_eq!(f.branches_found, 2);
        assert_eq!(f.branches_hit, 1);
        assert!((f.line_pct() - 50.0).abs() < 0.001);
        assert!((f.branch_pct() - 50.0).abs() < 0.001);
    }

    #[test]
    fn parse_requires_at_least_one_record() {
        let mut tmp = NamedTempFile::new().unwrap();
        writeln!(tmp, "DA:1,1\n").unwrap();
        let err = parse_lcov(tmp.path()).unwrap_err();
        assert!(err.to_string().contains("No file coverage"));
    }
}
