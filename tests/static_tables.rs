//! The static tables build.rs generates must answer exactly as the definitions they come from.
//! Each test checks a lookup against a reference computed from the public `definitions`
//! maps, which are built from the same YAML.

use linguist::definitions::{LANGUAGES, VENDOR};
use linguist::{
    detect_language_by_extension, detect_language_by_filename, detect_language_by_modeline,
    detect_language_by_shebang, is_vendored,
};
use std::collections::BTreeSet;
use std::path::Path;

fn names(langs: Vec<linguist::DetectedLanguage>) -> BTreeSet<String> {
    langs
        .into_iter()
        .map(|lang| lang.name.to_string())
        .collect()
}

#[test]
fn extension_index_matches_languages() {
    let extensions: BTreeSet<&String> = LANGUAGES
        .values()
        .flat_map(|l| l.extensions.iter().flatten())
        .collect();
    assert!(extensions.len() > 1000);
    for extension in extensions {
        let expected: BTreeSet<String> = LANGUAGES
            .iter()
            .filter(|(_, l)| {
                l.extensions
                    .iter()
                    .flatten()
                    .any(|e| e.to_lowercase() == extension.to_lowercase())
            })
            .map(|(name, _)| name.clone())
            .collect();
        let detected = names(detect_language_by_extension(format!("file{extension}")).unwrap());
        assert_eq!(detected, expected, "extension {extension}");
    }
}

#[test]
fn filename_index_matches_languages() {
    let filenames: BTreeSet<&String> = LANGUAGES
        .values()
        .flat_map(|l| l.filenames.iter().flatten())
        .collect();
    assert!(filenames.len() > 100);
    for filename in filenames {
        let expected: BTreeSet<String> = LANGUAGES
            .iter()
            .filter(|(_, l)| l.filenames.iter().flatten().any(|f| f == filename))
            .map(|(name, _)| name.clone())
            .collect();
        let detected = names(detect_language_by_filename(Path::new("dir").join(filename)).unwrap());
        assert_eq!(detected, expected, "filename {filename}");
    }
}

#[test]
fn interpreter_index_matches_languages() {
    let interpreters: BTreeSet<&String> = LANGUAGES
        .values()
        .flat_map(|l| l.interpreters.iter().flatten())
        .collect();
    assert!(interpreters.len() > 100);
    for interpreter in interpreters {
        // The shebang parser strips one `.N` version suffix, so such names never reach the
        // index; every other interpreter must resolve to exactly its languages
        if interpreter.contains('.') {
            continue;
        }
        let expected: BTreeSet<String> = LANGUAGES
            .iter()
            .filter(|(_, l)| l.interpreters.iter().flatten().any(|i| i == interpreter))
            .map(|(name, _)| name.clone())
            .collect();
        let shebang = format!("#!/usr/bin/env {interpreter}\n");
        let detected = names(detect_language_by_shebang(&shebang).unwrap());
        assert_eq!(detected, expected, "interpreter {interpreter}");
    }
}

#[test]
fn alias_index_matches_languages() {
    let mut checked = 0;
    for (name, language) in LANGUAGES.iter() {
        let default_alias = name.to_lowercase().replace(char::is_whitespace, "-");
        let aliases = std::iter::once(default_alias)
            .chain(language.aliases.iter().flatten().map(|a| a.to_lowercase()));
        for alias in aliases {
            // An Emacs modeline names any alias without `:`, `;` or whitespace
            if alias.contains([':', ';', ',']) || alias.contains(char::is_whitespace) {
                continue;
            }
            let detected =
                names(detect_language_by_modeline(&format!("# -*- mode: {alias} -*-\n")).unwrap());
            assert_eq!(detected, BTreeSet::from([name.clone()]), "alias {alias}");
            checked += 1;
        }
    }
    assert!(checked > 1000);
}

#[test]
fn detected_definitions_match_languages() {
    for lang in detect_language_by_extension("x.h").unwrap() {
        let expected = &LANGUAGES[lang.name];
        assert_eq!(lang.definition.language_id, expected.language_id);
        assert_eq!(lang.definition.extensions, expected.extensions);
        assert_eq!(lang.definition.aliases, expected.aliases);
        assert_eq!(lang.definition.color, expected.color);
        assert_eq!(lang.definition.tm_scope, expected.tm_scope);
    }
}

