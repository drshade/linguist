mod test_binary {
    use linguist::is_binary;

    #[test]
    fn text_is_not_binary() {
        assert!(!is_binary(b"fn main() {}\n"));
        assert!(!is_binary("caf\u{e9} \u{1F600}\n".as_bytes()));
    }

    #[test]
    fn empty_is_not_binary() {
        assert!(!is_binary(b""));
    }

    #[test]
    fn nul_byte_is_binary() {
        assert!(is_binary(b"\0"));
        assert!(is_binary(b"text\0more text"));
        assert!(is_binary(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"));
    }

    #[test]
    fn only_the_first_8000_bytes_are_scanned() {
        let mut late = vec![b'a'; 8000];
        late.push(0);
        assert!(
            !is_binary(&late),
            "a NUL at offset 8000 is past git's window"
        );

        let mut last_scanned = vec![b'a'; 7999];
        last_scanned.push(0);
        assert!(
            is_binary(&last_scanned),
            "offset 7999 is the last byte git scans"
        );
    }

    #[test]
    fn non_utf8_without_nul_is_not_binary() {
        // Latin-1 text is not UTF-8, but git still treats it as text
        assert!(!is_binary(b"caf\xe9\n"));
    }
}
