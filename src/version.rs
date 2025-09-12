//! Runtime version composition utilities.
// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

use once_cell::sync::Lazy;

/// Extract runtime version information using GitHub Actions env vars (if present).
///
/// Resolution priority (first match wins):
/// 1. Tag build: `GITHUB_REF_TYPE=tag` → use `GITHUB_REF_NAME` verbatim.
/// 2. Branch build: `GITHUB_REF_TYPE=branch` → `<CARGO_PKG_VERSION>-<sanitized-branch>.<shortsha>`.
/// 3. Fallback chain: `VERGEN_GIT_DESCRIBE` → `CARGO_PKG_VERSION` → `0.0.0`.
///
/// Local (non‑CI) builds normally hit the fallback chain. Branch names are sanitized to
/// semver‑compatible pre‑release fragments (only `[0-9A-Za-z-]`).
/// Sanitize a branch / ref fragment so it can appear in a semver pre‑release component.
fn sanitize_fragment(s: &str) -> String {
    // Allowed in semver pre-release: ASCII alphanumerics and hyphen.
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' {
            out.push(ch);
        } else {
            out.push('-');
        }
    }
    // Collapse consecutive hyphens (cosmetic) and trim.
    let collapsed = out
        .split('-')
        .filter(|seg| !seg.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if collapsed.is_empty() {
        "dev".to_string()
    } else {
        collapsed
    }
}

/// Take the leading 8 characters of a commit SHA (or the entire string if shorter).
fn short_sha(full: &str) -> &str {
    full.get(0..8).unwrap_or(full)
}

static RUNTIME_VERSION: Lazy<String> = Lazy::new(|| {
    let ref_type = std::env::var("GITHUB_REF_TYPE").ok(); // "branch" | "tag" | (maybe empty)
    let ref_name = std::env::var("GITHUB_REF_NAME").ok();
    let full_sha = std::env::var("GITHUB_SHA").ok();

    match (ref_type.as_deref(), ref_name.as_deref()) {
        (Some("tag"), Some(tag)) => tag.to_string(),
        (Some("branch"), Some(branch)) => {
            let base = option_env!("CARGO_PKG_VERSION").unwrap_or("0.0.0");
            let branch_clean = sanitize_fragment(branch);
            if let Some(sha) = full_sha.as_deref() {
                format!("{base}-{branch_clean}.{}", short_sha(sha))
            } else {
                format!("{base}-{branch_clean}")
            }
        }
        _ => option_env!("VERGEN_GIT_DESCRIBE")
            .map(|s| s.to_string())
            .or_else(|| option_env!("CARGO_PKG_VERSION").map(|s| s.to_string()))
            .unwrap_or_else(|| "0.0.0".to_string()),
    }
});

/// Get the resolved runtime version string (cached on first access).
pub fn version_string() -> &'static str {
    &RUNTIME_VERSION
}

#[cfg(test)]
mod tests {
    use super::{sanitize_fragment, short_sha, version_string};

    #[test]
    fn version_non_empty() {
        assert!(!version_string().is_empty());
    }

    #[test]
    fn sanitize_allows_alnum_and_hyphen() {
        assert_eq!(sanitize_fragment("abc-123Z"), "abc-123Z");
    }

    #[test]
    fn sanitize_replaces_disallowed_and_collapses() {
        // spaces, slash, underscore become hyphens then collapse
        assert_eq!(
            sanitize_fragment("feat/new  branch__x"),
            "feat-new-branch-x"
        );
    }

    #[test]
    fn sanitize_empty_becomes_dev() {
        assert_eq!(sanitize_fragment(""), "dev");
        assert_eq!(sanitize_fragment("///"), "dev");
    }

    #[test]
    fn short_sha_truncates_to_8() {
        assert_eq!(short_sha("1234567890abcdef"), "12345678");
        assert_eq!(short_sha("12345"), "12345");
    }
}
