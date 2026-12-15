//! Ported from upstream's test/test_generated.rb. Cases that upstream reads from its
//! `samples/` directory run against `tests/samples` (fetched by `tests/pull-samples.sh`) and
//! are skipped without it; cases that read `test/fixtures/` (not vendored here) are rewritten
//! with inline content that exercises the same rule.

mod test_generated {
    use linguist::is_generated;
    use std::path::Path;

    /// Upstream's `generated_*_without_loading_data`: the path alone decides.
    fn generated_without_data(path: &str) {
        assert!(
            is_generated(path, None).unwrap(),
            "{path} was not recognised as a generated file"
        );
    }

    fn not_generated_without_data(path: &str) {
        assert!(
            !is_generated(path, None).unwrap(),
            "{path} was incorrectly recognised as a generated file"
        );
    }

    fn generated(path: &str, content: &str) {
        assert!(
            is_generated(path, Some(content)).unwrap(),
            "{path} with {content:?} was not recognised as a generated file"
        );
    }

    fn not_generated(path: &str, content: &str) {
        assert!(
            !is_generated(path, Some(content)).unwrap(),
            "{path} with {content:?} was incorrectly recognised as a generated file"
        );
    }

    /// Upstream's `generated_sample_loading_data`: the path alone can't decide, the sample's
    /// content does. Returns false (and checks nothing) when the samples aren't fetched.
    fn sample_needs_data(name: &str, expected: bool) -> bool {
        let path = Path::new("tests/samples").join(name);
        let Ok(content) = std::fs::read_to_string(&path) else {
            if Path::new("tests/samples").exists() {
                panic!("sample {name} is missing");
            }
            return false;
        };
        assert!(
            !is_generated(&path, None).unwrap(),
            "{name} was decided without reading its content"
        );
        assert_eq!(
            is_generated(&path, Some(&content)).unwrap(),
            expected,
            "{name}: expected generated = {expected}"
        );
        true
    }

