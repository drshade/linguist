//! Programming language detection library inspired by GitHub Linguist (and
//! using it's language and heuristic datasets)
//!
//! This crate provides fast, accurate programming language detection using:
//! - File extension matching
//! - Exact filename matching
//! - Vim and Emacs modeline detection
//! - Interpreter detection from a `#!` shebang line
//! - Content-based heuristic disambiguation
//! - Vendored file detection
//! - Binary content detection ([`is_binary`], git's rule)
//!
//! [`detect_language`] combines these into a single answer, in the same order as upstream
//! linguist; the individual `detect_language_by_*` functions and [`disambiguate`] remain
//! available for callers that need one strategy on its own.
//!
//! All language data is embedded at compile-time for zero-cost lookups.

pub mod definitions;
pub mod error;
pub(crate) mod indexed;
pub mod utils;

mod binary;
mod shebang;

use linguist_types::{HeuristicRule, Language};
use std::path::Path;

pub use binary::is_binary;
pub use error::{LinguistError, Result};
pub use shebang::{detect_language_by_shebang, shebang_interpreter};

/// Represents a detected programming language.
///
/// Contains both the language name and full language definition with metadata.
#[derive(Debug, Clone)]
pub struct DetectedLanguage {
    /// The name of the detected language (e.g., "Python", "Rust")
    pub name: &'static str,

    /// The full language definition with metadata (type, color, extensions, etc.)
    pub definition: &'static Language,
}

/// Detects a file's language by running each detection strategy in turn.
///
/// This is the function most callers want. It follows upstream linguist's strategy order,
/// with each step narrowing the candidates left by the previous one:
///
/// 1. **Modeline** (needs content): an explicit `vim: ft=…` or `-*- mode: … -*-` wins outright.
/// 2. **Filename**: exact names such as `Makefile` or `.gitignore`.
/// 3. **Shebang** (needs content): the interpreter in a `#!` line, such as
///    `#!/usr/bin/env python3`, narrows the filename candidates, if there were any.
/// 4. **Extension**: narrows the remaining candidates.
/// 5. **Heuristics** (needs content): disambiguates when candidates remain ambiguous.
///
/// Detection stops as soon as a single language remains. A step that finds nothing leaves
/// the candidates from earlier steps in place.
///
/// # Arguments
///
/// * `filepath` - Path or filename of the file
/// * `file_contents` - The file's contents, or `None` if unavailable (for example, a binary
///   file). Without contents only the filename and extension are considered.
///
/// # Returns
///
/// A Result containing a vector of DetectedLanguage:
/// - one language when detection is conclusive,
/// - several when the file is still ambiguous (the remaining candidates),
/// - none when the language is unknown.
///
/// # Examples
///
/// ```
/// use linguist::detect_language;
///
/// // Unambiguous extension, so no content needed
/// let langs = detect_language("script.py", None)?;
/// assert_eq!(langs[0].name, "Python");
///
/// // `.rs` is shared with RenderScript and XML: without content, all are returned
/// let langs = detect_language("src/main.rs", None)?;
/// assert!(langs.len() > 1);
/// let langs = detect_language("src/main.rs", Some("fn main() {}\n"))?;
/// assert_eq!(langs[0].name, "Rust");
///
/// // Ambiguous extension, resolved by content
/// let langs = detect_language("widget.h", Some("#include <iostream>\nclass Widget {};\n"))?;
/// assert_eq!(langs.len(), 1);
/// assert_eq!(langs[0].name, "C++");
///
/// // A modeline overrides the extension
/// let langs = detect_language("notes.txt", Some("# vim: ft=ruby\n"))?;
/// assert_eq!(langs[0].name, "Ruby");
///
/// // A shebang identifies a script without an extension
/// let langs = detect_language("bin/deploy", Some("#!/usr/bin/env bash\nset -e\n"))?;
/// assert_eq!(langs[0].name, "Shell");
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn detect_language<P: AsRef<Path>>(
    filepath: P,
    file_contents: Option<&str>,
) -> Result<Vec<DetectedLanguage>> {
    let path = filepath.as_ref();

    if let Some(content) = file_contents {
        let by_modeline = detect_language_by_modeline(content)?;
        if !by_modeline.is_empty() {
            return Ok(by_modeline);
        }
    }

    let candidates = detect_language_by_filename(path)?;
    if candidates.len() == 1 {
        return Ok(candidates);
    }

    let candidates = match file_contents {
        Some(content) => narrow_candidates(candidates, detect_language_by_shebang(content)?),
        None => candidates,
    };
    if candidates.len() == 1 {
        return Ok(candidates);
    }

    let candidates = narrow_candidates(candidates, detect_language_by_extension(path)?);
    if candidates.len() <= 1 {
        return Ok(candidates);
    }

    if let Some(content) = file_contents {
        let by_content = disambiguate(path, content)?;
        if !by_content.is_empty() {
            return Ok(by_content);
        }
    }

    Ok(candidates)
}

