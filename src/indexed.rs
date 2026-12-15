use crate::error::{LinguistError, Result};
use crate::tables;
use fancy_regex::Regex;
use std::sync::{LazyLock, OnceLock};

/// Emacs and Vim modeline patterns, in the order they are tried. Each captures the mode or
/// filetype name in group 1. These are collapsed forms of `EMACS_MODELINE` and
/// `VIM_MODELINE` in upstream's `lib/linguist/strategy/modeline.rb` (which documents them
/// piece by piece). Ruby's `^`/`$` always anchor to lines, hence `(?m)`; Ruby's `(?-m)` is
/// the default `.` behaviour here.
pub static MODELINE_REGEXES: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    const EMACS: &str = r"(?i)-\*-(?:[ \t]*(?=[^:;\s]+[ \t]*-\*-)|(?:.*?[ \t;]|(?<=-\*-))[ \t]*mode[ \t]*:[ \t]*)([^:;\s]+)(?=[ \t;]|(?<![-*])-\*-).*?-\*-";
    const VIM: &str = r"(?m)(?:(?:^|[ \t])(?:vi|Vi(?=m))(?:m[<=>]?[0-9]+|m)?|[ \t]ex)(?=:(?=[ \t]*set?[ \t][^\r\n:]+:)|:(?![ \t]*set?[ \t]))(?:(?:[ \t]*:[ \t]*|[ \t])\w*(?:[ \t]*=(?:[^\\\s]|\\.)*)?)*[ \t:](?:filetype|ft|syntax)[ \t]*=(\w+)(?=$|\s|:)";
    [EMACS, VIM].map(|pattern| Regex::new(pattern).expect("built-in modeline regex compiles"))
});

pub static VENDOR_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    // Precompile all vendor regex patterns
    //
    tables::VENDOR
        .iter()
        .filter_map(|pattern| match Regex::new(pattern) {
            Ok(regex) => Some(regex),
            Err(e) => {
                // Should we rather abort? I dunno...
                // For now we will report to stderr and ignore the pattern
                //
                eprintln!("Warning: Failed to compile vendor pattern '{pattern}': {e}");
                None
            }
        })
        .collect()
});

/// Compile a heuristic pattern. Heuristic patterns are applied in multi-line mode so that
/// `^`/`$` anchor to line boundaries, matching upstream linguist's behaviour.
pub fn compile_heuristic_pattern(pattern: &str) -> Result<Regex> {
    Regex::new(&format!("(?m){pattern}")).map_err(|e| LinguistError::InvalidRegex {
        pattern: pattern.to_string(),
        error: e.to_string(),
    })
}

/// Keep compilation lazy and share one cache entry per distinct bundled pattern.
pub fn heuristic_regex(id: usize) -> Result<&'static Regex> {
    static CACHE: [OnceLock<Result<Box<Regex>>>; tables::PATTERNS.len()] =
        [const { OnceLock::new() }; tables::PATTERNS.len()];
    CACHE[id]
        .get_or_init(|| compile_heuristic_pattern(tables::PATTERNS[id]).map(Box::new))
        .as_deref()
        .map_err(Clone::clone)
}
