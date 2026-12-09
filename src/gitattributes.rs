//! Linguist overrides from `.gitattributes` files.
//!
//! Upstream linguist reads five attributes through libgit2 (`lib/linguist/lazy_blob.rb`):
//! `linguist-language`, `linguist-vendored`, `linguist-generated`, `linguist-documentation` and
//! `linguist-detectable`. This module parses `.gitattributes` text and evaluates those
//! attributes for a path with git's own pattern rules (`attr.c`, `dir.c` and `wildmatch.c`), so
//! no git library is needed.

use crate::error::{LinguistError, Result};
use crate::{DetectedLanguage, tables};
use std::path::Path;

const LANGUAGE: &str = "linguist-language";
const VENDORED: &str = "linguist-vendored";
const GENERATED: &str = "linguist-generated";
const DOCUMENTATION: &str = "linguist-documentation";
const DETECTABLE: &str = "linguist-detectable";

/// The linguist attributes `.gitattributes` assigns to one path.
///
/// Each field is `None` when no line sets the attribute (or the last matching line resets it
/// with `!attr`), in which case the caller should fall back to its own detection, as upstream
/// does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinguistAttributes {
    /// The value of `linguist-language=NAME`, as written. Use
    /// [`detected_language`](Self::detected_language) to resolve it to a language.
    /// `linguist-language` without a value, or `-linguist-language`, gives `None`.
    pub language: Option<String>,
    /// `linguist-vendored`: overrides [`is_vendored`](crate::is_vendored).
    pub vendored: Option<bool>,
    /// `linguist-generated`: marks the file as generated (or not).
    pub generated: Option<bool>,
    /// `linguist-documentation`: marks the file as documentation (or not).
    pub documentation: Option<bool>,
    /// `linguist-detectable`: whether the file's language counts in language statistics.
    pub detectable: Option<bool>,
}

impl LinguistAttributes {
    /// Resolves [`language`](Self::language) to a language, like upstream's
    /// `Language.find_by_alias`: the name or any alias, ignoring case, with spaces written as
    /// `-` (`linguist-language=Protocol-Buffer`). Returns `None` when no language is set or the
    /// name is unknown.
    pub fn detected_language(&self) -> Option<DetectedLanguage> {
        let name = self.language.as_deref()?.to_lowercase();
        let id = tables::ALIASES
            .get(&name)
            .or_else(|| tables::ALIASES.get(name.split(',').next()?))?;
        Some(tables::detected(id))
    }
}

/// The state an attributes line gives an attribute (git's `ATTR__TRUE`, `ATTR__FALSE`,
/// `ATTR__UNSET` and string values).
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    /// `attr`
    Set,
    /// `-attr`
    Unset,
    /// `!attr`: back to unspecified
    Unspecified,
    /// `attr=value`
    Value(String),
}

