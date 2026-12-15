mod test_documentation {
    use linguist::is_documentation;

    fn assert_documentation(path: &str) {
        assert!(
            is_documentation(path).unwrap(),
            "{path} should be documentation"
        );
    }

    fn refute_documentation(path: &str) {
        assert!(
            !is_documentation(path).unwrap(),
            "{path} should not be documentation"
        );
    }

    /// Every pattern in documentation.yml must compile on its own, so a bad upstream sync names
    /// the offending pattern instead of failing the joined regex.
    #[test]
    fn every_documentation_pattern_compiles() {
        let patterns = linguist::definitions::DOCUMENTATION;
        assert!(!patterns.is_empty());
        let failures: Vec<String> = patterns
            .iter()
            .filter_map(|pattern| {
                fancy_regex::Regex::new(pattern)
                    .err()
                    .map(|e| format!("  pattern: {pattern:?}\n    error: {e}"))
            })
            .collect();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    // Cases ported from upstream's test/test_file_blob.rb#test_documentation.

    #[test]
    fn documentation_directories() {
        assert_documentation("doc/foo.html");
        assert_documentation("docs/foo.html");
        refute_documentation("project/doc/foo.html");
        refute_documentation("project/docs/foo.html");

        assert_documentation("Documentation/foo.md");
        assert_documentation("documentation/foo.md");
        assert_documentation("project/Documentation/foo.md");
        assert_documentation("project/documentation/foo.md");

        assert_documentation("javadoc/foo.html");
        assert_documentation("project/javadoc/foo.html");

        assert_documentation("man/foo.html");
        refute_documentation("project/man/foo.html");

        assert_documentation("examples/some-file.pl");
        assert_documentation("Examples/some-example-file.rb");
        assert_documentation("Samples/Ruby/foo.rb");
    }

    #[test]
    fn documentation_files() {
        for name in [
            "README",
            "CHANGE",
            "CHANGELOG",
            "CHANGES",
            "CONTRIBUTING",
            "COPYING",
            "INSTALL",
        ] {
            assert_documentation(name);
            assert_documentation(&format!("{name}.md"));
            assert_documentation(&format!("{name}.txt"));
            assert_documentation(&format!("foo/{name}"));
        }
        assert_documentation("Readme");
        assert_documentation("readme");

        assert_documentation("LICENSE");
        assert_documentation("LICENCE.md");
        assert_documentation("License.txt");
        assert_documentation("LICENSE.txt");
        assert_documentation("foo/LICENSE");

        refute_documentation("foo.md");
        refute_documentation("src/main.rs");
    }
}