/// Narrows `candidates` to those also in `found`, as upstream's strategies do. An empty
/// side carries no information, so the other side is returned unchanged.
fn narrow_candidates(
    candidates: Vec<DetectedLanguage>,
    found: Vec<DetectedLanguage>,
) -> Vec<DetectedLanguage> {
    if candidates.is_empty() {
        return found;
    }
    let narrowed: Vec<DetectedLanguage> = candidates
        .iter()
        .filter(|candidate| found.iter().any(|lang| lang.name == candidate.name))
        .cloned()
        .collect();
    if narrowed.is_empty() {
        candidates
    } else {
        narrowed
    }
}

/// Detects programming language(s) by file extension.
///
/// Returns a Result containing either:
/// - Ok(Vec<DetectedLanguage>) with matching languages (empty vec if no matches)
/// - Err(LinguistError) on error
///
/// # Arguments
///
/// * `filename` - Path or filename to check
///
/// # Returns
///
/// A Result with a vector of DetectedLanguage. Empty if no matching language is found.
///
/// # Examples
///
/// ```
/// use linguist::detect_language_by_extension;
///
/// // Unambiguous extension
/// let langs = detect_language_by_extension("script.py")?;
/// assert_eq!(langs.len(), 1);
/// assert_eq!(langs[0].name, "Python");
///
/// // Some extensions are ambiguous
/// let langs = detect_language_by_extension("header.h")?;
/// assert!(langs.iter().any(|lang| lang.name == "C"));
/// assert!(langs.iter().any(|lang| lang.name == "C++"));
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn detect_language_by_extension<P: AsRef<Path>>(filepath: P) -> Result<Vec<DetectedLanguage>> {
    // Get just the filename
    //
    let filename_str = utils::get_filename_from_path(filepath.as_ref())?;

    // Try extensions from most specific (longest) to least specific (shortest),
    // returning as soon as any extension has matches. This ensures compound
    // extensions like `.antlers.html` take precedence over their simpler suffix
    // `.html`, preventing the more specific language from being lost during
    // subsequent disambiguation. Like upstream's `Language.find_by_extension`, matching
    // ignores case: `Cinc.Dockerfile` has the extension `.dockerfile`.
    let extensions = utils::extract_extensions(&filename_str.to_lowercase());
    for extension in extensions.iter().rev() {
        if let Some(language_names) = indexed::LANGUAGES_BY_EXTENSION.get(extension) {
            let matching_languages: Vec<DetectedLanguage> = language_names
                .iter()
                .filter_map(|lang_name| {
                    definitions::LANGUAGES
                        .get(lang_name)
                        .map(|lang_def| DetectedLanguage {
                            name: lang_name.as_str(),
                            definition: lang_def,
                        })
                })
                .collect();
            if !matching_languages.is_empty() {
                return Ok(matching_languages);
            }
        }
    }

    Ok(vec![])
}

/// Detects programming language(s) by exact filename match.
///
/// Returns languages that have the exact filename in their `filenames` list.
/// This is used for special files like "Makefile", ".gitignore", "Dockerfile", etc.
///
/// # Arguments
///
/// * `filename` - Path or filename to check
///
/// # Returns
///
/// A Result with a vector of DetectedLanguage. Empty if no matching language is found.
///
/// # Examples
///
/// ```
/// use linguist::detect_language_by_filename;
///
/// let langs = detect_language_by_filename("Makefile")?;
/// assert_eq!(langs.len(), 1);
/// assert_eq!(langs[0].name, "Makefile");
///
/// let langs = detect_language_by_filename(".gitignore")?;
/// assert_eq!(langs.len(), 1);
/// assert_eq!(langs[0].name, "Ignore List");
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn detect_language_by_filename<P: AsRef<Path>>(filepath: P) -> Result<Vec<DetectedLanguage>> {
    // Get just the filename
    //
    let filename_str = utils::get_filename_from_path(filepath.as_ref())?;

    // Use the filename index for O(1) lookup
    //
    let mut matching_languages = Vec::new();
    if let Some(language_names) = indexed::LANGUAGES_BY_FILENAME.get(filename_str) {
        for lang_name in language_names {
            if let Some(lang_def) = definitions::LANGUAGES.get(lang_name) {
                matching_languages.push(DetectedLanguage {
                    name: lang_name.as_str(),
                    definition: lang_def,
                });
            }
        }
    }

    Ok(matching_languages)
}

