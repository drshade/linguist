//! Binary content detection.

/// Number of leading bytes git inspects for a NUL byte (`FIRST_FEW_BYTES` in git's `xdiff-interface.c`).
const BINARY_SCAN_LENGTH: usize = 8000;

/// Returns `true` if the first 8,000 bytes of `content` contain a NUL byte.
///
/// For binary files, pass `None` as the contents to [`detect_language`] to detect
/// the language using only the filename and extension.
///
/// [`detect_language`]: crate::detect_language
///
/// # Examples
///
/// ```
/// use linguist::is_binary;
///
/// assert!(is_binary(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"));
/// assert!(!is_binary(b"fn main() {}\n"));
/// assert!(!is_binary(b""));
/// ```
pub fn is_binary(content: &[u8]) -> bool {
    let scanned = &content[..content.len().min(BINARY_SCAN_LENGTH)];
    scanned.contains(&0)
}