#[derive(Debug, Clone)]
struct Rule {
    pattern: Vec<u8>,
    /// The pattern has no `/` (other than a trailing one), so it matches the basename at any
    /// depth (git's `PATTERN_FLAG_NODIR`).
    basename_only: bool,
    /// Linguist attributes on the line, in order.
    states: Vec<(&'static str, State)>,
}

#[derive(Debug, Clone)]
struct AttributesFile {
    /// Directory containing the file, relative to the repository root, without a trailing
    /// slash; empty for the root.
    dir: String,
    rules: Vec<Rule>,
}

/// Parsed `.gitattributes` files, evaluated together for linguist's attributes.
///
/// Patterns follow git's rules:
///
/// - a pattern without a `/` matches the file name at any depth below the attributes file
///   (`*.min.js`);
/// - a pattern with a `/` is anchored to the attributes file's directory (`/build/*.js`,
///   `docs/*.md`), where `*` and `?` stop at `/`;
/// - `**/` matches any leading directories, `/**` everything inside, and `/**/` zero or more
///   directories;
/// - `[a-z]`, `[!a-z]`, `[[:digit:]]` and `\` escapes work as in git; quoted patterns use C
///   escapes;
/// - a pattern ending in `/` matches only directories, so it never applies to a file (git
///   documents `dir/**` for that);
/// - negative patterns (`!pattern`) and macro definitions (`[attr]`) are ignored, as git
///   ignores the former and linguist never needs the latter.
///
/// When several lines set the same attribute, the last one wins, attribute by attribute;
/// `attr` sets it, `-attr` unsets it, `attr=value` gives it a value and `!attr` returns it to
/// unspecified. Across files, later files win: add them in git's order of precedence, from the
/// root `.gitattributes` down to the deepest directory, then `.git/info/attributes` (with an
/// empty `dir`). A file applies only to paths inside its directory.
///
/// # Examples
///
/// ```
/// use linguist::GitAttributes;
///
/// let mut attributes = GitAttributes::parse(
///     "*.js linguist-vendored\n/generated/** linguist-generated\n",
///     "",
/// );
/// attributes.add("*.inc linguist-language=PHP\n", "web");
///
/// let attrs = attributes.for_path("web/lib/jquery.js")?;
/// assert_eq!(attrs.vendored, Some(true));
/// assert_eq!(attrs.generated, None);
///
/// assert_eq!(attributes.for_path("generated/api/client.rs")?.generated, Some(true));
///
/// let attrs = attributes.for_path("web/header.inc")?;
/// assert_eq!(attrs.detected_language().unwrap().name, "PHP");
/// assert_eq!(attributes.for_path("header.inc")?.language, None); // outside web/
/// # Ok::<(), linguist::LinguistError>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct GitAttributes {
    files: Vec<AttributesFile>,
}

impl GitAttributes {
    /// An empty set of attributes files.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses one `.gitattributes` file.
    ///
    /// `dir` is the directory containing the file, relative to the repository root: `""` for
    /// the root `.gitattributes`, `"src/web"` for `src/web/.gitattributes`.
    pub fn parse(text: &str, dir: &str) -> Self {
        let mut attributes = Self::new();
        attributes.add(text, dir);
        attributes
    }

    /// Adds another attributes file, with higher precedence than those added before it.
    /// See [`GitAttributes::parse`] for `dir`.
    pub fn add(&mut self, text: &str, dir: &str) -> &mut Self {
        let dir = dir.trim_start_matches("./").trim_matches('/');
        let dir = if dir == "." { "" } else { dir };
        self.files.push(AttributesFile {
            dir: dir.to_string(),
            rules: text.lines().filter_map(parse_line).collect(),
        });
        self
    }

    /// Evaluates the linguist attributes for a file.
    ///
    /// # Arguments
    ///
    /// * `filepath` - Path of the file, relative to the repository root
    ///
    /// # Returns
    ///
    /// The attributes, or an error if the path is not valid UTF-8.
    pub fn for_path<P: AsRef<Path>>(&self, filepath: P) -> Result<LinguistAttributes> {
        let path = filepath.as_ref();
        let path_str = path
            .to_str()
            .ok_or_else(|| LinguistError::InvalidPath(format!("{path:?}")))?;
        #[cfg(windows)]
        let path_str = &path_str.replace('\\', "/");
        let path_str = path_str.trim_start_matches("./");
        let basename = path_str.rsplit('/').next().unwrap_or(path_str);

        let mut language = State::Unspecified;
        let mut vendored = State::Unspecified;
        let mut generated = State::Unspecified;
        let mut documentation = State::Unspecified;
        let mut detectable = State::Unspecified;

        for file in &self.files {
            // A file only applies to paths in its own directory (`name` is the path relative
            // to it).
            let name = if file.dir.is_empty() {
                path_str
            } else {
                match path_str
                    .strip_prefix(file.dir.as_str())
                    .and_then(|rest| rest.strip_prefix('/'))
                {
                    Some(rest) => rest,
                    None => continue,
                }
            };
            for rule in &file.rules {
                let matched = if rule.basename_only {
                    wildmatch(&rule.pattern, basename.as_bytes(), false)
                } else {
                    wildmatch(&rule.pattern, name.as_bytes(), true)
                };
                if !matched {
                    continue;
                }
                for (attr, state) in &rule.states {
                    let slot = match *attr {
                        LANGUAGE => &mut language,
                        VENDORED => &mut vendored,
                        GENERATED => &mut generated,
                        DOCUMENTATION => &mut documentation,
                        _ => &mut detectable,
                    };
                    *slot = state.clone();
                }
            }
        }

        Ok(LinguistAttributes {
            language: match language {
                State::Value(value) => Some(value),
                _ => None,
            },
            vendored: boolean(vendored),
            generated: boolean(generated),
            documentation: boolean(documentation),
            detectable: boolean(detectable),
        })
    }
}

