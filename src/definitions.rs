//! The vendored linguist definitions.
//!
//! `build.rs` compiles `definitions/*.yml` into static tables (`LANGUAGE_DATA`, the lookup
//! indexes, the heuristic rules and the vendor patterns), so detection reads them directly:
//! nothing is parsed at runtime, and a language's [`Language`] value is only built when a
//! detection returns it. The public maps below are built from the same tables on first use,
//! for callers that want the definitions themselves.

use linguist_types::{
    Disambiguation, HeuristicRule, Heuristics, Language, LanguageType, Languages, VendorPatterns,
};
use std::sync::{LazyLock, OnceLock};

/// Every language in languages.yml, keyed by name.
pub static LANGUAGES: LazyLock<Languages> = LazyLock::new(|| {
    LANGUAGE_DATA
        .iter()
        .map(|data| (data.name.to_string(), data.to_language()))
        .collect()
});

/// The disambiguation rules and named patterns in heuristics.yml.
pub static HEURISTICS: LazyLock<Heuristics> = LazyLock::new(|| Heuristics {
    disambiguations: DISAMBIGUATIONS
        .iter()
        .map(|disambiguation| Disambiguation {
            extensions: strings(disambiguation.extensions),
            rules: disambiguation.rules.iter().map(RuleData::to_rule).collect(),
        })
        .collect(),
    named_patterns: NAMED_PATTERNS
        .iter()
        .map(|(name, patterns)| (name.to_string(), pattern_strings(patterns)))
        .collect(),
});

/// The path patterns in vendor.yml.
pub static VENDOR: LazyLock<VendorPatterns> =
    LazyLock::new(|| VENDOR_DATA.iter().map(|v| v.pattern.to_string()).collect());

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| s.to_string()).collect()
}

fn pattern_strings(indices: &[u16]) -> Vec<String> {
    indices
        .iter()
        .map(|&i| HEURISTIC_PATTERNS[usize::from(i)].to_string())
        .collect()
}

/// One language from languages.yml, as static data (see [`Language`] for the fields).
pub(crate) struct LanguageData {
    pub(crate) name: &'static str,
    pub(crate) language_type: LanguageType,
    pub(crate) ace_mode: &'static str,
    pub(crate) tm_scope: &'static str,
    pub(crate) language_id: i64,
    pub(crate) extensions: Option<&'static [&'static str]>,
    pub(crate) filenames: Option<&'static [&'static str]>,
    pub(crate) aliases: Option<&'static [&'static str]>,
    pub(crate) interpreters: Option<&'static [&'static str]>,
    pub(crate) color: Option<&'static str>,
    pub(crate) codemirror_mode: Option<&'static str>,
    pub(crate) codemirror_mime_type: Option<&'static str>,
    pub(crate) group: Option<&'static str>,
    pub(crate) fs_name: Option<&'static str>,
    pub(crate) wrap: Option<bool>,
}

impl LanguageData {
    fn to_language(&self) -> Language {
        let list = |values: Option<&[&str]>| values.map(strings);
        let text = |value: Option<&str>| value.map(str::to_string);
        Language {
            language_type: self.language_type.clone(),
            ace_mode: self.ace_mode.to_string(),
            tm_scope: self.tm_scope.to_string(),
            language_id: self.language_id,
            extensions: list(self.extensions),
            filenames: list(self.filenames),
            aliases: list(self.aliases),
            interpreters: list(self.interpreters),
            color: text(self.color),
            codemirror_mode: text(self.codemirror_mode),
            codemirror_mime_type: text(self.codemirror_mime_type),
            group: text(self.group),
            fs_name: text(self.fs_name),
            wrap: self.wrap,
        }
    }
}

/// [`Language`] values for `LANGUAGE_DATA`, each built the first time a detection returns it.
static LANGUAGE_DEFINITIONS: [OnceLock<Language>; LANGUAGE_COUNT] =
    [const { OnceLock::new() }; LANGUAGE_COUNT];

/// The language at `index` in `LANGUAGE_DATA`: its name and its full definition.
pub(crate) fn language(index: u16) -> (&'static str, &'static Language) {
    let index = usize::from(index);
    let data = &LANGUAGE_DATA[index];
    let definition = LANGUAGE_DEFINITIONS[index].get_or_init(|| data.to_language());
    (data.name, definition)
}

/// The position of a language in `LANGUAGE_DATA`, by exact name.
pub(crate) fn language_index(name: &str) -> Option<u16> {
    LANGUAGE_DATA
        .binary_search_by(|data| data.name.cmp(name))
        .ok()
        .map(|i| u16::try_from(i).expect("language index fits in u16"))
}

/// A heuristics.yml rule. Patterns are indices into `HEURISTIC_PATTERNS`.
pub(crate) struct RuleData {
    pub(crate) language: Option<&'static [&'static str]>,
    pub(crate) pattern: Option<&'static [u16]>,
    pub(crate) negative_pattern: Option<&'static [u16]>,
    pub(crate) named_pattern: Option<&'static str>,
    pub(crate) and: Option<&'static [RuleData]>,
}

impl RuleData {
    fn to_rule(&self) -> HeuristicRule {
        HeuristicRule {
            language: self.language.map(strings),
            pattern: self.pattern.map(pattern_strings),
            negative_pattern: self.negative_pattern.map(pattern_strings),
            named_pattern: self.named_pattern.map(str::to_string),
            and: self
                .and
                .map(|rules| rules.iter().map(RuleData::to_rule).collect()),
        }
    }
}

/// A heuristics.yml disambiguation block.
pub(crate) struct DisambiguationData {
    pub(crate) extensions: &'static [&'static str],
    pub(crate) rules: &'static [RuleData],
}

/// A vendor.yml pattern, with literals at least one of which every matching path contains
/// (`None` if no such set was found), so most paths can skip the pattern without compiling it.
pub(crate) struct VendorData {
    pub(crate) pattern: &'static str,
    pub(crate) literals: Option<&'static [&'static str]>,
}

include!(concat!(env!("OUT_DIR"), "/definitions.rs"));
