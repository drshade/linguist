//! Popular languages, from upstream's `popular.yml`.

use crate::DetectedLanguage;
use crate::tables::{LANGUAGES, POPULAR, detected};

/// Returns `true` if `language_name` is one of upstream linguist's popular languages.
///
/// GitHub lists popular languages first in its language pickers; the list is maintained by
/// GitHub staff in upstream's `popular.yml`. The name must match a language name exactly
/// (as in [`DetectedLanguage::name`]). Popularity has no effect on detection.
///
/// # Examples
///
/// ```
/// use linguist::is_popular;
///
/// assert!(is_popular("Rust"));
/// assert!(!is_popular("COBOL"));
/// ```
pub fn is_popular(language_name: &str) -> bool {
    POPULAR
        .iter()
        .any(|&id| LANGUAGES[id].name == language_name)
}

/// Returns the popular languages in upstream's order: sorted by name, ignoring case
/// (`Language.popular` in upstream linguist).
///
/// # Examples
///
/// ```
/// use linguist::popular_languages;
///
/// let names: Vec<&str> = popular_languages().iter().map(|lang| lang.name).collect();
/// assert_eq!(names[..3], ["C", "C#", "C++"]);
/// assert!(names.contains(&"TypeScript"));
/// ```
pub fn popular_languages() -> Vec<DetectedLanguage> {
    POPULAR.iter().copied().map(detected).collect()
}
