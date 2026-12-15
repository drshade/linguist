//! Generate the committed lookup tables from the pinned upstream YAML.
mod schema;
use schema::{HeuristicRule, Heuristics, Language, Languages, VendorPatterns};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::Path;

type Index = BTreeMap<String, BTreeSet<usize>>;

fn write_index(out: &mut String, name: &str, index: Index) {
    writeln!(out, "pub(crate) static {name}: Index<&[usize]> = Index(&[").unwrap();
    for (key, values) in index {
        let ids: Vec<_> = values.into_iter().collect();
        writeln!(out, "    ({key:?}, &{ids:?}),").unwrap();
    }
    writeln!(out, "]);").unwrap();
}

// Keep None distinct from an explicitly empty list in the public definitions.
fn slice(values: &Option<Vec<String>>) -> String {
    match values {
        Some(values) => format!("Some(&{values:?})"),
        None => "None".into(),
    }
}

fn write_languages(out: &mut String, languages: Languages) {
    let mut extensions = Index::new();
    let mut filenames = Index::new();
    let mut interpreters = Index::new();
    let mut aliases = BTreeMap::new();

    // IDs follow name order, so each sorted set also gives alphabetical results.
    let sorted: BTreeMap<_, _> = languages.into_iter().collect();
    writeln!(out, "pub static LANGUAGES: &[Language] = &[").unwrap();
    for (id, (name, language)) in sorted.into_iter().enumerate() {
        for ext in language.extensions.iter().flatten() {
            extensions.entry(ext.to_lowercase()).or_default().insert(id);
        }
        for file in language.filenames.iter().flatten() {
            filenames.entry(file.clone()).or_default().insert(id);
        }
        for interpreter in language.interpreters.iter().flatten() {
            interpreters
                .entry(interpreter.clone())
                .or_default()
                .insert(id);
        }
        aliases.insert(name.to_lowercase().replace(char::is_whitespace, "-"), id);
        for alias in language.aliases.iter().flatten() {
            aliases.insert(alias.to_lowercase(), id);
        }
        write_language(out, &name, &language);
    }
    writeln!(out, "];").unwrap();
    write_index(out, "EXTENSIONS", extensions);
    write_index(out, "FILENAMES", filenames);
    write_index(out, "INTERPRETERS", interpreters);
    writeln!(out, "pub(crate) static ALIASES: Index<usize> = Index(&[").unwrap();
    for (alias, id) in aliases {
        writeln!(out, "    ({alias:?}, {id}),").unwrap();
    }
    writeln!(out, "]);").unwrap();
}

fn write_language(out: &mut String, name: &str, language: &Language) {
    let Language {
        language_type,
        ace_mode,
        tm_scope,
        language_id,
        extensions,
        filenames,
        aliases,
        interpreters,
        color,
        codemirror_mode,
        codemirror_mime_type,
        group,
        fs_name,
        wrap,
    } = language;
    writeln!(
        out,
        "    Language {{
        name: {name:?}, language_type: LanguageType::{language_type:?}, language_id: {language_id},
        ace_mode: {ace_mode:?}, tm_scope: {tm_scope:?}, color: {color:?},
        extensions: {}, filenames: {}, aliases: {}, interpreters: {},
        codemirror_mode: {codemirror_mode:?}, codemirror_mime_type: {codemirror_mime_type:?},
        group: {group:?}, fs_name: {fs_name:?}, wrap: {wrap:?},
    }},",
        slice(extensions),
        slice(filenames),
        slice(aliases),
        slice(interpreters)
    )
    .unwrap();
}

// Sort once so the public matches_pattern helper can find cached regexes by text.
struct Patterns(Vec<String>);

impl Patterns {
    fn new(heuristics: &Heuristics) -> Self {
        fn collect(rules: &[HeuristicRule], patterns: &mut BTreeSet<String>) {
            for rule in rules {
                for list in [&rule.pattern, &rule.negative_pattern]
                    .into_iter()
                    .flatten()
                {
                    patterns.extend(list.iter().cloned());
                }
                if let Some(subrules) = &rule.and {
                    collect(subrules, patterns);
                }
            }
        }

        let mut patterns = BTreeSet::new();
        for list in heuristics.named_patterns.values() {
            patterns.extend(list.iter().cloned());
        }
        for block in &heuristics.disambiguations {
            collect(&block.rules, &mut patterns);
        }
        Self(patterns.into_iter().collect())
    }

    fn ids(&self, values: &[String]) -> Vec<usize> {
        values
            .iter()
            .map(|value| self.0.binary_search(value).unwrap())
            .collect()
    }

