//! Compiles the vendored definitions into Rust source, so the library reads static tables at
//! runtime instead of parsing data on first use (see `src/definitions.rs`).

use linguist_types::{
    HeuristicRule, Heuristics, Language, LanguageType, Languages, VendorPatterns,
};
use regex_syntax::hir::literal::{ExtractKind, Extractor};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt::Write as _;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

fn read_yaml<T: serde::de::DeserializeOwned>(path: &str) -> T {
    println!("cargo:rerun-if-changed={path}");
    let file = File::open(path).unwrap_or_else(|e| panic!("Failed to open {path}: {e}"));
    serde_yaml_ng::from_reader(BufReader::new(file))
        .unwrap_or_else(|e| panic!("Failed to parse {path}: {e}"))
}

/// A Rust literal for a `&'static str` (`Debug` escapes exactly as Rust source needs).
fn lit(s: &str) -> String {
    format!("{s:?}")
}

fn opt_str(value: &Option<String>) -> String {
    match value {
        Some(s) => format!("Some({})", lit(s)),
        None => "None".to_string(),
    }
}

fn str_array<S: AsRef<str>>(values: &[S]) -> String {
    let items: Vec<String> = values.iter().map(|s| lit(s.as_ref())).collect();
    format!("[{}]", items.join(", "))
}

fn opt_str_slice(values: &Option<Vec<String>>) -> String {
    match values {
        Some(values) => format!("Some(&{})", str_array(values)),
        None => "None".to_string(),
    }
}

fn u16_slice(values: impl IntoIterator<Item = usize>) -> String {
    let items: Vec<String> = values
        .into_iter()
        .map(|i| u16::try_from(i).expect("index fits in u16").to_string())
        .collect();
    format!("&[{}]", items.join(", "))
}

fn language_data(name: &str, language: &Language) -> String {
    let language_type = match language.language_type {
        LanguageType::Data => "Data",
        LanguageType::Programming => "Programming",
        LanguageType::Markup => "Markup",
        LanguageType::Prose => "Prose",
    };
    format!(
        "LanguageData {{ name: {}, language_type: LanguageType::{language_type}, ace_mode: {}, \
         tm_scope: {}, language_id: {}, extensions: {}, filenames: {}, aliases: {}, \
         interpreters: {}, color: {}, codemirror_mode: {}, codemirror_mime_type: {}, group: {}, \
         fs_name: {}, wrap: {:?} }}",
        lit(name),
        lit(&language.ace_mode),
        lit(&language.tm_scope),
        language.language_id,
        opt_str_slice(&language.extensions),
        opt_str_slice(&language.filenames),
        opt_str_slice(&language.aliases),
        opt_str_slice(&language.interpreters),
        opt_str(&language.color),
        opt_str(&language.codemirror_mode),
        opt_str(&language.codemirror_mime_type),
        opt_str(&language.group),
        opt_str(&language.fs_name),
        language.wrap,
    )
}