/// `is_vendored` skips a pattern without compiling it when the path lacks every literal the
/// pattern needs. It must agree with running every vendor.yml pattern, on upstream's
/// vendored test paths (test/test_file_blob.rb) and on the samples' own paths.
#[test]
fn vendor_prefilter_agrees_with_every_pattern() {
    let patterns: Vec<fancy_regex::Regex> = VENDOR
        .iter()
        .map(|p| fancy_regex::Regex::new(p).unwrap())
        .collect();
    let reference = |path: &str| patterns.iter().any(|regex| regex.is_match(path).unwrap());

    let mut paths: Vec<String> = UPSTREAM_VENDOR_TEST_PATHS
        .iter()
        .map(|p| p.to_string())
        .collect();
    let samples = Path::new("tests/samples");
    if let Ok(languages) = std::fs::read_dir(samples) {
        for language in languages.flatten() {
            for entry in std::fs::read_dir(language.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                if let Ok(relative) = entry.path().strip_prefix(samples) {
                    paths.push(relative.to_string_lossy().into_owned());
                }
            }
        }
    }

    let mut vendored = 0;
    for path in &paths {
        let expected = reference(path);
        vendored += usize::from(expected);
        assert_eq!(is_vendored(path).unwrap(), expected, "{path}");
    }
    assert!(vendored > 100, "the corpus should exercise many patterns");
}

