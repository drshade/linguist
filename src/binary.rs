//! Binary content detection.

/// Number of leading bytes git inspects for a NUL byte (`FIRST_FEW_BYTES` in git's `xdiff-interface.c`).
const BINARY_SCAN_LENGTH: usize = 8000;

/// Returns `true` if `content` looks binary by git's rule: a NUL byte in the first 8000 bytes.
///
/// This is the test `git diff` and `git grep` use (`buffer_is_binary`), so a file reported as
/// binary here is one git also treats as binary. Empty content is not binary. Use it to decide
/// whether to read a file as text before passing its contents to [`detect_language`]; for
/// binary files, pass `None` so only the filename and extension are considered.
///
/// Upstream linguist's `BlobHelper#binary?` is broader: it asks CharlockHolmes, which reports
/// PNG, GIF, JPEG and PDF signatures as binary and UTF-16/UTF-32 byte-order marks as text
/// before scanning the first megabyte for a NUL byte, and then treats content whose
/// character encoding cannot be detected as binary too. Linguist also skips files whose
/// MIME type (from the extension) is binary unless a language claims the filename. This
/// function deliberately implements only git's cheap, deterministic rule.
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