    #[test]
    fn path_rules() {
        // Xcode project files
        generated_without_data("Binary/MainMenu.nib");
        generated_without_data("Dummy/foo.xcworkspacedata");
        generated_without_data("Dummy/foo.xcuserstate");

        // IntelliJ
        generated_without_data(".idea/workspace.xml");
        generated_without_data("project/.idea/modules.xml");

        // Cocoapods
        for prefix in ["", "Dummy/"] {
            generated_without_data(&format!("{prefix}Pods/Pods.xcodeproj"));
            generated_without_data(&format!("{prefix}Pods/SwiftDependency/foo.swift"));
            generated_without_data(&format!("{prefix}Pods/ObjCDependency/foo.h"));
            generated_without_data(&format!("{prefix}Pods/ObjCDependency/foo.m"));
        }

        // Carthage
        for prefix in ["", "src/"] {
            generated_without_data(&format!("{prefix}Carthage/Build/.Dependency.version"));
            generated_without_data(&format!("{prefix}Carthage/Build/iOS/Dependency.framework"));
            generated_without_data(&format!("{prefix}Carthage/Build/Mac/Dependency.framework"));
        }

        // Go-specific vendored paths
        generated_without_data("go/vendor/github.com/foo.go");
        generated_without_data("go/vendor/golang.org/src/foo.c");
        generated_without_data("go/vendor/gopkg.in/some/nested/path/foo.go");
        not_generated_without_data("go/vendor/-bad-.com/foo.go");

        // .NET designer file
        generated_without_data("Dummy/foo.designer.cs");
        generated_without_data("Dummy/foo.Designer.cs");
        generated_without_data("Dummy/foo.designer.vb");
        generated_without_data("Dummy/foo.Designer.vb");

        // Lock files
        generated_without_data("JSON/composer.lock");
        generated_without_data("Dummy/npm-shrinkwrap.json");
        generated_without_data("Dummy/package-lock.json");
        generated_without_data("Dummy/pnpm-lock.yaml");
        generated_without_data("JSON/filenames/bun.lock");
        generated_without_data("bun.lockb");
        generated_without_data("Dummy/apm.lock.yaml");
        generated_without_data("Cargo.lock");
        generated_without_data("deno.lock");
        generated_without_data("flake.lock");
        generated_without_data("sub/MODULE.bazel.lock");
        generated_without_data("Gopkg.lock");
        generated_without_data("glide.lock");
        generated_without_data("pixi.lock");
        generated_without_data("esy.lock");
        generated_without_data("app/foo.esy.lock");
        generated_without_data("infra/.terraform.lock.hcl");
        generated_without_data("Dummy/Pipfile.lock");
        generated_without_data(".secrets.baseline");

        // Node modules
        generated_without_data("Dummy/node_modules/foo.js");

        // Yarn Plug'n'Play
        generated_without_data(".pnp.js");
        generated_without_data(".pnp.cjs");
        generated_without_data(".pnp.mjs");
        generated_without_data(".pnp.loader.mjs");

        // Godep saved dependencies
        generated_without_data("Godeps/Godeps.json");
        generated_without_data("Godeps/_workspace/src/github.com/kr/s3/sign.go");

        // Generated by Zephir
        generated_without_data("C/exception.zep.c");
        generated_without_data("C/exception.zep.h");
        generated_without_data("PHP/exception.zep.php");

        // Source maps by name
        generated_without_data("Data/bootstrap.css.map");
        generated_without_data("Generated/linked.css.map");
        generated_without_data("dist/app.JS.map");

        // Specflow
        generated_without_data("Features/BindingCulture.feature.cs");

        // GraphQL Relay
        generated_without_data("Javascript/__generated__/App_user.graphql.js");

        // Cargo
        generated_without_data("TOML/filenames/Cargo.toml.orig");

        // Package.resolved, poetry, pdm, uv
        generated_without_data("JSON/filenames/Package.resolved");
        generated_without_data("TOML/filenames/poetry.lock");
        generated_without_data("TOML/filenames/pdm.lock");
        generated_without_data("TOML/filenames/uv.lock");

        // coverage.py `coverage html` output
        for prefix in ["", "Dummy/"] {
            for file in ["index.html", "coverage_html.js", "style.css", "status.json"] {
                generated_without_data(&format!("{prefix}htmlcov/{file}"));
            }
        }

        // Gradle and Maven wrappers
        generated_without_data("Shell/filenames/gradlew");
        generated_without_data("Batchfile/filenames/gradlew.bat");
        generated_without_data("Shell/filenames/mvnw");
        generated_without_data("Batchfile/filenames/mvnw.cmd");

        // mise-en-place lock files
        generated_without_data("TOML/filenames/mise.lock");
        generated_without_data("TOML/filenames/mise.local.lock");
        generated_without_data("TOML/filenames/mise.test.lock");
        generated_without_data("TOML/filenames/mise.test.local.lock");
        not_generated_without_data("mise..lock");
        not_generated_without_data("mymise.lock");

        // Julia package manifests
        generated_without_data("TOML/filenames/Manifest.toml");
        generated_without_data("TOML/filenames/JuliaManifest.toml");
        generated_without_data("TOML/filenames/Manifest-v1.12.toml");
        generated_without_data("TOML/filenames/JuliaManifest-v1.12.toml");
        not_generated_without_data("Manifest-v1.toml");

        // Pascal type libraries
        generated_without_data("src/Excel_TLB.pas");

        // SQLx offline queries
        let hash = "0123456789abcdef".repeat(4);
        generated_without_data(&format!(".sqlx/query-{hash}.json"));
        generated_without_data(&format!("crates/db/.sqlx/query-{hash}.json"));
        not_generated_without_data(&format!("sqlx/query-{hash}.json"));
        not_generated_without_data(&format!(".sqlx/query-{}.json", &hash[1..]));
    }

