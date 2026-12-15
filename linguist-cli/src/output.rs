use crate::Cli;
use linguist::{DetectedLanguage, Strategy};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;

fn names(matches: &[DetectedLanguage]) -> Vec<&'static str> {
    matches.iter().map(|item| item.name).collect()
}

#[derive(Serialize)]
pub struct Step {
    strategy: &'static str,
    languages: Vec<&'static str>,
}

impl Step {
    pub fn new(strategy: Strategy, matches: &[DetectedLanguage]) -> Self {
        let strategy = match strategy {
            Strategy::Modeline => "Modeline",
            Strategy::Filename => "Filename",
            Strategy::Shebang => "Shebang",
            Strategy::Extension => "Extension",
            Strategy::Heuristics => "Heuristics",
        };
        Self {
            strategy,
            languages: names(matches),
        }
    }
}

#[derive(Serialize)]
pub struct FileResult {
    path: String,
    languages: Vec<&'static str>,
    binary: bool,
    #[serde(skip)]
    bytes: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    steps: Vec<Step>,
}

impl FileResult {
    pub fn new(path: &Path, bytes: u64, matches: &[DetectedLanguage], steps: Vec<Step>) -> Self {
        Self {
            path: path.display().to_string(),
            languages: names(matches),
            binary: false,
            bytes,
            steps,
        }
    }

    pub fn binary(path: &Path, bytes: u64) -> Self {
        Self {
            binary: true,
            ..Self::new(path, bytes, &[], Vec::new())
        }
    }

    fn label(&self) -> String {
        if self.binary {
            return "Binary".into();
        }
        if self.languages.is_empty() {
            return "Unknown".into();
        }
        self.languages.join(", ")
    }

    fn write(&self, out: &mut impl Write, args: &Cli, show_path: bool) -> io::Result<()> {
        if args.explain || args.raw() {
            if show_path {
                writeln!(out, "{}", self.path)?;
            }
            for step in &self.steps {
                writeln!(out, "{:<14}{}", step.strategy, step.languages.join(", "))?;
            }
            if args.raw() && !self.steps.is_empty() {
                return Ok(());
            }
            write!(out, "{:<14}", "Result")?;
        } else if show_path {
            write!(out, "{}\t", self.path)?;
        }
        writeln!(out, "{}", self.label())
    }
}

#[derive(Default, Serialize)]
pub struct Totals {
    language: &'static str,
    files: usize,
    bytes: u64,
    share: f64,
}

pub enum Report {
    Files(Vec<FileResult>),
    Summary(BTreeMap<&'static str, Totals>),
}

impl Report {
    pub fn new(summary: bool) -> Self {
        if summary {
            Self::Summary(BTreeMap::new())
        } else {
            Self::Files(Vec::new())
        }
    }

    pub fn add(&mut self, file: FileResult) {
        match self {
            Self::Files(files) => files.push(file),
            Self::Summary(totals) => {
                if file.binary {
                    return;
                }
                let language = match file.languages.as_slice() {
                    [] => "Unknown",
                    [single] => *single,
                    _ => "Ambiguous",
                };
                let row = totals.entry(language).or_insert_with(|| Totals {
                    language,
                    ..Totals::default()
                });
                row.files += 1;
                row.bytes += file.bytes;
            }
        }
    }

    pub fn write(self, mut out: impl Write, args: &Cli, show_path: bool) -> io::Result<()> {
        match self {
            Self::Files(files) => {
                if args.json {
                    serde_json::to_writer(&mut out, &files)?;
                    return writeln!(out);
                }
                for file in files {
                    file.write(&mut out, args, show_path)?;
                }
            }
            Self::Summary(totals) => {
                let mut rows: Vec<_> = totals.into_values().collect();
                let total: u64 = rows.iter().map(|row| row.bytes).sum();
                for row in &mut rows {
                    row.share = 100.0 * row.bytes as f64 / total.max(1) as f64;
                }
                rows.sort_by_key(|row| std::cmp::Reverse(row.bytes));
                if args.json {
                    serde_json::to_writer(&mut out, &rows)?;
                    return writeln!(out);
                }
                let width = rows
                    .iter()
                    .map(|row| row.language.chars().count())
                    .max()
                    .unwrap_or(0)
                    .max(8);
                writeln!(
                    out,
                    "{:<width$}  {:>7}  {:>12}  {:>7}",
                    "Language", "Files", "Bytes", "Share"
                )?;
                for row in rows {
                    writeln!(
                        out,
                        "{:<width$}  {:>7}  {:>12}  {:>6.1}%",
                        row.language, row.files, row.bytes, row.share
                    )?;
                }
            }
        }
        Ok(())
    }
}
