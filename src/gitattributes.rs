//! Linguist overrides from `.gitattributes` files.
//!
//! Upstream linguist reads five attributes through libgit2 (`lib/linguist/lazy_blob.rb`):
//! `linguist-language`, `linguist-vendored`, `linguist-generated`, `linguist-documentation` and
//! `linguist-detectable`. This module parses `.gitattributes` text and evaluates those
//! attributes for a path with git's pattern rules, as implemented by `gix-attributes`.

use crate::error::{LinguistError, Result};
use crate::{DetectedLanguage, tables};
use gix_attributes::search::{MetadataCollection, Outcome};
use gix_attributes::{Search, StateRef};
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

/// Parsed `.gitattributes` files, evaluated together for linguist's attributes.
///
/// [`gix-attributes`](https://docs.rs/gix-attributes) does the matching, so patterns follow git's
/// rules:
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
/// - negative patterns (`!pattern`) are ignored, as git ignores them; macro definitions
///   (`[attr]name attr…`) apply from files added with an empty `dir`, as git reads them only
///   from the root `.gitattributes` and `.git/info/attributes`.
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
    search: Search,
    collection: MetadataCollection,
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
        // gix takes the list's base from the source's parent relative to `root`.
        self.search
            .add_patterns_buffer(
                text.as_bytes(),
                Path::new(dir).join(".gitattributes"),
                Some(Path::new("")),
                &mut self.collection,
                dir.is_empty(),
            )
            .expect("a .gitattributes path always has a parent directory");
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

        let mut out = Outcome::default();
        out.initialize_with_selection(
            &self.collection,
            [LANGUAGE, VENDORED, GENERATED, DOCUMENTATION, DETECTABLE],
        );
        self.search.pattern_matching_relative_path(
            path_str.into(),
            gix_glob::pattern::Case::Sensitive,
            Some(false),
            &mut out,
        );

        let mut attrs = LinguistAttributes::default();
        for m in out.iter_selected() {
            let state = m.assignment.state;
            match m.assignment.name.as_str() {
                LANGUAGE => {
                    attrs.language = match state {
                        StateRef::Value(value) => Some(value.as_bstr().to_string()),
                        _ => None,
                    }
                }
                VENDORED => attrs.vendored = boolean(state),
                GENERATED => attrs.generated = boolean(state),
                DOCUMENTATION => attrs.documentation = boolean(state),
                _ => attrs.detectable = boolean(state),
            }
        }
        Ok(attrs)
    }
}

/// Upstream's `boolean_attribute`: set, or any value but `false`, is true.
fn boolean(state: StateRef<'_>) -> Option<bool> {
    match state {
        StateRef::Unspecified => None,
        StateRef::Set => Some(true),
        StateRef::Unset => Some(false),
        StateRef::Value(value) => Some(value.as_bstr() != "false"),
    }
}
