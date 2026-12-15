//! Every regex in the vendored definitions must compile with `fancy-regex`.
//!
//! Upstream github-linguist writes its heuristics for Ruby's Oniguruma engine. The library
//! compiles heuristic patterns lazily, only when a file with that extension is actually
//! disambiguated, and silently drops vendor patterns that fail to compile. So without this
//! test an unsupported pattern would only surface at runtime, and only for files of the
//! affected extension — and only in the samples suite if upstream happens to ship a sample
//! for it. This test walks every pattern eagerly so a bad upstream sync fails CI outright.

use linguist::definitions::{HEURISTICS, PATTERNS, VENDOR, named_pattern};

#[test]
fn every_heuristic_pattern_compiles() {
    assert!(!PATTERNS.is_empty());
    let failures: Vec<String> = PATTERNS
        .iter()
        .filter_map(|pattern| {
            linguist::utils::matches_pattern(&[pattern.to_string()], "")
                .err()
                .map(|error| format!("{pattern:?}: {error}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn heuristic_references_resolve() {
    fn check(rule: &linguist::definitions::HeuristicRule) {
        let named = rule
            .named_pattern
            .map(|name| named_pattern(name).expect(name));
        for ids in [rule.pattern, rule.negative_pattern, named]
            .into_iter()
            .flatten()
        {
            assert!(ids.iter().all(|&id| id < PATTERNS.len()));
        }
        for subrule in rule.and.unwrap_or_default() {
            check(subrule);
        }
    }
    for block in HEURISTICS {
        for rule in block.rules {
            check(rule);
        }
    }
}

#[test]
fn every_vendor_pattern_compiles() {
    assert!(
        !VENDOR.is_empty(),
        "no vendor patterns found — check generated tables"
    );

    // `is_vendored` compiles these with a plain `Regex::new` and drops any that fail with
    // only a warning on stderr, so mirror that call exactly and make failure loud.
    let failures: Vec<String> = VENDOR
        .iter()
        .filter_map(|pattern| {
            fancy_regex::Regex::new(pattern)
                .err()
                .map(|e| format!("  pattern: {pattern:?}\n    error: {e}"))
        })
        .collect();

    assert!(
        failures.is_empty(),
        "{} of {} vendor patterns failed to compile with fancy-regex:\n{}",
        failures.len(),
        VENDOR.len(),
        failures.join("\n")
    );
}