    /// Upstream's test_check_not_generated: deliberately not marked as generated.
    #[test]
    fn deliberately_not_generated() {
        not_generated_without_data("Jest Snapshot/css.test.tsx.snap");
        not_generated_without_data("YAML/filenames/yarn.lock");
        not_generated_without_data("src/main.rs");
        not_generated_without_data("README.md");
    }

    #[test]
    fn samples_that_need_their_content() {
        let mut ran = 0;
        for (name, expected) in [
            ("JavaScript/jquery-1.6.1.min.js", true),
            ("INI/metrics.frm", true),
            ("JavaScript/namespace.js", true),
            ("Java/JFlexLexer.java", true),
            ("Java/GrammarKit.java", true),
            ("R/import.Rd", true),
            ("PostScript/lambda.pfa", true),
            ("Python/flask-view.py", false),
            ("JSON/GMS2_Project.yyp", true),
            ("JSON/2ea73365-b6f1-4bd1-a454-d57a67e50684.yy", true),
            ("JSON/VCT.yy", true),
            ("HTML/pages.html", true),
            ("Java/generated-jooq-table.java", true),
            ("Dart/point.dart", false),
            ("Dart/equals.dart", false),
            ("Dart/addressbook.pb.dart", true),
            ("Dart/addressbook.pbenum.dart", true),
            ("Dart/addressbook.pbjson.dart", true),
            ("Dart/equals.freezed.dart", true),
        ] {
            if sample_needs_data(name, expected) {
                ran += 1;
            }
        }
        if ran == 0 {
            eprintln!("Skipping sample cases: run `bash tests/pull-samples.sh` to fetch them.");
        }
    }

    #[test]
    fn empty_content() {
        not_generated("empty.frm", "");
        not_generated("empty.js", "");
        not_generated("empty.cs", "");
    }

    #[test]
    fn minified_and_source_mapped() {
        let long = "x".repeat(120);
        generated("app.min.js", &format!("{long}\n{long}"));
        generated("app.CSS", &long);
        not_generated("app.js", &format!("{long}\n\n\n"));
        not_generated("app.rs", &long);

        // Fixtures Generated/inline.js, Generated/linked.css, Generated/inline.css
        generated(
            "inline.js",
            "var a = 1;\n//# sourceMappingURL=data:application/json;base64,eyJ2\n",
        );
        generated(
            "linked.css",
            "a{b:c}\n/*# sourceMappingURL=linked.css.map */",
        );
        generated("inline.css", "a{b:c}\n/*@ sourceURL=inline.css */\n");
        generated("eval.js", "x();\n//@ sourceURL=foo.js");
        not_generated("app.js", "// sourceMappingURL=x\nvar a = 1;\nvar b = 2;\n");
    }

    #[test]
    fn source_maps_by_content() {
        // Fixtures Data/sourcemap.v3.map and Data/sourcemap.v1.map
        generated(
            "Data/sourcemap.v3.map",
            "{\"version\":3,\"file\":\"out.js\",\"sources\":[\"foo.js\"]}\n",
        );
        generated(
            "Data/sourcemap.v1.map",
            "/** Begin line maps. **/{ \"file\":\"out.js\", \"count\": 2 }\n[0,0]\n",
        );
        not_generated("Data/unknown.map", "{\"files\":[]}\n");
        not_generated_without_data("Data/sourcemap.v3.map");
    }

    #[test]
    fn compiled_coffeescript() {
        generated(
            "app.js",
            "// Generated by CoffeeScript 1.12.7\n(function() {\n",
        );
        generated(
            "app.js",
            "(function() {\n  var __slice = [].slice;\n\n}).call(this);\n",
        );
        generated(
            "app.js",
            "(function() {\n  var _i, _len, _ref;\n\n}).call(this);\n",
        );
        not_generated(
            "app.js",
            "(function() {\n  var _i, _len;\n\n}).call(this);\n",
        );
        not_generated(
            "app.coffee",
            "// Generated by CoffeeScript 1.12.7\n(function() {\n",
        );
    }

