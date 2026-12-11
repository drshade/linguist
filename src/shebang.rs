//! Interpreter detection from a `#!` line, ported from upstream's `lib/linguist/shebang.rb`.

use crate::error::Result;
use crate::{DetectedLanguage, definitions, indexed};
use fancy_regex::Regex;
use std::sync::LazyLock;

/// Ruby's `\s`: ASCII whitespace including vertical tab (which `char::is_ascii_whitespace`
/// leaves out).
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}

/// A tiny cursor over the shebang line, standing in for Ruby's `StringScanner`.
struct Scanner<'a> {
    rest: &'a str,
}

impl<'a> Scanner<'a> {
    /// Consumes leading whitespace (`/\s+/`, optional).
    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches(is_space);
    }

    /// Returns the next run of non-whitespace (`/\S+/`) without consuming it.
    fn peek_token(&self) -> Option<&'a str> {
        let end = self.rest.find(is_space).unwrap_or(self.rest.len());
        (end > 0).then(|| &self.rest[..end])
    }

    /// Consumes and returns the next run of non-whitespace (`/\S+/`).
    fn token(&mut self) -> Option<&'a str> {
        let token = self.peek_token()?;
        self.rest = &self.rest[token.len()..];
        Some(token)
    }

    /// Consumes the next token and the whitespace after it if `accept` approves the token and
    /// whitespace follows it (`/(token\s+)/`).
    fn skip_token_if(&mut self, accept: impl Fn(&str) -> bool) -> bool {
        let Some(token) = self.peek_token() else {
            return false;
        };
        let after = &self.rest[token.len()..];
        if !after.starts_with(is_space) || !accept(token) {
            return false;
        }
        self.rest = after.trim_start_matches(is_space);
        true
    }
}

/// An `env` option such as `-S`, `-vS` or `--split-string` (`/-[i0uCSv]*|--\S+/`).
fn is_env_option(token: &str) -> bool {
    match token.strip_prefix("--") {
        Some(long) => !long.is_empty(),
        None => token
            .strip_prefix('-')
            .is_some_and(|flags| flags.chars().all(|c| "i0uCSv".contains(c))),
    }
}

/// An `env` variable assignment such as `FOO=bar` (`/\S+=\S+/`).
fn is_env_assignment(token: &str) -> bool {
    let bytes = token.as_bytes();
    bytes.len() >= 3 && bytes[1..bytes.len() - 1].contains(&b'=')
}

/// The multi-line shell trick `exec ruby "$0" "$@"`, used to run a script with an interpreter
/// whose path varies. Ruby's `\w` and `\s` are ASCII-only, hence the explicit classes.
static EXEC_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"exec ([a-zA-Z0-9_]+)[ \t\n\x0B\x0C\r"']+\$0[ \t\n\x0B\x0C\r"']+\$@"#)
        .expect("built-in exec regex compiles")
});

/// Extracts the interpreter named by a file's `#!` line.
///
/// This is a port of upstream linguist's `Shebang.interpreter`:
///
/// - the file must start with `#!`; only its first line is read;
/// - the interpreter is the last path component (`#!/usr/bin/ruby` → `ruby`, `#! perl` → `perl`);
/// - `/usr/bin/env` is skipped along with its options (`-S`, `-vS`, `--split-string`) and
///   variable assignments (`FOO=bar`), so `#!/usr/bin/env -S FOO=1 deno run` → `deno`;
/// - one trailing `.N` version is dropped, as upstream does (`python2.7` → `python2`,
///   `python3.11` → `python3`);
/// - for `sh`, a later `exec ruby "$0" "$@"` in the first five lines names the real
///   interpreter;
/// - `osascript -l <language>` yields no interpreter, because the language is chosen by the
///   argument.
///
/// Returns `None` when there is no shebang or it names no interpreter.
///
/// # Examples
///
/// ```
/// use linguist::shebang_interpreter;
///
/// assert_eq!(shebang_interpreter("#!/usr/bin/env python3\n").as_deref(), Some("python3"));
/// assert_eq!(shebang_interpreter("#!/usr/bin/python2.7\n").as_deref(), Some("python2"));
/// assert_eq!(shebang_interpreter("#!/bin/sh\nexec ruby \"$0\" \"$@\"\n").as_deref(), Some("ruby"));
/// assert_eq!(shebang_interpreter("print('no shebang')\n"), None);
/// ```
pub fn shebang_interpreter(file_contents: &str) -> Option<String> {
    if !file_contents.starts_with("#!") {
        return None;
    }
    let line = file_contents.split('\n').next().unwrap_or_default();
    let mut scanner = Scanner { rest: &line[2..] };

    // `/^#!\s*\S+/`: there must be something after the `#!`
    scanner.skip_space();
    let path = scanner.token()?;
    let mut script = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path);

    if script == "env" {
        scanner.skip_space();
        while scanner.skip_token_if(is_env_option) || scanner.skip_token_if(is_env_assignment) {}
        script = scanner.token()?;
    }

    // "python2.6" -> "python2"
    if let Some((name, version)) = script.rsplit_once('.')
        && !version.is_empty()
        && version.bytes().all(|b| b.is_ascii_digit())
    {
        script = name;
    }

    // "#! perl" -> "perl" (no `/` in the path, so the `#!` is still attached)
    if let Some(stripped) = script.strip_prefix("#!") {
        script = stripped.trim_start_matches(is_space);
    }

    let mut script = script.to_string();
    if script == "sh"
        && let Some(captures) = file_contents
            .split_inclusive('\n')
            .take(5)
            .find_map(|line| EXEC_REGEX.captures(line).ok().flatten())
    {
        script = captures[1].to_string();
    }

    // `osascript -l JavaScript` runs whatever language the argument names
    if script == "osascript" && scanner.rest.contains("-l") {
        return None;
    }

    let basename = script
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("");
    (!basename.is_empty()).then(|| basename.to_string())
}

/// Detects a language from the interpreter in a file's `#!` line.
///
/// The interpreter (see [`shebang_interpreter`]) is looked up in the `interpreters` lists of
/// `languages.yml`, like upstream linguist's shebang strategy, so `#!/usr/bin/env python3`
/// detects Python and `#!/bin/bash` detects Shell. Some interpreters are shared by several
/// languages; all of them are returned.
///
/// # Arguments
///
/// * `file_contents` - The contents of the file to analyze
///
/// # Returns
///
/// A Result containing the languages that use the interpreter, or an empty vector if there
/// is no shebang or its interpreter is unknown.
///
/// # Examples
///
/// ```
/// use linguist::detect_language_by_shebang;
///
/// let langs = detect_language_by_shebang("#!/usr/bin/env python3\nprint('hi')\n")?;
/// assert_eq!(langs[0].name, "Python");
///
/// let langs = detect_language_by_shebang("#!/bin/bash\necho hi\n")?;
/// assert_eq!(langs[0].name, "Shell");
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn detect_language_by_shebang(file_contents: &str) -> Result<Vec<DetectedLanguage>> {
    let Some(interpreter) = shebang_interpreter(file_contents) else {
        return Ok(vec![]);
    };
    let Some(language_names) = indexed::LANGUAGES_BY_INTERPRETER.get(&interpreter) else {
        return Ok(vec![]);
    };
    Ok(language_names
        .iter()
        .filter_map(|name| {
            definitions::LANGUAGES
                .get(name)
                .map(|definition| DetectedLanguage {
                    name: name.as_str(),
                    definition,
                })
        })
        .collect())
}