const UPSTREAM_VENDOR_TEST_PATHS: &[&str] = &[
    ".DS_Store",
    ".github/CODEOWNERS",
    ".github/workflows/test.yml",
    ".gitignore",
    ".google_apis/bar.jar",
    ".indent.pro",
    ".mvn/wrapper/maven-wrapper.properties",
    ".obsidian/app.json",
    ".obsidian/plugins/templater-obsidian/main.js",
    ".osx",
    ".teamcity/Project_Name_CI/Project.kt",
    ".teamcity/Project_Name_CI/patches/projects/3b71d400-c5d6-4628-8164-c50b1254cf1d.kts",
    ".teamcity/Project_Name_CI/settings.kts",
    ".vscode/settings.json",
    "Crashlytics.framework/Crashlytics.h",
    "Data/README",
    "External/imgui/imgui.h",
    "Fabric.framework/Fabric.h",
    "Go/testdata/foo.yml",
    "Godeps/Godeps.json",
    "Godeps/_workspace/src/github.com/kr/s3/sign.go",
    "Jenkinsfile",
    "Scripts/MicrosoftAjax.debug.js",
    "Scripts/MicrosoftAjax.js",
    "Scripts/MicrosoftMvcAjax.debug.js",
    "Scripts/MicrosoftMvcAjax.js",
    "Scripts/MicrosoftMvcValidation.debug.js",
    "Scripts/MicrosoftMvcValidation.js",
    "Scripts/html5shiv.js",
    "Scripts/html5shiv.min.js",
    "Scripts/jquery-1.7-vsdoc.js",
    "Scripts/jquery.unobtrusive-ajax.js",
    "Scripts/jquery.unobtrusive-ajax.min.js",
    "Scripts/jquery.validate.js",
    "Scripts/jquery.validate.min.js",
    "Scripts/jquery.validate.unobtrusive.js",
    "Scripts/jquery.validate.unobtrusive.min.js",
    "Test/fixtures/random.rkt",
    "Vagrantfile",
    "Vendor/my_great_file.h",
    "ace-builds/src/ace.js",
    "activator",
    "activator.bat",
    "another-dir/.DS_Store",
    "app/bower_components/custom/custom.js",
    "assets/css/fontello-codes-ie7.css",
    "assets/css/fontello-codes.css",
    "assets/css/fontello-embedded.css",
    "assets/css/fontello-ie7.css",
    "assets/css/fontello.css",
    "bootstrap-1.4/misc/other/reset.css",
    "bootstrap.10.4/misc/other/reset.css",
    "bootstrap/misc/other/reset.css",
    "bower_components/custom/custom.js",
    "codemirror/5.0/mode/blah.js",
    "codemirror/mode/blah.js",
    "cordova-2.1.0.js",
    "cordova-2.1.0.min.js",
    "cordova.js",
    "cordova.min.js",
    "debian/cron.d",
    "dependencies/windows/headers/GL/glext.h",
    "deps/http_parser/http_parser.c",
    "deps/v8/src/v8.h",
    "docs/_build/asset.doc",
    "docs/theme/file.css",
    "env/foo.py",
    "ext/extconf.rb",
    "extern/util/__init__.py",
    "external/jquery.min.js",
    "externals/fmt/CMakeLists.txt",
    "fabfile.py",
    "fileupload-9.0.0/jquery.fileupload-process.js",
    "fontello-codes-ie7.css",
    "fontello-codes.css",
    "fontello-embedded.css",
    "fontello-ie7.css",
    "fontello.css",
    "foo-min.css",
    "foo-min.js",
    "foo.min.css",
    "foo.min.js",
    "foo.min.txt",
    "foo/.google_apis/bar.jar",
    "foomin.css",
    "foundation.abide.js",
    "foundation.js",
    "foundation.min.js",
    "gradle/wrapper/gradle-wrapper.properties",
    "gradlew",
    "gradlew.bat",
    "jquery.js",
    "leaflet-plugins/Leaflet.Coordinates-0.5.0.src.js",
    "leaflet-plugins/leaflet.draw-src.js",
    "leaflet-plugins/leaflet.spin.js",
    "mvnw",
    "mvnw.cmd",
    "myapp/My Images.xcassets/some/stuff.imageset/Contents.json",
    "myapp/My Template.xctemplate/___FILEBASENAME___.h",
    "myapp/MyData.json",
    "node_modules/coffee-script/lib/coffee-script.js",
    "octicons.css",
    "packages/Modernizr.2.0.6/Content/Scripts/modernizr-2.0.6-development-only.js",
    "proguard-rules.pro",
    "proguard.pro",
    "public/javascripts/MochiKit.js",
    "public/javascripts/angular.js",
    "public/javascripts/angular.min.js",
    "public/javascripts/application.js",
    "public/javascripts/ckeditor.js",
    "public/javascripts/controls.js",
    "public/javascripts/d3.v3.js",
    "public/javascripts/d3.v3.min.js",
    "public/javascripts/dojo.js",
    "public/javascripts/dragdrop.js",
    "public/javascripts/effects.js",
    "public/javascripts/jquery-1.10.1.js",
    "public/javascripts/jquery-1.10.1.min.js",
    "public/javascripts/jquery-1.5.2.js",
    "public/javascripts/jquery-1.6.1.js",
    "public/javascripts/jquery-1.6.1.min.js",
    "public/javascripts/jquery-1.7.js",
    "public/javascripts/jquery-1.7.min.js",
    "public/javascripts/jquery.github.menu.js",
    "public/javascripts/jquery.js",
    "public/javascripts/jquery.min.js",
    "public/javascripts/modernizr-2.7.1.js",
    "public/javascripts/modernizr.custom.01009.js",
    "public/javascripts/mootools-core-1.3.2-full-compat-yc.js",
    "public/javascripts/mootools-core-1.3.2-full-compat.js",
    "public/javascripts/prototype.js",
    "public/javascripts/tiny_mce.js",
    "public/javascripts/tiny_mce_popup.js",
    "public/javascripts/tiny_mce_src.js",
    "public/javascripts/yahoo-dom-event.js",
    "public/javascripts/yahoo-min.js",
    "public/javascripts/yuiloader-dom-event.js",
    "public/octicons.min.css",
    "public/octicons/sprockets-octicons.scss",
    "puphpet/file.pp",
    "rebar",
    "some/asset/path/font-awesome.css",
    "some/asset/path/font-awesome.min.css",
    "some/asset/path/normalize.css",
    "some/path/.gitattributes",
    "some/vendored/path/Chart.js",
    "some/vendored/path/chart.js",
    "special/path/.gitmodules",
    "src/bootstrap-1.4.js",
    "src/bootstrap-5.4.1-beta-dist/css/bootstrap.rtl.css",
    "src/bootstrap-5.4.1-beta-dist/js/bootstrap.bundle.js",
    "src/bootstrap-5.4.1-beta-dist/js/bootstrap.esm.js",
    "src/bootstrap-5.4.1-beta-dist/js/bundle.js",
    "src/bootstrap-custom.js",
    "src/bootstraps/settings.js",
    "static/project/ace-builds/src/ace.js",
    "subproject/.mvn/wrapper/maven-wrapper.properties",
    "subproject/activator",
    "subproject/activator.bat",
    "subproject/gradle/wrapper/gradle-wrapper.properties",
    "subproject/gradlew",
    "subproject/gradlew.bat",
    "subproject/mvnw",
    "subproject/mvnw.cmd",
    "test/fixtures/random.rkt",
    "testing.vscode-testing",
    "tests/fixtures/random.rkt",
    "themes/ui-lightness/jquery-ui-1.8.22.custom.css",
    "themes/ui-lightness/jquery-ui.css",
    "themes/ui-lightness/jquery.ui.accordion.css",
    "thirdparty/lib/main.c",
    "ui/i18n/jquery-ui-i18n.js",
    "ui/i18n/jquery.ui.datepicker-ar.js",
    "ui/jquery-ui-1.8.22.custom.js",
    "ui/jquery-ui-1.8.22.custom.min.js",
    "ui/jquery-ui-1.8.22.js",
    "ui/jquery-ui-1.8.js",
    "ui/jquery-ui.min.js",
    "ui/jquery.effects.blind.js",
    "ui/jquery.ui.accordion.js",
    "ui/minified/jquery.effects.blind.min.js",
    "ui/minified/jquery.ui.accordion.min.js",
    "vendor/assets/bower_components/custom/custom.js",
    "vendor/plugins/will_paginate/lib/will_paginate.rb",
    "waf",
    "web-app/fancybox/jquery.fancybox.js",
    "web-app/fuelux/js/fuelux.js",
    "web-app/jquery-gantt/js/jquery.fn.gantt.js",
    "web-app/slickgrid/controls/slick.columnpicker.js",
    "xvba_modules/excel-types/err.d.vb",
];