/// Number of lines searched for a modeline at each end of the file (upstream's `SEARCH_SCOPE`).
const MODELINE_SEARCH_SCOPE: usize = 5;

/// Detects a language from a Vim or Emacs modeline in the file contents.
///
/// Editors read a mode declaration from a comment near the start or end of a file, such as
/// `vim: set ft=ruby:` or `-*- mode: ruby -*-`. This function searches the first and last
/// five lines for one, like upstream linguist's modeline strategy, and resolves the declared
/// mode against language names and aliases (`ft=help` resolves to "Vim Help File").
///
/// Unlike [`disambiguate`], the result does not depend on the filename: a modeline is an
/// explicit statement of the file's language, so upstream applies it before any other
/// strategy.
///
/// # Arguments
///
/// * `file_contents` - The contents of the file to analyze
///
/// # Returns
///
/// A Result containing a vector with the declared language, or an empty vector if there is
/// no modeline or it names no known language.
///
/// # Examples
///
/// ```
/// use linguist::detect_language_by_modeline;
///
/// let langs = detect_language_by_modeline("# -*- mode: ruby -*-\nputs 'Hello'\n")?;
/// assert_eq!(langs[0].name, "Ruby");
///
/// let langs = detect_language_by_modeline("Some help text\n vim:tw=78:ts=8:ft=help:norl:\n")?;
/// assert_eq!(langs[0].name, "Vim Help File");
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn detect_language_by_modeline(file_contents: &str) -> Result<Vec<DetectedLanguage>> {
    let content = file_contents
        .strip_prefix('\u{FEFF}')
        .unwrap_or(file_contents);
    let lines: Vec<&str> = content.lines().collect();

    let header = &lines[..lines.len().min(MODELINE_SEARCH_SCOPE)];
    // A Vimball's modeline describes the archive format, not the file's language
    if header.iter().any(|line| line.contains("UseVimball")) {
        return Ok(vec![]);
    }
    let footer = &lines[lines.len().saturating_sub(MODELINE_SEARCH_SCOPE)..];
    let haystack = [header, footer].concat().join("\n");

    for regex in indexed::MODELINE_REGEXES.iter() {
        let captures = regex
            .captures(&haystack)
            .map_err(|e| LinguistError::InvalidRegex {
                pattern: regex.as_str().to_string(),
                error: e.to_string(),
            })?;
        let Some(mode) = captures.and_then(|c| c.get(1)) else {
            continue;
        };

        // Like upstream's `find_by_alias`, fall back to the part before a comma
        let mode = mode.as_str().to_lowercase();
        let lang_name = indexed::LANGUAGES_BY_ALIAS
            .get(&mode)
            .or_else(|| indexed::LANGUAGES_BY_ALIAS.get(mode.split(',').next()?));
        return Ok(lang_name
            .and_then(|name| {
                definitions::LANGUAGES
                    .get(name)
                    .map(|lang_def| DetectedLanguage {
                        name: name.as_str(),
                        definition: lang_def,
                    })
            })
            .into_iter()
            .collect());
    }

    Ok(vec![])
}

