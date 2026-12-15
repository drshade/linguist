mod test_gitattributes {
    use linguist::{GitAttributes, LinguistAttributes};

    fn attrs(attributes: &GitAttributes, path: &str) -> LinguistAttributes {
        attributes.for_path(path).expect("Should not error")
    }

    #[test]
    fn pattern_without_slash_matches_basename_at_any_depth() {
        let attributes = GitAttributes::parse("*.min.js linguist-vendored\n", "");
        assert_eq!(attrs(&attributes, "app.min.js").vendored, Some(true));
        assert_eq!(
            attrs(&attributes, "web/static/app.min.js").vendored,
            Some(true)
        );
        assert_eq!(attrs(&attributes, "web/static/app.js").vendored, None);
    }

    #[test]
    fn pattern_with_slash_is_anchored_to_the_file_directory() {
        let attributes = GitAttributes::parse(
            "docs/*.md linguist-documentation\n/build/* linguist-generated\n",
            "",
        );
        assert_eq!(
            attrs(&attributes, "docs/guide.md").documentation,
            Some(true)
        );
        assert_eq!(attrs(&attributes, "src/docs/guide.md").documentation, None);
        assert_eq!(
            attrs(&attributes, "docs/sub/guide.md").documentation,
            None,
            "* does not cross /"
        );
        assert_eq!(attrs(&attributes, "build/out.js").generated, Some(true));
        assert_eq!(attrs(&attributes, "src/build/out.js").generated, None);
    }

    #[test]
    fn double_star() {
        let attributes = GitAttributes::parse(
            "**/fixtures/** linguist-vendored\ngen/**/*.rs linguist-generated\n",
            "",
        );
        assert_eq!(attrs(&attributes, "fixtures/a.json").vendored, Some(true));
        assert_eq!(
            attrs(&attributes, "tests/fixtures/deep/a.json").vendored,
            Some(true)
        );
        assert_eq!(attrs(&attributes, "tests/fixtures.json").vendored, None);
        assert_eq!(attrs(&attributes, "gen/a.rs").generated, Some(true));
        assert_eq!(attrs(&attributes, "gen/x/y/a.rs").generated, Some(true));
        assert_eq!(attrs(&attributes, "src/gen/a.rs").generated, None);
    }

    #[test]
    fn later_lines_win_per_attribute() {
        let attributes = GitAttributes::parse(
            "*.js linguist-vendored linguist-generated\nsrc/*.js -linguist-vendored\n",
            "",
        );
        let src = attrs(&attributes, "src/app.js");
        assert_eq!(src.vendored, Some(false));
        assert_eq!(src.generated, Some(true), "untouched by the later line");
        assert_eq!(attrs(&attributes, "lib/app.js").vendored, Some(true));
    }

    #[test]
    fn set_unset_unspecified_and_values() {
        let attributes = GitAttributes::parse(
            "\
* linguist-detectable
*.a -linguist-detectable
*.b !linguist-detectable
*.c linguist-detectable=false
*.d linguist-detectable=true
*.e linguist-detectable=anything
",
            "",
        );
        assert_eq!(attrs(&attributes, "x.txt").detectable, Some(true));
        assert_eq!(attrs(&attributes, "x.a").detectable, Some(false));
        assert_eq!(attrs(&attributes, "x.b").detectable, None);
        assert_eq!(attrs(&attributes, "x.c").detectable, Some(false));
        assert_eq!(attrs(&attributes, "x.d").detectable, Some(true));
        assert_eq!(
            attrs(&attributes, "x.e").detectable,
            Some(true),
            "upstream treats any value but `false` as true"
        );
    }

    #[test]
    fn language_override_resolves_names_and_aliases() {
        let attributes = GitAttributes::parse(
            "\
*.inc linguist-language=PHP
*.pb linguist-language=protocol-buffer
*.h linguist-language=cpp
*.zz linguist-language=NotALanguage
*.x linguist-language
",
            "",
        );
        let resolve = |path: &str| {
            attrs(&attributes, path)
                .detected_language()
                .map(|lang| lang.name)
        };
        assert_eq!(resolve("lib/header.inc"), Some("PHP"));
        assert_eq!(resolve("api.pb"), Some("Protocol Buffer"));
        assert_eq!(resolve("widget.h"), Some("C++"));
        assert_eq!(resolve("a.zz"), None);
        assert_eq!(
            attrs(&attributes, "a.zz").language.as_deref(),
            Some("NotALanguage")
        );
        assert_eq!(attrs(&attributes, "a.x").language, None);
        assert_eq!(resolve("main.rs"), None);
    }

    #[test]
    fn nested_files_apply_inside_their_directory_and_override_parents() {
        let mut attributes = GitAttributes::parse("*.js linguist-vendored\n", "");
        attributes.add(
            "*.js -linguist-vendored\n/out/** linguist-generated\n",
            "packages/app",
        );
        assert_eq!(attrs(&attributes, "lib/a.js").vendored, Some(true));
        assert_eq!(
            attrs(&attributes, "packages/app/a.js").vendored,
            Some(false)
        );
        assert_eq!(
            attrs(&attributes, "packages/app/out/bundle.js").generated,
            Some(true)
        );
        assert_eq!(attrs(&attributes, "out/bundle.js").generated, None);
        assert_eq!(
            attrs(&attributes, "packages/application/a.js").vendored,
            Some(true),
            "a sibling with a common prefix is not inside packages/app"
        );
    }

    #[test]
    fn info_attributes_added_last_overrides_everything() {
        let mut attributes = GitAttributes::parse("*.js linguist-vendored\n", "");
        attributes.add("*.js linguist-vendored\n", "src");
        attributes.add("*.js !linguist-vendored\n", "");
        assert_eq!(attrs(&attributes, "src/a.js").vendored, None);
    }

    #[test]
    fn ignored_lines() {
        let attributes = GitAttributes::parse(
            "\
# a comment
   # an indented comment

!*.js linguist-vendored
docs/ linguist-documentation
[attr]vendor linguist-vendored
*.c text eol=lf
*.d bad*name linguist-vendored
",
            "",
        );
        assert_eq!(
            attrs(&attributes, "a.js"),
            LinguistAttributes::default(),
            "negative patterns are ignored"
        );
        assert_eq!(
            attrs(&attributes, "docs/a.md").documentation,
            None,
            "directory-only patterns don't match files"
        );
        assert_eq!(attrs(&attributes, "a.c"), LinguistAttributes::default());
        assert_eq!(
            attrs(&attributes, "a.d").vendored,
            None,
            "git rejects a line with an invalid attribute name"
        );
    }

    #[test]
    fn crlf_and_quoted_patterns() {
        let attributes = GitAttributes::parse(
            "*.gen.go linguist-generated\r\n\"my docs/*.md\" linguist-documentation\r\n\"tab\\there.txt\" linguist-vendored\n",
            "",
        );
        assert_eq!(attrs(&attributes, "api.gen.go").generated, Some(true));
        assert_eq!(
            attrs(&attributes, "my docs/intro.md").documentation,
            Some(true)
        );
        assert_eq!(attrs(&attributes, "tab\there.txt").vendored, Some(true));
    }

    #[test]
    fn character_classes_and_escapes() {
        let attributes = GitAttributes::parse(
            "v[0-9].js linguist-vendored\n\\#*.txt linguist-documentation\n",
            "",
        );
        assert_eq!(attrs(&attributes, "v1.js").vendored, Some(true));
        assert_eq!(attrs(&attributes, "vx.js").vendored, None);
        assert_eq!(attrs(&attributes, "#notes.txt").documentation, Some(true));
    }

    #[test]
    fn dir_argument_is_normalised() {
        for dir in ["src", "src/", "./src", "/src"] {
            let attributes = GitAttributes::parse("*.js linguist-vendored\n", dir);
            assert_eq!(attrs(&attributes, "src/a.js").vendored, Some(true), "{dir}");
            assert_eq!(attrs(&attributes, "a.js").vendored, None, "{dir}");
        }
        let attributes = GitAttributes::parse("*.js linguist-vendored\n", ".");
        assert_eq!(attrs(&attributes, "a.js").vendored, Some(true));
    }
}