/// Writes `static NAME: [(&str, &[u16]); N]`, sorted by key for binary search.
fn write_index(out: &mut String, name: &str, index: &BTreeMap<String, BTreeSet<usize>>) {
    writeln!(
        out,
        "pub(crate) static {name}: [(&str, &[u16]); {}] = [",
        index.len()
    )
    .unwrap();
    for (key, values) in index {
        writeln!(
            out,
            "    ({}, {}),",
            lit(key),
            u16_slice(values.iter().copied())
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
}

/// Interned heuristic patterns: every distinct pattern gets an index into
/// `HEURISTIC_PATTERNS`, so each is compiled at most once at runtime.
struct Patterns(BTreeMap<String, usize>);

impl Patterns {
    fn indices(&self, patterns: &Option<Vec<String>>) -> String {
        match patterns {
            Some(patterns) => format!(
                "Some({})",
                u16_slice(patterns.iter().map(|p| self.0[p.as_str()]))
            ),
            None => "None".to_string(),
        }
    }
}

fn collect_patterns(rule: &HeuristicRule, out: &mut BTreeSet<String>) {
    for patterns in [&rule.pattern, &rule.negative_pattern]
        .into_iter()
        .flatten()
    {
        out.extend(patterns.iter().cloned());
    }
    for sub_rule in rule.and.iter().flatten() {
        collect_patterns(sub_rule, out);
    }
}

fn rule_data(rule: &HeuristicRule, patterns: &Patterns) -> String {
    let and = match &rule.and {
        Some(rules) => {
            let rules: Vec<String> = rules.iter().map(|r| rule_data(r, patterns)).collect();
            format!("Some(&[{}])", rules.join(", "))
        }
        None => "None".to_string(),
    };
    format!(
        "RuleData {{ language: {}, pattern: {}, negative_pattern: {}, named_pattern: {}, and: {and} }}",
        opt_str_slice(&rule.language),
        patterns.indices(&rule.pattern),
        patterns.indices(&rule.negative_pattern),
        opt_str(&rule.named_pattern),
    )
}

/// Literals of which every match of `pattern` contains at least one: the pattern's prefix or
/// suffix literals, whichever set has the longer shortest member. `None` when there is no such
/// finite set (or the pattern isn't a plain regex), in which case the pattern is always run.
fn required_literals(pattern: &str) -> Option<Vec<String>> {
    let hir = regex_syntax::Parser::new().parse(pattern).ok()?;
    let shortest = |set: &[String]| set.iter().map(String::len).min().unwrap_or(0);
    let mut best: Option<Vec<String>> = None;
    for kind in [ExtractKind::Prefix, ExtractKind::Suffix] {
        let mut extractor = Extractor::new();
        extractor.kind(kind);
        let seq = extractor.extract(&hir);
        let Some(literals) = seq.literals() else {
            continue;
        };
        if literals.is_empty() || literals.iter().any(|l| l.as_bytes().is_empty()) {
            continue;
        }
        let Ok(literals) = literals
            .iter()
            .map(|l| String::from_utf8(l.as_bytes().to_vec()))
            .collect::<Result<Vec<String>, _>>()
        else {
            continue;
        };
        if best
            .as_deref()
            .is_none_or(|current| shortest(current) < shortest(&literals))
        {
            best = Some(literals);
        }
    }
    best
}

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let languages: Languages = read_yaml("definitions/languages.yml");
    let heuristics: Heuristics = read_yaml("definitions/heuristics.yml");
    let vendor: VendorPatterns = read_yaml("definitions/vendor.yml");

    let mut out = String::from("// Generated by build.rs from definitions/*.yml. Do not edit.\n\n");

    // Languages, sorted by name. Every index below is a position in this table, so index
    // entries in ascending order are sorted by language name.
    let languages: BTreeMap<&String, &Language> = languages.iter().collect();
    writeln!(
        out,
        "pub(crate) const LANGUAGE_COUNT: usize = {};",
        languages.len()
    )
    .unwrap();
    writeln!(
        out,
        "pub(crate) static LANGUAGE_DATA: [LanguageData; LANGUAGE_COUNT] = ["
    )
    .unwrap();
    for (name, language) in &languages {
        writeln!(out, "    {},", language_data(name, language)).unwrap();
    }
    writeln!(out, "];").unwrap();

    let mut by_extension: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut by_filename: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut by_interpreter: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut by_alias: BTreeMap<String, usize> = BTreeMap::new();
    for (index, (name, language)) in languages.iter().enumerate() {
        for extension in language.extensions.iter().flatten() {
            by_extension
                .entry(extension.to_lowercase())
                .or_default()
                .insert(index);
        }
        for filename in language.filenames.iter().flatten() {
            by_filename
                .entry(filename.clone())
                .or_default()
                .insert(index);
        }
        for interpreter in language.interpreters.iter().flatten() {
            by_interpreter
                .entry(interpreter.clone())
                .or_default()
                .insert(index);
        }
        // Upstream's `find_by_alias`: the default alias (the name lowercased, whitespace
        // replaced by `-`) plus every listed alias, lowercased
        let default_alias = name.to_lowercase().replace(char::is_whitespace, "-");
        by_alias.insert(default_alias, index);
        for alias in language.aliases.iter().flatten() {
            by_alias.insert(alias.to_lowercase(), index);
        }
    }
    write_index(&mut out, "LANGUAGES_BY_EXTENSION", &by_extension);
    write_index(&mut out, "LANGUAGES_BY_FILENAME", &by_filename);
    write_index(&mut out, "LANGUAGES_BY_INTERPRETER", &by_interpreter);
    writeln!(
        out,
        "pub(crate) static LANGUAGES_BY_ALIAS: [(&str, u16); {}] = [",
        by_alias.len()
    )
    .unwrap();
    for (alias, index) in &by_alias {
        writeln!(out, "    ({}, {index}),", lit(alias)).unwrap();
    }
    writeln!(out, "];").unwrap();

    // Heuristics
    let mut all_patterns = BTreeSet::new();
    for named in heuristics.named_patterns.values() {
        all_patterns.extend(named.iter().cloned());
    }
    for disambiguation in &heuristics.disambiguations {
        for rule in &disambiguation.rules {
            collect_patterns(rule, &mut all_patterns);
        }
    }
    let all_patterns: Vec<String> = all_patterns.into_iter().collect();
    let patterns = Patterns(
        all_patterns
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), i))
            .collect(),
    );
    writeln!(
        out,
        "pub(crate) const HEURISTIC_PATTERN_COUNT: usize = {};",
        all_patterns.len()
    )
    .unwrap();
    writeln!(
        out,
        "pub(crate) static HEURISTIC_PATTERNS: [&str; HEURISTIC_PATTERN_COUNT] = {};",
        str_array(&all_patterns)
    )
    .unwrap();

    let named: BTreeMap<&String, &Vec<String>> = heuristics.named_patterns.iter().collect();
    writeln!(
        out,
        "pub(crate) static NAMED_PATTERNS: [(&str, &[u16]); {}] = [",
        named.len()
    )
    .unwrap();
    for (name, list) in &named {
        writeln!(
            out,
            "    ({}, {}),",
            lit(name),
            u16_slice(list.iter().map(|p| patterns.0[p.as_str()]))
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();

    writeln!(
        out,
        "pub(crate) static DISAMBIGUATIONS: [DisambiguationData; {}] = [",
        heuristics.disambiguations.len()
    )
    .unwrap();
    let mut disambiguations_by_extension: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for (index, disambiguation) in heuristics.disambiguations.iter().enumerate() {
        for extension in &disambiguation.extensions {
            disambiguations_by_extension
                .entry(extension.to_lowercase())
                .or_default()
                .insert(index);
        }
        let rules: Vec<String> = disambiguation
            .rules
            .iter()
            .map(|rule| rule_data(rule, &patterns))
            .collect();
        writeln!(
            out,
            "    DisambiguationData {{ extensions: &{}, rules: &[{}] }},",
            str_array(&disambiguation.extensions),
            rules.join(", ")
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    write_index(
        &mut out,
        "DISAMBIGUATIONS_BY_EXTENSION",
        &disambiguations_by_extension,
    );

    // Vendor patterns, each with the literals that let most paths skip it uncompiled
    writeln!(
        out,
        "pub(crate) const VENDOR_COUNT: usize = {};",
        vendor.len()
    )
    .unwrap();
    writeln!(
        out,
        "pub(crate) static VENDOR_DATA: [VendorData; VENDOR_COUNT] = ["
    )
    .unwrap();
    for pattern in &vendor {
        let literals = match required_literals(pattern) {
            Some(literals) => format!("Some(&{})", str_array(&literals)),
            None => "None".to_string(),
        };
        writeln!(
            out,
            "    VendorData {{ pattern: {}, literals: {literals} }},",
            lit(pattern)
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();

    std::fs::write(out_dir.join("definitions.rs"), out).expect("Failed to write definitions.rs");
}