/// Disambiguates between multiple languages for a file using heuristic rules.
///
/// When multiple languages share the same file extension, this function uses
/// regex-based heuristics to determine the most likely language based on file content.
/// Uses a pre-built index for O(1) extension lookup performance.
///
/// Automatically handles UTF-8 BOM (Byte Order Mark) if present at the beginning
/// of the file content, which is common in files created by Windows/Visual Studio.
///
/// # Arguments
///
/// * `filename` - Path or filename to check (used to extract extension)
/// * `file_contents` - The contents of the file to analyze
///
/// # Returns
///
/// A Result containing a vector of DetectedLanguage if a match is found (empty vec if
/// no heuristic rules match), or an error if the path is invalid.
///
/// # Examples
///
/// ```
/// use linguist::disambiguate;
///
/// let content = "#!/usr/bin/env ruby\nputs 'Hello'";
/// let result = disambiguate("script.rb", content)?;
/// // Will return Ok(vec![DetectedLanguage { name: "Ruby", ... }])
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn disambiguate<P: AsRef<Path>>(
    filepath: P,
    file_contents: &str,
) -> Result<Vec<DetectedLanguage>> {
    // Get just the filename
    //
    let filename_str = utils::get_filename_from_path(filepath.as_ref())?;

    // Strip UTF-8 BOM if present (common in Windows/Visual Studio files)
    let content = file_contents
        .strip_prefix('\u{FEFF}')
        .unwrap_or(file_contents);

    // Look up disambiguations using the index for O(1) performance. Upstream's
    // `Heuristics#matches?` lowercases the filename, so case is ignored here too.
    for extension in &utils::extract_extensions(&filename_str.to_lowercase()) {
        if let Some(disambiguations) = indexed::DISAMBIGUATIONS_BY_EXTENSION.get(extension) {
            // Try each disambiguation that applies to this extension
            for disambiguation in disambiguations {
                // Try each rule in this disambiguation
                for rule in &disambiguation.rules {
                    if evaluate_rule(rule, content)?
                        && let Some(ref lang_names) = rule.language
                    {
                        let mut matching_languages = Vec::new();
                        for lang_name in lang_names {
                            // If we have a hit - find the language definition by name in the
                            // LANGUAGES struct
                            if let Some(lang_def) = definitions::LANGUAGES.get(lang_name) {
                                matching_languages.push(DetectedLanguage {
                                    name: lang_name.as_str(),
                                    definition: lang_def,
                                });
                            }
                        }
                        return Ok(matching_languages);
                    }
                }
            }
        }
    }

    // No disambiguation rules matched - this is not an error,
    // just means the file doesn't need disambiguation or no rules applied
    Ok(vec![])
}

/// Helper function to evaluate a single heuristic rule against file contents
///
fn evaluate_rule(rule: &HeuristicRule, file_contents: &str) -> Result<bool> {
    // If there's an 'and' clause, all sub-rules must match
    //
    if let Some(ref and_rules) = rule.and {
        for sub_rule in and_rules {
            if !evaluate_rule(sub_rule, file_contents)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }

    // Check named_pattern first
    //
    if let Some(ref named_pattern) = rule.named_pattern {
        match definitions::HEURISTICS.named_patterns.get(named_pattern) {
            Some(pattern) => {
                if !utils::matches_pattern(pattern, file_contents)? {
                    return Ok(false);
                }
            }
            None => {
                return Err(LinguistError::MissingNamedPattern(named_pattern.clone()));
            }
        }
    }

    // Check positive pattern
    //
    if let Some(ref pattern) = rule.pattern
        && !utils::matches_pattern(pattern, file_contents)?
    {
        return Ok(false);
    }

    // Check negative pattern
    //
    if let Some(ref neg_pattern) = rule.negative_pattern
        && utils::matches_pattern(neg_pattern, file_contents)?
    {
        return Ok(false);
    }

    // Otherwise it's a match!
    //
    Ok(true)
}

/// Checks if a file is a vendored/third-party file that should typically be excluded from statistics.
///
/// Vendored files are dependencies, libraries, or generated code that are not part of the
/// main project codebase. Examples include node_modules, vendor directories, minified files, etc.
///
/// # Arguments
///
/// * `filename` - Path or filename to check
///
/// # Returns
///
/// A Result containing `true` if the file matches any vendor pattern, `false` otherwise.
/// Returns an error if the path is invalid or regex patterns are malformed.
///
/// # Examples
///
/// ```
/// use linguist::is_vendored;
///
/// assert!(is_vendored("node_modules/react/index.js")?);
/// assert!(is_vendored("vendor/bundle/gems/rails.rb")?);
/// assert!(!is_vendored("src/main.rs")?);
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn is_vendored<P: AsRef<Path>>(filepath: P) -> Result<bool> {
    let path = filepath.as_ref();
    let path_str = path
        .to_str()
        .ok_or_else(|| LinguistError::InvalidPath(format!("{path:?}")))?;

    // Check if the path matches any precompiled vendor pattern
    //
    Ok(indexed::VENDOR_PATTERNS
        .iter()
        .any(|regex| regex.is_match(path_str).unwrap_or(false)))
}
