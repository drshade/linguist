mod test_detection_by_shebang {
    use linguist::{detect_language_by_shebang, shebang_interpreter};

    fn assert_interpreter(expected: Option<&str>, content: &str) {
        assert_eq!(
            shebang_interpreter(content).as_deref(),
            expected,
            "interpreter of {content:?}"
        );
    }

    fn detected_names(content: &str) -> Vec<&'static str> {
        detect_language_by_shebang(content)
            .expect("Should not error")
            .iter()
            .map(|lang| lang.name)
            .collect()
    }

    /// Cases ported verbatim from upstream's test/test_strategies.rb#test_shebangs.
    #[test]
    fn upstream_interpreter_cases() {
        assert_interpreter(None, "");
        assert_interpreter(None, "foo");
        assert_interpreter(None, "#bar");
        assert_interpreter(None, "#baz");
        assert_interpreter(None, "///");
        assert_interpreter(None, "\n\n\n\n\n");
        assert_interpreter(None, " #!/usr/sbin/ruby");
        assert_interpreter(None, "\n#!/usr/sbin/ruby");
        assert_interpreter(None, "#!");
        assert_interpreter(None, "#! ");
        assert_interpreter(None, "#!/usr/bin/env");
        assert_interpreter(None, "#!/usr/bin/env osascript -l JavaScript");
        assert_interpreter(None, "#!/usr/bin/env osascript -l AppleScript");
        assert_interpreter(None, "#!/usr/bin/env osascript -l foobar");
        assert_interpreter(None, "#!/usr/bin/osascript -l JavaScript");
        assert_interpreter(None, "#!/usr/bin/osascript -l foobar");

        assert_interpreter(Some("ruby"), "#!/usr/sbin/ruby\n# bar");
        assert_interpreter(Some("ruby"), "#!/usr/bin/ruby\n# foo");
        assert_interpreter(Some("ruby"), "#!/usr/sbin/ruby");
        assert_interpreter(Some("ruby"), "#!/usr/sbin/ruby foo bar baz\n");

        assert_interpreter(
            Some("Rscript"),
            "#!/usr/bin/env Rscript\n# example R script\n#\n",
        );
        assert_interpreter(Some("crystal"), "#!/usr/bin/env bin/crystal");
        assert_interpreter(Some("ruby"), "#!/usr/bin/env ruby\n# baz");

        assert_interpreter(Some("bash"), "#!/usr/bin/bash\n");
        assert_interpreter(Some("sh"), "#!/bin/sh");
        assert_interpreter(Some("python"), "#!/bin/python\n# foo\n# bar\n# baz");
        assert_interpreter(Some("python2"), "#!/usr/bin/python2.7\n\n\n\n");
        assert_interpreter(Some("python3"), "#!/usr/bin/python3\n\n\n\n");
        assert_interpreter(Some("sbcl"), "#!/usr/bin/sbcl --script\n\n");
        assert_interpreter(Some("perl"), "#! perl");

        assert_interpreter(Some("ruby"), "#!/bin/sh\n\n\nexec ruby $0 $@");

        assert_interpreter(
            Some("sh"),
            "#! /usr/bin/env A=003 B=149 C=150 D=xzd E=base64 F=tar G=gz H=head I=tail sh",
        );
        assert_interpreter(
            Some("python"),
            "#!/usr/bin/env foo=bar bar=foo python -cos=__import__(\"os\");",
        );
        assert_interpreter(Some("osascript"), "#!/usr/bin/env osascript");
        assert_interpreter(Some("osascript"), "#!/usr/bin/osascript");

        assert_interpreter(
            Some("ruby"),
            "#!/usr/bin/env -vS ruby -wKU\nputs ?t+?e+?s+?t",
        );
        assert_interpreter(Some("sed"), "#!/usr/bin/env --split-string sed -f\ny/a/A/");
        assert_interpreter(
            Some("deno"),
            "#!/usr/bin/env -S GH_TOKEN=ghp_*** deno run --allow-net\nconsole.log(1);",
        );
    }

    #[test]
    fn version_suffix_is_dropped_once() {
        assert_interpreter(Some("python3"), "#!/usr/bin/python3.11\n");
        assert_interpreter(Some("python3"), "#!/usr/bin/env python3.11\n");
        assert_interpreter(Some("perl5"), "#!/usr/bin/perl5.36\n");
    }

    #[test]
    fn exec_trick_needs_sh_and_the_first_five_lines() {
        assert_interpreter(
            Some("tclsh"),
            "#!/bin/sh\n# comment \\\nexec tclsh \"$0\" \"$@\"\n",
        );
        assert_interpreter(Some("sh"), "#!/bin/sh\n\n\n\n\nexec ruby $0 $@\n");
        assert_interpreter(Some("bash"), "#!/bin/bash\nexec ruby $0 $@\n");
    }

    #[test]
    fn carriage_return_line_endings() {
        assert_interpreter(Some("bash"), "#!/bin/bash\r\necho hi\r\n");
    }

    #[test]
    fn detects_language_by_interpreter() {
        assert_eq!(
            detected_names("#!/usr/bin/env python3\nprint(1)\n"),
            ["Python"]
        );
        assert_eq!(detected_names("#!/bin/bash\necho hi\n"), ["Shell"]);
        // `node` runs both, so the extension or heuristics decide
        assert_eq!(
            detected_names("#!/usr/bin/env node\n"),
            ["JavaScript", "TypeScript"]
        );
        assert_eq!(
            detected_names("#!/usr/bin/env -S deno run\n"),
            ["JavaScript", "TypeScript"]
        );
        assert_eq!(
            detected_names("#!/bin/sh\nexec ruby \"$0\" \"$@\"\n"),
            ["Ruby"]
        );
    }

    #[test]
    fn unknown_or_missing_interpreter_detects_nothing() {
        assert!(detected_names("#!/usr/bin/zzz-unknown\n").is_empty());
        assert!(detected_names("print('no shebang')\n").is_empty());
        assert!(detected_names("").is_empty());
        assert!(detected_names("#!/usr/bin/env osascript -l JavaScript\n").is_empty());
    }
}