    #[test]
    fn generator_headers() {
        generated(
            "lib/parser.js",
            "/*\n * Generated by PEG.js 0.10.0.\n *\n * http://pegjs.org/\n */\n",
        );
        generated(
            "Doc.xml",
            "<?xml version=\"1.0\"?>\n<doc>\n    <assembly>\n<name>A</name>\n</doc>\n",
        );
        generated(
            "api/client.go",
            "// Code generated by protoc-gen-go. DO NOT EDIT.\npackage api\n",
        );
        not_generated("api/client.go", "// Code generated by protoc-gen-go.");
        generated(
            "api.proto",
            "// This file was autogenerated by go-to-protobuf. Do not edit it manually!\n\nsyntax = \"proto2\";\n",
        );
        generated(
            "foo_pb2.py",
            "# Generated by the protocol buffer compiler.  DO NOT EDIT!\n# source: foo.proto\n",
        );
        generated(
            "foo_pb.js",
            "// source: foo.proto\n/**\n * @fileoverview\n * @public\n */\n// GENERATED CODE -- DO NOT EDIT!\n",
        );
        generated(
            "foo.ts",
            "// Code generated by protoc-gen-ts_proto. DO NOT EDIT.\n// versions:\n\n/* eslint-disable */\nexport const x = 1;\n",
        );
        generated(
            "foo_twirp.rb",
            "# Code generated by protoc-gen-twirp_ruby 1.0.0, DO NOT EDIT.\nrequire 'twirp'\n",
        );
        generated(
            "gen/thrift.py",
            "#\n# Autogenerated by Thrift Compiler (0.9.3)\n#\n",
        );
        generated(
            "Native.h",
            "/* DO NOT EDIT THIS FILE - it is machine generated */\n#include <jni.h>\n/* Header */\n",
        );
        generated(
            "cassettes/get.yml",
            "---\nhttp_interactions:\n- request: {}\nrecorded_with: VCR 6.0.0\n",
        );
        generated("T.g", "// $ANTLR\n// generated by Xtest\nfoo\n");
        generated("ext.c", "/* Generated by Cython 0.29.21 */\n\n");
        generated("foo.mod", "PCBNEW-LibModule-V1  01/01/2020\n$INDEX\n");
        generated(
            "m.mod",
            "GFORTRAN module version '15' created from m.f90\n\n",
        );
        generated("Assets/x.meta", "fileFormatVersion: 2\nguid: 0\n");
        generated(
            "parser.rb",
            "#\n# DO NOT MODIFY!!!!\n# This file is automatically generated by Racc 1.4.15\n",
        );
        generated("Gram.g", "// $ANTLR\n// generated by Xtest\n\n");
        generated(
            "lexer.js",
            "/* parser generated by jison 0.4.18 */\nvar parser = {};\n",
        );
        generated(
            "lex.js",
            "/* generated by jison-lex 0.3.4 */\nvar lexer = {};\n",
        );
        generated(
            "svc.grpc.pb.h",
            "// Generated by the gRPC C++ plugin.\n// If you make any local change, they will be lost.\n",
        );
        // Fixture Generated/ca_pb2_grpc.py
        generated(
            "ca_pb2_grpc.py",
            "# Generated by the gRPC Python protocol compiler plugin. DO NOT EDIT!\n\"\"\"Client and server classes.\"\"\"\n",
        );
        generated(
            "lib/x.g.dart",
            "// GENERATED CODE - DO NOT MODIFY BY HAND\n\npart of 'x.dart';\n",
        );
        generated(
            "Project.dsp",
            "# Microsoft Developer Studio Project File\n# Microsoft Developer Studio Generated Build File, Format Version 6.00\n",
        );
        generated(
            "Tables.java",
            "/*\n * This file is generated by jOOQ.\n */\npackage db;\n",
        );
        generated(
            "sorbet/rbi/gems/foo.rbi",
            "# typed: true\n\n# DO NOT EDIT MANUALLY\n# This is an autogenerated file for types exported from the `foo` gem.\n# Please instead update this file by running `bin/tapioca gem foo`.\n",
        );
        generated("v.frm", "TYPE=VIEW\nquery=select 1\n");
    }