/// Upstream's `boolean_attribute`: set, or any value but `false`, is true.
fn boolean(state: State) -> Option<bool> {
    match state {
        State::Unspecified => None,
        State::Set => Some(true),
        State::Unset => Some(false),
        State::Value(value) => Some(value != "false"),
    }
}

/// git's attribute-line separators.
fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// git's `attr_name_valid`: `[-._0-9a-zA-Z]+`, not starting with `-`.
fn attr_name_valid(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
}

/// Parses one line (git's `parse_attr_line`), keeping only linguist attributes. Returns `None`
/// for blank lines, comments, macro definitions, negative patterns, invalid lines and lines
/// that set no linguist attribute.
fn parse_line(line: &str) -> Option<Rule> {
    let line = line.trim_start_matches(is_blank);
    if line.is_empty() || line.starts_with('#') {
        return None;
    }

    let (mut pattern, states) = match line.strip_prefix('"').and_then(unquote_c_style) {
        Some((pattern, rest)) => (pattern, rest),
        None => {
            let end = line.find(is_blank).unwrap_or(line.len());
            (line.as_bytes()[..end].to_vec(), &line[end..])
        }
    };
    if pattern.starts_with(b"[attr]") {
        return None;
    }
    if pattern.first() == Some(&b'!') {
        // git: "Negative patterns are ignored in git attributes"
        return None;
    }
    if pattern.last() == Some(&b'/') {
        // Matches directories only, never the files inside them
        return None;
    }

    let mut parsed = Vec::new();
    for token in states.split(is_blank).filter(|token| !token.is_empty()) {
        let (name, state) = if let Some(name) = token.strip_prefix('-') {
            (name, State::Unset)
        } else if let Some(name) = token.strip_prefix('!') {
            (name, State::Unspecified)
        } else if let Some((name, value)) = token.split_once('=') {
            (name, State::Value(value.to_string()))
        } else {
            (token, State::Set)
        };
        if !attr_name_valid(name) {
            // git rejects the whole line
            return None;
        }
        let attr = match name {
            LANGUAGE => LANGUAGE,
            VENDORED => VENDORED,
            GENERATED => GENERATED,
            DOCUMENTATION => DOCUMENTATION,
            DETECTABLE => DETECTABLE,
            _ => continue,
        };
        parsed.push((attr, state));
    }
    if parsed.is_empty() {
        return None;
    }

    let basename_only = !pattern.contains(&b'/');
    if !basename_only && pattern.first() == Some(&b'/') {
        pattern.remove(0);
    }
    Some(Rule {
        pattern,
        basename_only,
        states: parsed,
    })
}

/// git's `unquote_c_style` for a quoted pattern: `quoted` starts just after the opening `"`.
/// Returns the unquoted bytes and the rest of the line, or `None` if the quoting is invalid
/// (git then reads the pattern unquoted).
fn unquote_c_style(quoted: &str) -> Option<(Vec<u8>, &str)> {
    let bytes = quoted.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        match *bytes.get(i)? {
            b'"' => return Some((out, &quoted[i + 1..])),
            b'\\' => {
                i += 1;
                let escaped = *bytes.get(i)?;
                let byte = match escaped {
                    b'a' => 0x07,
                    b'b' => 0x08,
                    b'f' => 0x0C,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'v' => 0x0B,
                    b'\\' | b'"' => escaped,
                    b'0'..=b'3' => {
                        let digits = bytes.get(i..i + 3)?;
                        if !digits.iter().all(|d| (b'0'..=b'7').contains(d)) {
                            return None;
                        }
                        i += 2;
                        (digits[0] - b'0') << 6 | (digits[1] - b'0') << 3 | (digits[2] - b'0')
                    }
                    _ => return None,
                };
                out.push(byte);
            }
            byte => out.push(byte),
        }
        i += 1;
    }
}

