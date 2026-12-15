//! Documentation path detection, from upstream's `documentation.yml`.

use crate::error::{LinguistError, Result};
use crate::tables;
use fancy_regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// Every pattern in `documentation.yml`, joined into one alternation as upstream's
/// `BlobHelper::DocumentationRegexp` does, so a path is matched in a single pass.
static DOCUMENTATION_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&tables::DOCUMENTATION.join("|")).expect("documentation.yml patterns compile")
});

/// Checks if a file is documentation, which upstream linguist excludes from language statistics.
///
/// The path is matched against upstream's `documentation.yml`: top-level documentation, example
/// and sample directories (`docs/`, `man/`, `examples/`, `samples/`), `Documentation/` and
/// `javadoc/` directories at any depth, and files such as `README`, `CHANGELOG`, `LICENSE` and
/// `CONTRIBUTING` anywhere. Pass the path relative to the repository root: several patterns are
/// anchored to its start.
///
/// # Arguments
///
/// * `filepath` - Path of the file, relative to the repository root
///
/// # Returns
///
/// A Result containing `true` if the path matches a documentation pattern, `false` otherwise.
/// Returns an error if the path is not valid UTF-8.
///
/// # Examples
///
/// ```
/// use linguist::is_documentation;
///
/// assert!(is_documentation("docs/guide.md")?);
/// assert!(is_documentation("crates/foo/README.md")?);
/// assert!(!is_documentation("src/docs/guide.md")?); // `docs/` only counts at the root
/// assert!(!is_documentation("src/main.rs")?);
/// # Ok::<(), linguist::LinguistError>(())
/// ```
pub fn is_documentation<P: AsRef<Path>>(filepath: P) -> Result<bool> {
    let path = filepath.as_ref();
    let path_str = path
        .to_str()
        .ok_or_else(|| LinguistError::InvalidPath(format!("{path:?}")))?;
    DOCUMENTATION_REGEX
        .is_match(path_str)
        .map_err(|e| LinguistError::InvalidRegex {
            pattern: DOCUMENTATION_REGEX.as_str().to_string(),
            error: e.to_string(),
        })
}