    #[test]
    fn perl_ppport_header() {
        // Fixture Generated/ppport.h: line 9 names Devel::PPPort
        let mut lines: Vec<&str> = vec!["/* comment */"; 8];
        lines.push("    Automatically created by Devel::PPPort running under perl 5.026002.");
        lines.extend(["", "", ""]);
        generated("ppport.h", &lines.join("\n"));
        not_generated("other.h", &lines.join("\n"));
    }

    #[test]
    fn postscript() {
        generated(
            "font.pfa",
            "%!PS-AdobeFont-1.0: Foo\ncurrentfile eexec\nabc\n",
        );
        generated(
            "fig.eps",
            "%!PS-Adobe-3.0 EPSF-3.0\n%%Creator: inkscape 0.92\n",
        );
        generated("fig.ps", "%!PS-Adobe-3.0\n%%Creator: dvips(k) 5.996\n");
        generated(
            "board.ps",
            "%!PS-Adobe-3.0\n%%Title: EAGLE Drawing /home/x.brd\n%%Creator: EAGLE\n",
        );
        not_generated("board.ps", "%!PS-Adobe-3.0\n%%Creator: EAGLE\n");
        not_generated("hand.ps", "%!PS-Adobe-3.0\n%%Creator: Jane\n");
        not_generated("hand.ps", "%!PS\n/foo { } def\n");
    }

    #[test]
    fn gamemaker_and_gimp() {
        generated("x.yy", "{\n  \"id\": 1,\n  \"x\": 2\n}\n");
        // Fixture Generated/options_main.inherited.yy
        generated(
            "options_main.inherited.yy",
            "1.0.0←ed6a955d|{\n    \"option_gameguid\": \"e429\"\n}←1225f6b0|{\n",
        );
        not_generated("x.yy", "%{\n#include <stdio.h>\n%}\n%%\n");
        // Fixtures C/image.c and C/image.h
        generated(
            "image.c",
            "/* GIMP RGB C-Source image dump (image.c) */\n\n",
        );
        generated(
            "image.h",
            "/*  GIMP header image file format (RGB): image.h  */\n\n",
        );
        not_generated("image.c", "/* GIMP plugin */\n");
    }

    #[test]
    fn haxe() {
        for path in [
            "main.js",
            "main.py",
            "main.lua",
            "Main.cpp",
            "Main.h",
            "Main.java",
            "Main.cs",
            "Main.php",
        ] {
            generated(path, "// Generated by Haxe 4.0.5\nfoo\n");
        }
        not_generated("main.hx", "// Generated by Haxe 4.0.5\nfoo\n");
    }

