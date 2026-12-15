//! Static language metadata and heuristic rules generated from the upstream definitions.
//! `LANGUAGES` is sorted by name. Rule pattern IDs index `PATTERNS`.

/// The category assigned to a language by GitHub Linguist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageType {
    Data,
    Programming,
    Markup,
    Prose,
}

/// Metadata shared by all detections of the same language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    pub name: &'static str,
    pub language_type: LanguageType,
    pub ace_mode: &'static str,
    pub tm_scope: &'static str,
    pub language_id: i64,
    pub extensions: Option<&'static [&'static str]>,
    pub filenames: Option<&'static [&'static str]>,
    pub aliases: Option<&'static [&'static str]>,
    pub interpreters: Option<&'static [&'static str]>,
    pub color: Option<&'static str>,
    pub codemirror_mode: Option<&'static str>,
    pub codemirror_mime_type: Option<&'static str>,
    pub group: Option<&'static str>,
    pub fs_name: Option<&'static str>,
    pub wrap: Option<bool>,
}

/// Ordered rules for an ambiguous extension.
#[derive(Debug)]
pub struct Disambiguation {
    pub extensions: &'static [&'static str],
    pub rules: &'static [HeuristicRule],
}

/// Pattern and negative pattern entries are indices into [`PATTERNS`].
#[derive(Debug)]
pub struct HeuristicRule {
    pub language: Option<&'static [&'static str]>,
    pub pattern: Option<&'static [usize]>,
    pub negative_pattern: Option<&'static [usize]>,
    pub named_pattern: Option<&'static str>,
    pub and: Option<&'static [HeuristicRule]>,
}

pub use crate::tables::{DOCUMENTATION, HEURISTICS, LANGUAGES, PATTERNS, VENDOR};

/// Looks up a canonical, case-sensitive language name.
pub fn language(name: &str) -> Option<&'static Language> {
    LANGUAGES
        .binary_search_by_key(&name, |row| row.name)
        .ok()
        .map(|id| &LANGUAGES[id])
}

/// Look up the pattern IDs referenced by a named heuristic.
pub fn named_pattern(name: &str) -> Option<&'static [usize]> {
    crate::tables::NAMED.get(name)
}