const WM_MATCH: i32 = 0;
const WM_NOMATCH: i32 = 1;
const WM_ABORT_ALL: i32 = -1;
const WM_ABORT_TO_STARSTAR: i32 = -2;

/// Matches `text` against a git wildmatch `pattern`. With `pathname` (git's `WM_PATHNAME`),
/// `*`, `?` and brackets never match `/`, and `**` spans directories.
fn wildmatch(pattern: &[u8], text: &[u8], pathname: bool) -> bool {
    dowild(pattern, text, pathname) == WM_MATCH
}

/// The byte at `i`, or NUL past the end (the C original walks NUL-terminated strings).
fn at(bytes: &[u8], i: usize) -> u8 {
    bytes.get(i).copied().unwrap_or(0)
}

fn is_glob_special(c: u8) -> bool {
    matches!(c, b'*' | b'?' | b'[' | b'\\')
}

/// A port of `dowild` from git's `wildmatch.c` (without case folding). Indices into `p` are
/// relative to the start of this call's pattern, as pointer arithmetic is in the original.
fn dowild(p: &[u8], text: &[u8], pathname: bool) -> i32 {
    let mut pi = 0;
    let mut ti = 0;
    loop {
        let mut p_ch = at(p, pi);
        if p_ch == 0 {
            break;
        }
        let mut t_ch = at(text, ti);
        if t_ch == 0 && p_ch != b'*' {
            return WM_ABORT_ALL;
        }
        match p_ch {
            b'\\' => {
                // Literal match with the following character
                pi += 1;
                p_ch = at(p, pi);
                if t_ch != p_ch {
                    return WM_NOMATCH;
                }
            }
            b'?' => {
                if pathname && t_ch == b'/' {
                    return WM_NOMATCH;
                }
            }
            b'*' => {
                let match_slash;
                pi += 1;
                if at(p, pi) == b'*' {
                    let prev_p = pi;
                    pi += 1;
                    while at(p, pi) == b'*' {
                        pi += 1;
                    }
                    if !pathname {
                        match_slash = true;
                    } else if (prev_p < 2 || p[prev_p - 2] == b'/')
                        && (at(p, pi) == 0
                            || at(p, pi) == b'/'
                            || (at(p, pi) == b'\\' && at(p, pi + 1) == b'/'))
                    {
                        // `foo/**/bar` matches both `foo/bar` and `foo/a/bar`
                        if at(p, pi) == b'/'
                            && dowild(&p[pi + 1..], &text[ti..], pathname) == WM_MATCH
                        {
                            return WM_MATCH;
                        }
                        match_slash = true;
                    } else {
                        match_slash = false;
                    }
                } else {
                    match_slash = !pathname;
                }
                if at(p, pi) == 0 {
                    // Trailing `**` matches everything; trailing `*` only up to a slash
                    if !match_slash && text[ti..].contains(&b'/') {
                        return WM_ABORT_TO_STARSTAR;
                    }
                    return WM_MATCH;
                } else if !match_slash && at(p, pi) == b'/' {
                    // One asterisk followed by a slash matches the next directory
                    match text[ti..].iter().position(|&c| c == b'/') {
                        Some(offset) => ti += offset,
                        None => return WM_ABORT_ALL,
                    }
                    pi += 1;
                    ti += 1;
                    continue;
                }
                loop {
                    if t_ch == 0 {
                        break;
                    }
                    // Skip ahead to the next occurrence of a following literal
                    if !is_glob_special(at(p, pi)) {
                        let literal = at(p, pi);
                        loop {
                            t_ch = at(text, ti);
                            if t_ch == 0 || !(match_slash || t_ch != b'/') || t_ch == literal {
                                break;
                            }
                            ti += 1;
                        }
                        if t_ch != literal {
                            return if match_slash {
                                WM_ABORT_ALL
                            } else {
                                WM_ABORT_TO_STARSTAR
                            };
                        }
                    }
                    let matched = dowild(&p[pi..], &text[ti..], pathname);
                    if matched != WM_NOMATCH {
                        if !match_slash || matched != WM_ABORT_TO_STARSTAR {
                            return matched;
                        }
                    } else if !match_slash && t_ch == b'/' {
                        return WM_ABORT_TO_STARSTAR;
                    }
                    ti += 1;
                    t_ch = at(text, ti);
                }
                return WM_ABORT_ALL;
            }
            b'[' => {
                pi += 1;
                p_ch = at(p, pi);
                if p_ch == b'^' {
                    p_ch = b'!';
                }
                let negated = p_ch == b'!';
                if negated {
                    pi += 1;
                    p_ch = at(p, pi);
                }
                let mut prev_ch = 0u8;
                let mut matched = false;
                loop {
                    if p_ch == 0 {
                        return WM_ABORT_ALL;
                    }
                    if p_ch == b'\\' {
                        pi += 1;
                        p_ch = at(p, pi);
                        if p_ch == 0 {
                            return WM_ABORT_ALL;
                        }
                        if t_ch == p_ch {
                            matched = true;
                        }
                    } else if p_ch == b'-'
                        && prev_ch != 0
                        && at(p, pi + 1) != 0
                        && at(p, pi + 1) != b']'
                    {
                        pi += 1;
                        p_ch = at(p, pi);
                        if p_ch == b'\\' {
                            pi += 1;
                            p_ch = at(p, pi);
                            if p_ch == 0 {
                                return WM_ABORT_ALL;
                            }
                        }
                        if t_ch <= p_ch && t_ch >= prev_ch {
                            matched = true;
                        }
                        p_ch = 0; // so prev_ch becomes 0
                    } else if p_ch == b'[' && at(p, pi + 1) == b':' {
                        pi += 2;
                        let start = pi;
                        while at(p, pi) != 0 && at(p, pi) != b']' {
                            pi += 1;
                        }
                        p_ch = at(p, pi);
                        if p_ch == 0 {
                            return WM_ABORT_ALL;
                        }
                        if pi == start || p[pi - 1] != b':' {
                            // No closing ":]": treat the `[` as a literal in the set
                            pi = start - 2;
                            p_ch = b'[';
                            if t_ch == p_ch {
                                matched = true;
                            }
                        } else {
                            let class_matches = match &p[start..pi - 1] {
                                b"alnum" => t_ch.is_ascii_alphanumeric(),
                                b"alpha" => t_ch.is_ascii_alphabetic(),
                                b"blank" => matches!(t_ch, b' ' | b'\t'),
                                b"cntrl" => t_ch.is_ascii_control(),
                                b"digit" => t_ch.is_ascii_digit(),
                                b"graph" => t_ch.is_ascii_graphic(),
                                b"lower" => t_ch.is_ascii_lowercase(),
                                b"print" => t_ch.is_ascii_graphic() || t_ch == b' ',
                                b"punct" => t_ch.is_ascii_punctuation(),
                                b"space" => {
                                    matches!(t_ch, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
                                }
                                b"upper" => t_ch.is_ascii_uppercase(),
                                b"xdigit" => t_ch.is_ascii_hexdigit(),
                                _ => return WM_ABORT_ALL, // malformed [:class:]
                            };
                            if class_matches {
                                matched = true;
                            }
                            p_ch = 0;
                        }
                    } else if t_ch == p_ch {
                        matched = true;
                    }
                    prev_ch = p_ch;
                    pi += 1;
                    p_ch = at(p, pi);
                    if p_ch == b']' {
                        break;
                    }
                }
                if matched == negated || (pathname && t_ch == b'/') {
                    return WM_NOMATCH;
                }
            }
            _ => {
                if t_ch != p_ch {
                    return WM_NOMATCH;
                }
            }
        }
        pi += 1;
        ti += 1;
    }
    if at(text, ti) != 0 {
        WM_NOMATCH
    } else {
        WM_MATCH
    }
}

#[cfg(test)]
mod tests {
    use super::wildmatch;

    /// Every case-sensitive case in git's t/t3070-wildmatch.sh: (pattern, text, plain, pathname).
    /// The script's `XXX/` prefix stands for a leading `/`.
    #[test]
    fn git_wildmatch_cases() {
        let cases: &[(&str, &str, bool, bool)] = &[
            ("foo", "foo", true, true),
            ("bar", "foo", false, false),
            ("", "", true, true),
            ("???", "foo", true, true),
            ("??", "foo", false, false),
            ("*", "foo", true, true),
            ("f*", "foo", true, true),
            ("*f", "foo", false, false),
            ("*foo*", "foo", true, true),
            ("*ob*a*r*", "foobar", true, true),
            ("*ab", "aaaaaaabababab", true, true),
            ("foo\\*", "foo*", true, true),
            ("foo\\*bar", "foobar", false, false),
            ("f\\\\oo", "f\\oo", true, true),
            ("foo\\", "foo\\", false, false),
            ("*[al]?", "ball", true, true),
            ("[ten]", "ten", false, false),
            ("**[!te]", "ten", true, true),
            ("**[!ten]", "ten", false, false),
            ("t[a-g]n", "ten", true, true),
            ("t[!a-g]n", "ten", false, false),
            ("t[!a-g]n", "ton", true, true),
            ("t[^a-g]n", "ton", true, true),
            ("a[]]b", "a]b", true, true),
            ("a[]-]b", "a-b", true, true),
            ("a[]-]b", "a]b", true, true),
            ("a[]-]b", "aab", false, false),
            ("a[]a-]b", "aab", true, true),
            ("]", "]", true, true),
            ("foo*bar", "foo/baz/bar", true, false),
            ("foo**bar", "foo/baz/bar", true, false),
            ("foo**bar", "foobazbar", true, true),
            ("foo/**/bar", "foo/baz/bar", true, true),
            ("foo/**/**/bar", "foo/baz/bar", false, true),
            ("foo/**/bar", "foo/b/a/z/bar", true, true),
            ("foo/**/**/bar", "foo/b/a/z/bar", true, true),
            ("foo/**/bar", "foo/bar", false, true),
            ("foo/**/**/bar", "foo/bar", false, true),
            ("foo?bar", "foo/bar", true, false),
            ("foo[/]bar", "foo/bar", true, false),
            ("foo[^a-z]bar", "foo/bar", true, false),
            ("f[^eiu][^eiu][^eiu][^eiu][^eiu]r", "foo/bar", true, false),
            ("f[^eiu][^eiu][^eiu][^eiu][^eiu]r", "foo-bar", true, true),
            ("**/foo", "foo", false, true),
            ("**/foo", "/foo", true, true),
            ("**/foo", "bar/baz/foo", true, true),
            ("*/foo", "bar/baz/foo", true, false),
            ("**/bar*", "foo/bar/baz", true, false),
            ("**/bar/*", "deep/foo/bar/baz", true, true),
            ("**/bar/*", "deep/foo/bar/baz/", true, false),
            ("**/bar/**", "deep/foo/bar/baz/", true, true),
            ("**/bar/*", "deep/foo/bar", false, false),
            ("**/bar/**", "deep/foo/bar/", true, true),
            ("**/bar**", "foo/bar/baz", true, false),
            ("*/bar/**", "foo/bar/baz/x", true, true),
            ("*/bar/**", "deep/foo/bar/baz/x", true, false),
            ("**/bar/*/*", "deep/foo/bar/baz/x", true, true),
            ("a[c-c]st", "acrt", false, false),
            ("a[c-c]rt", "acrt", true, true),
            ("[!]-]", "]", false, false),
            ("[!]-]", "a", true, true),
            ("\\", "", false, false),
            ("\\", "\\", false, false),
            ("*/\\", "/\\", false, false),
            ("*/\\\\", "/\\", true, true),
            ("foo", "foo", true, true),
            ("@foo", "@foo", true, true),
            ("@foo", "foo", false, false),
            ("\\[ab]", "[ab]", true, true),
            ("[[]ab]", "[ab]", true, true),
            ("[[:]ab]", "[ab]", true, true),
            ("[[::]ab]", "[ab]", false, false),
            ("[[:digit]ab]", "[ab]", true, true),
            ("[\\[:]ab]", "[ab]", true, true),
            ("\\??\\?b", "?a?b", true, true),
            ("\\a\\b\\c", "abc", true, true),
            ("", "foo", false, false),
            ("**/t[o]", "foo/bar/baz/to", true, true),
            ("[[:alpha:]][[:digit:]][[:upper:]]", "a1B", true, true),
            ("[[:digit:][:upper:][:space:]]", "a", false, false),
            ("[[:digit:][:upper:][:space:]]", "A", true, true),
            ("[[:digit:][:upper:][:space:]]", "1", true, true),
            ("[[:digit:][:upper:][:spaci:]]", "1", false, false),
            ("[[:digit:][:upper:][:space:]]", " ", true, true),
            ("[[:digit:][:upper:][:space:]]", ".", false, false),
            ("[[:digit:][:punct:][:space:]]", ".", true, true),
            ("[[:xdigit:]]", "5", true, true),
            ("[[:xdigit:]]", "f", true, true),
            ("[[:xdigit:]]", "D", true, true),
            (
                "[[:alnum:][:alpha:][:blank:][:cntrl:][:digit:][:graph:][:lower:][:print:][:punct:][:space:][:upper:][:xdigit:]]",
                "_",
                true,
                true,
            ),
            (
                "[^[:alnum:][:alpha:][:blank:][:cntrl:][:digit:][:lower:][:space:][:upper:][:xdigit:]]",
                ".",
                true,
                true,
            ),
            ("[a-c[:digit:]x-z]", "5", true, true),
            ("[a-c[:digit:]x-z]", "b", true, true),
            ("[a-c[:digit:]x-z]", "y", true, true),
            ("[a-c[:digit:]x-z]", "q", false, false),
            ("[\\\\-^]", "]", true, true),
            ("[\\\\-^]", "[", false, false),
            ("[\\-_]", "-", true, true),
            ("[\\]]", "]", true, true),
            ("[\\]]", "\\]", false, false),
            ("[\\]]", "\\", false, false),
            ("a[]b", "ab", false, false),
            ("a[]b", "a[]b", false, false),
            ("ab[", "ab[", false, false),
            ("[!", "ab", false, false),
            ("[-", "ab", false, false),
            ("[-]", "-", true, true),
            ("[a-", "-", false, false),
            ("[!a-", "-", false, false),
            ("[--A]", "-", true, true),
            ("[--A]", "5", true, true),
            ("[ --]", " ", true, true),
            ("[ --]", "$", true, true),
            ("[ --]", "-", true, true),
            ("[ --]", "0", false, false),
            ("[---]", "-", true, true),
            ("[------]", "-", true, true),
            ("[a-e-n]", "j", false, false),
            ("[a-e-n]", "-", true, true),
            ("[!------]", "a", true, true),
            ("[]-a]", "[", false, false),
            ("[]-a]", "^", true, true),
            ("[!]-a]", "^", false, false),
            ("[!]-a]", "[", true, true),
            ("[a^bc]", "^", true, true),
            ("[a-]b]", "-b]", true, true),
            ("[\\]", "\\", false, false),
            ("[\\\\]", "\\", true, true),
            ("[!\\\\]", "\\", false, false),
            ("[A-\\\\]", "G", true, true),
            ("b*a", "aaabbb", false, false),
            ("*ba*", "aabcaa", false, false),
            ("[,]", ",", true, true),
            ("[\\\\,]", ",", true, true),
            ("[\\\\,]", "\\", true, true),
            ("[,-.]", "-", true, true),
            ("[,-.]", "+", false, false),
            ("[,-.]", "-.]", false, false),
            ("[\\1-\\3]", "2", true, true),
            ("[\\1-\\3]", "3", true, true),
            ("[\\1-\\3]", "4", false, false),
            ("[[-\\]]", "\\", true, true),
            ("[[-\\]]", "[", true, true),
            ("[[-\\]]", "]", true, true),
            ("[[-\\]]", "-", false, false),
            (
                "-*-*-*-*-*-*-12-*-*-*-m-*-*-*",
                "-adobe-courier-bold-o-normal--12-120-75-75-m-70-iso8859-1",
                true,
                true,
            ),
            (
                "-*-*-*-*-*-*-12-*-*-*-m-*-*-*",
                "-adobe-courier-bold-o-normal--12-120-75-75-X-70-iso8859-1",
                false,
                false,
            ),
            (
                "-*-*-*-*-*-*-12-*-*-*-m-*-*-*",
                "-adobe-courier-bold-o-normal--12-120-75-75-/-70-iso8859-1",
                false,
                false,
            ),
            (
                "/*/*/*/*/*/*/12/*/*/*/m/*/*/*",
                "/adobe/courier/bold/o/normal//12/120/75/75/m/70/iso8859/1",
                true,
                true,
            ),
            (
                "/*/*/*/*/*/*/12/*/*/*/m/*/*/*",
                "/adobe/courier/bold/o/normal//12/120/75/75/X/70/iso8859/1",
                false,
                false,
            ),
            (
                "**/*a*b*g*n*t",
                "abcd/abcdefg/abcdefghijk/abcdefghijklmnop.txt",
                true,
                true,
            ),
            (
                "**/*a*b*g*n*t",
                "abcd/abcdefg/abcdefghijk/abcdefghijklmnop.txtz",
                false,
                false,
            ),
            ("*/*/*", "foo", false, false),
            ("*/*/*", "foo/bar", false, false),
            ("*/*/*", "foo/bba/arr", true, true),
            ("*/*/*", "foo/bb/aa/rr", true, false),
            ("**/**/**", "foo/bb/aa/rr", true, true),
            ("*X*i", "abcXdefXghi", true, true),
            ("*X*i", "ab/cXd/efXg/hi", true, false),
            ("*/*X*/*/*i", "ab/cXd/efXg/hi", true, true),
            ("**/*X*/**/*i", "ab/cXd/efXg/hi", true, true),
            ("fo", "foo", false, false),
            ("foo/bar", "foo/bar", true, true),
            ("foo/*", "foo/bar", true, true),
            ("foo/*", "foo/bba/arr", true, false),
            ("foo/**", "foo/bba/arr", true, true),
            ("foo*", "foo/bba/arr", true, false),
            ("foo**", "foo/bba/arr", true, false),
            ("foo/*arr", "foo/bba/arr", true, false),
            ("foo/**arr", "foo/bba/arr", true, false),
            ("foo/*z", "foo/bba/arr", false, false),
            ("foo/**z", "foo/bba/arr", false, false),
            ("foo?bar", "foo/bar", true, false),
            ("foo[/]bar", "foo/bar", true, false),
            ("foo[^a-z]bar", "foo/bar", true, false),
            ("*Xg*i", "ab/cXd/efXg/hi", true, false),
            ("[A-Z]", "a", false, false),
            ("[A-Z]", "A", true, true),
            ("[a-z]", "A", false, false),
            ("[a-z]", "a", true, true),
            ("[[:upper:]]", "a", false, false),
            ("[[:upper:]]", "A", true, true),
            ("[[:lower:]]", "A", false, false),
            ("[[:lower:]]", "a", true, true),
            ("[B-Za]", "A", false, false),
            ("[B-Za]", "a", true, true),
            ("[B-a]", "A", false, false),
            ("[B-a]", "a", true, true),
            ("[Z-y]", "z", false, false),
            ("[Z-y]", "Z", true, true),
        ];
        for &(pattern, text, plain, pathname) in cases {
            assert_eq!(
                wildmatch(pattern.as_bytes(), text.as_bytes(), false),
                plain,
                "wildmatch({pattern:?}, {text:?})"
            );
            assert_eq!(
                wildmatch(pattern.as_bytes(), text.as_bytes(), true),
                pathname,
                "wildmatch({pattern:?}, {text:?}, WM_PATHNAME)"
            );
        }
    }
}