    /// Upstream's HTML fixtures, inline.
    #[test]
    fn html() {
        let page =
            |head: &str| format!("<!DOCTYPE html>\n<html>\n<head>\n{head}\n</head>\n</html>\n");
        generated(
            "attr-swapped.html",
            &page("<meta\ncontent = \"Org mode\"\nname = \"generator\" >"),
        );
        generated(
            "extra-attr.html",
            &page("<meta name=\"generator\" content=\"Org mode\" class=\"x\" />"),
        );
        generated(
            "extra-spaces.html",
            &page("<meta name = \"generator\"   content = \"Org mode\" />"),
        );
        generated(
            "grohtml.html",
            &page("<meta name=\"generator\" content=\"groff -Thtml, see www.gnu.org\">"),
        );
        generated(
            "grohtml.xhtml",
            &page("<meta name=\"generator\" content=\"groff -Txhtml, see www.gnu.org\"/>"),
        );
        generated(
            "makeinfo.html",
            &page("<meta name=\"Generator\" content=\"makeinfo\">"),
        );
        generated(
            "node78.html",
            &page("<META NAME=\"Generator\" CONTENT=\"LaTeX2HTML v2008\">"),
        );
        generated(
            "org-mode.html",
            &page("<meta name=\"generator\" content=\"Org mode\" />"),
        );
        generated(
            "quotes-double.html",
            &page("<meta name=\"generator\" content=\"texi2html\" />"),
        );
        generated(
            "quotes-none.html",
            &page("<meta name = generator   content = makeinfo />"),
        );
        generated(
            "quotes-single.html",
            &page("<meta name='generator' content='ronn/v0.7.3' />"),
        );
        generated(
            "uppercase.html",
            &page("<META   NAME= 'GENERATOR'\n\tCONTENT \n\t= \t 'ORG MODE'>"),
        );
        generated(
            "ronn.html",
            &page("<meta name='generator' value='Ronn/v0.7.3'>"),
        );
        not_generated(
            "unknown.html",
            &page("<meta name=\"generator\" content=\"Some sick tool nobody's using yet\" />"),
        );
        not_generated(
            "no-content.html",
            &page("<meta name=\"generator\" value=\"Some sick tool nobody's using yet\" />"),
        );
        not_generated("plain.html", &page("<meta charset=\"utf-8\">"));

        generated(
            "pkgdown.html",
            "<!-- Generated by pkgdown: do not edit by hand -->\n<html>\n",
        );
        generated(
            "auto.html",
            "<html>\n<head>\n<!-- This is an automatically generated file.  It will be overwritten. -->\n",
        );
        generated(
            "doxygen.html",
            "<html>\n<!-- Generated by Doxygen 1.8.13 -->\n</html>\n",
        );
        not_generated(
            "one-line.html",
            "<!-- Generated by pkgdown: do not edit by hand -->",
        );
    }

    #[test]
    fn generated_csharp_filenames() {
        for filename in [
            "TemporaryGeneratedFile_AssemblyInfo.cs",
            "temporarygeneratedfile_AssemblyInfo.CS",
            "AssemblyInfo.designer.cs",
            "AssemblyInfo.Designer.CS",
            "AssemblyInfo.generated.cs",
            "AssemblyInfo.GENERATED.CS",
            "AssemblyInfo.g.cs",
            "AssemblyInfo.G.CS",
            "AssemblyInfo.g.i.cs",
            "AssemblyInfo.G.I.CS",
        ] {
            generated_without_data(&format!("src/{filename}"));
        }
    }

    #[test]
    fn generated_csharp_comments() {
        let repeated = "// License\n".repeat(100) + "// <auto-generated>\nclass C {}";
        for content in [
            "// <auto-generated/>\nclass C {}",
            "// <autogenerated>\nclass C {}",
            "\n \t// License\n// <auto-generated>\r\nclass C {}",
            "/* License */\n/*\n * <autogenerated>\n */\nclass C {}",
            "/// <auto-generated>\nclass C {}",
            "/** <autogenerated> */\nclass C {}",
            "\u{FEFF}// <auto-generated>\nclass C {}",
            "#nullable enable\n// <auto-generated>\nclass C {}",
            &repeated,
            "/* <auto-generated",
        ] {
            generated("src/Code.cs", content);
            generated("src/Code.CS", content);
        }
    }