    fn optional(&self, values: &Option<Vec<String>>) -> String {
        match values {
            Some(values) => format!("Some(&{:?})", self.ids(values)),
            None => "None".into(),
        }
    }
}

fn write_rules(out: &mut String, rules: &[HeuristicRule], patterns: &Patterns) {
    writeln!(out, "&[").unwrap();
    for rule in rules {
        write!(out, "        HeuristicRule {{ language: {}, pattern: {}, negative_pattern: {}, named_pattern: {:?}, and: ",
            slice(&rule.language), patterns.optional(&rule.pattern), patterns.optional(&rule.negative_pattern), rule.named_pattern).unwrap();
        if let Some(subrules) = &rule.and {
            out.push_str("Some(");
            write_rules(out, subrules, patterns);
            out.push(')');
        } else {
            out.push_str("None");
        }
        writeln!(out, " }},").unwrap();
    }
    out.push_str("    ]");
}

fn write_heuristics(out: &mut String, heuristics: Heuristics) {
    let patterns = Patterns::new(&heuristics);
    let mut extensions = Index::new();
    writeln!(out, "pub static HEURISTICS: &[Disambiguation] = &[").unwrap();
    for (id, block) in heuristics.disambiguations.iter().enumerate() {
        for extension in &block.extensions {
            extensions
                .entry(extension.to_lowercase())
                .or_default()
                .insert(id);
        }
        write!(
            out,
            "    Disambiguation {{ extensions: &{:?}, rules: ",
            block.extensions
        )
        .unwrap();
        write_rules(out, &block.rules, &patterns);
        writeln!(out, " }},").unwrap();
    }
    writeln!(out, "];").unwrap();
    write_index(out, "BY_EXTENSION", extensions);

    let named: BTreeMap<_, _> = heuristics.named_patterns.iter().collect();
    writeln!(out, "pub(crate) static NAMED: Index<&[usize]> = Index(&[").unwrap();
    for (name, values) in named {
        writeln!(out, "    ({name:?}, &{:?}),", patterns.ids(values)).unwrap();
    }
    writeln!(out, "]);").unwrap();
    writeln!(out, "pub static PATTERNS: &[&str] = &[").unwrap();
    for pattern in patterns.0 {
        writeln!(out, "    {pattern:?},").unwrap();
    }
    writeln!(out, "];").unwrap();
}

// Language IDs follow name order (see `write_languages`). Upstream's `Language.popular` sorts
// the popular languages by name, ignoring case; a name that isn't a language is an error.
fn popular_ids(
    languages: &Languages,
    popular: Vec<String>,
) -> Result<Vec<usize>, Box<dyn std::error::Error>> {
    let names: BTreeSet<&String> = languages.keys().collect();
    let mut found = Vec::new();
    for name in &popular {
        let id = names
            .iter()
            .position(|known| *known == name)
            .ok_or_else(|| {
                format!("popular.yml names {name:?}, which languages.yml doesn't define")
            })?;
        found.push((name.to_lowercase(), id));
    }
    found.sort();
    Ok(found.into_iter().map(|(_, id)| id).collect())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let inputs = root.join("definitions");
    let languages = serde_saphyr::from_reader(fs::File::open(inputs.join("languages.yml"))?)?;
    let heuristics = serde_saphyr::from_reader(fs::File::open(inputs.join("heuristics.yml"))?)?;
    let vendor: VendorPatterns =
        serde_saphyr::from_reader(fs::File::open(inputs.join("vendor.yml"))?)?;
    let popular: Vec<String> =
        serde_saphyr::from_reader(fs::File::open(inputs.join("popular.yml"))?)?;
    let documentation: Vec<String> =
        serde_saphyr::from_reader(fs::File::open(inputs.join("documentation.yml"))?)?;

    let mut out = String::from("// Generated by cargo run -p linguist-codegen. Do not edit.\n");
    let popular = popular_ids(&languages, popular)?;
    write_languages(&mut out, languages);
    write_heuristics(&mut out, heuristics);
    writeln!(out, "pub static VENDOR: &[&str] = &[").unwrap();
    for pattern in vendor {
        writeln!(out, "    {pattern:?},").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub(crate) static POPULAR: &[usize] = &{popular:?};").unwrap();
    writeln!(out, "pub static DOCUMENTATION: &[&str] = &[").unwrap();
    for pattern in documentation {
        writeln!(out, "    {pattern:?},").unwrap();
    }
    writeln!(out, "];").unwrap();
    let destination = root.join("src/generated.rs");
    if fs::read_to_string(&destination).ok().as_ref() != Some(&out) {
        fs::write(destination, out)?;
    }
    Ok(())
}
