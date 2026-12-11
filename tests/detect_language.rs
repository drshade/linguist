mod test_detect_language {
    use linguist::detect_language;

    fn detected_names(filename: &str, content: Option<&str>) -> Vec<&'static str> {
        detect_language(filename, content)
            .expect("Should not error")
            .iter()
            .map(|lang| lang.name)
            .collect()
    }

    /// Helper: Assert that exactly the expected language is detected
    fn assert_detects_only(filename: &str, content: Option<&str>, expected_language: &str) {
        assert_eq!(
            detected_names(filename, content),
            [expected_language],
            "Expected only '{}' for '{}'",
            expected_language,
            filename
        );
    }

    #[test]
    fn unambiguous_extension() {
        assert_detects_only("script.py", None, "Python");
        assert_detects_only("src/main.rs", Some("fn main() {}\n"), "Rust");
    }

    #[test]
    fn exact_filename() {
        assert_detects_only("Makefile", None, "Makefile");
        assert_detects_only("project/.gitignore", None, "Ignore List");
    }

    #[test]
    fn filename_beats_ambiguous_extension() {
        // `.txt` is ambiguous, but the exact filename settles it
        assert_detects_only("CMakeLists.txt", Some("project(foo)\n"), "CMake");
    }

    #[test]
    fn ambiguous_extension_resolved_by_content() {
        assert_detects_only(
            "widget.h",
            Some("#include <iostream>\nclass Widget {};\n"),
            "C++",
        );
    }

    #[test]
    fn ambiguous_extension_without_content_returns_candidates() {
        let names = detected_names("widget.h", None);
        assert!(
            names.len() > 1,
            "Expected several candidates, got {names:?}"
        );
        assert!(names.contains(&"C"));
        assert!(names.contains(&"C++"));
    }

    #[test]
    fn ambiguous_filename_without_content_returns_candidates() {
        assert_eq!(detected_names(".releaserc", None), ["JSON", "YAML"]);
    }

    #[test]
    fn modeline_overrides_extension() {
        assert_detects_only("notes.txt", Some("# vim: ft=ruby\n"), "Ruby");
        assert_detects_only("Makefile", Some("# -*- mode: python -*-\n"), "Python");
    }

    #[test]
    fn modeline_resolves_vim_help() {
        assert_detects_only(
            "doc/plugin.txt",
            Some("*plugin.txt*  A plugin\n\n vim:tw=78:ts=8:ft=help:norl:\n"),
            "Vim Help File",
        );
    }

    #[test]
    fn shebang_with_unicode_env_assignment() {
        assert_detects_only(
            "script",
            Some("#!/usr/bin/env -S LANG=café python3\n"),
            "Python",
        );
    }

    #[test]
    fn shebang_without_extension() {
        assert_detects_only("bin/deploy", Some("#!/usr/bin/env bash\nset -e\n"), "Shell");
        assert_detects_only(
            "script",
            Some("#!/usr/bin/env python3\nprint(1)\n"),
            "Python",
        );
        assert!(detected_names("bin/deploy", None).is_empty());
    }

    #[test]
    fn shebang_beats_extension() {
        // Upstream runs the shebang strategy before the extension strategy
        assert_detects_only(
            "tool.rb",
            Some("#!/usr/bin/env python\nprint(1)\n"),
            "Python",
        );
    }

    #[test]
    fn filename_beats_shebang() {
        assert_detects_only("Makefile", Some("#!/usr/bin/make -f\nall:\n"), "Makefile");
    }

    #[test]
    fn shebang_narrows_ambiguous_extension() {
        // `.pl` is Perl, Prolog or Raku; the interpreter settles it before heuristics run
        assert_detects_only("script.pl", Some("#!/usr/bin/perl\nprint 1;\n"), "Perl");
        assert_detects_only(
            "query.pl",
            Some("#!/usr/bin/env swipl\n:- initialization(main).\n"),
            "Prolog",
        );
    }

    #[test]
    fn unknown_file() {
        assert!(detected_names("mystery.zzzunknown", Some("???\n")).is_empty());
        assert!(detected_names("mystery", None).is_empty());
    }
}