    #[test]
    fn non_generated_csharp() {
        for content in [
            "",
            "class C {}",
            "// <Auto-Generated>\nclass C {}",
            "// auto-generated\nclass C {}",
            "class C {}\n// <auto-generated>",
            "/* License */ class C {} // <autogenerated>",
            "class C { string s = \"<auto-generated>\"; }",
            "[System.CodeDom.Compiler.GeneratedCode(\"tool\", \"1\")] class C {}",
            "#region <auto-generated>\nclass C {}",
            "#if false\n// <auto-generated>\n#endif\nclass C {}",
            "# if DEBUG\n/* <autogenerated> */\n#endif\nclass C {}",
        ] {
            not_generated("src/Code.cs", content);
        }
        for filename in [
            "src/Code.generated.csx",
            "src/Code.g.i.cs.txt",
            "src/NotTemporaryGeneratedFile_Code.cs",
            "src/TemporaryGeneratedFile_/Code.cs",
            "src/Code.generated.cs/Code.cs",
            "src/Codegenerated.cs",
            "src/Code.gi.cs",
        ] {
            not_generated(filename, "");
        }
        not_generated("src/Code.js", "// <auto-generated>\nclass C {}");
    }

    #[test]
    fn generated_vb_filenames() {
        for filename in [
            "TemporaryGeneratedFile_AssemblyInfo.vb",
            "temporarygeneratedfile_AssemblyInfo.VB",
            "AssemblyInfo.designer.vb",
            "AssemblyInfo.Designer.VB",
            "AssemblyInfo.generated.vb",
            "AssemblyInfo.GENERATED.VB",
            "AssemblyInfo.g.vb",
            "AssemblyInfo.G.VB",
            "AssemblyInfo.g.i.vb",
            "AssemblyInfo.G.I.VB",
        ] {
            generated_without_data(&format!("src/{filename}"));
        }
    }

    #[test]
    fn generated_vb_comments() {
        let repeated = "' License\n".repeat(100) + "' <auto-generated>\nClass C\nEnd Class";
        for content in [
            "' <auto-generated/>\nClass C\nEnd Class",
            "' <autogenerated>\nClass C\nEnd Class",
            "\n \t' License\n' <auto-generated>\r\nClass C\nEnd Class",
            "''' <auto-generated>\nClass C\nEnd Class",
            "REM <auto-generated>\nClass C\nEnd Class",
            "rem <autogenerated>\nClass C\nEnd Class",
            "ReM\t<auto-generated>\nClass C\nEnd Class",
            "\u{FEFF}' <auto-generated>\nClass C\nEnd Class",
            "#Region \"Code\"\n' <auto-generated>\nClass C\nEnd Class",
            &repeated,
        ] {
            generated("src/Code.vb", content);
            generated("src/Code.VB", content);
        }
    }

    #[test]
    fn non_generated_vb() {
        for content in [
            "",
            "Class C\nEnd Class",
            "' <Auto-Generated>\nClass C\nEnd Class",
            "' auto-generated\nClass C\nEnd Class",
            "Class C\nEnd Class\n' <auto-generated>",
            "Dim s As String = \"<auto-generated>\"",
            "Remember = \"<auto-generated>\"",
            "<System.CodeDom.Compiler.GeneratedCode(\"tool\", \"1\")> Class C\nEnd Class",
            "#Region \"<auto-generated>\"\nClass C\nEnd Class",
            "#If False Then\n' <auto-generated>\n#End If\nClass C\nEnd Class",
            "# If DEBUG Then\nREM <autogenerated>\n#End If\nClass C\nEnd Class",
            "// <auto-generated>\nClass C\nEnd Class",
            "/* <auto-generated> */\nClass C\nEnd Class",
        ] {
            not_generated("src/Code.vb", content);
        }
        for filename in [
            "src/Code.generated.vbx",
            "src/Code.g.i.vb.txt",
            "src/NotTemporaryGeneratedFile_Code.vb",
            "src/TemporaryGeneratedFile_/Code.vb",
            "src/Code.generated.vb/Code.vb",
            "src/Codegenerated.vb",
            "src/Code.gi.vb",
        ] {
            not_generated(filename, "");
        }
        not_generated("src/Code.cs", "' <auto-generated>\nclass C {}");
        not_generated("src/Code.cs", "REM <auto-generated>\nclass C {}");
    }
}
