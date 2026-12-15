//! `GitAttributes` against `git check-attr` on the same `.gitattributes` files.
//!
//! The files exercise basename and anchored patterns, `**`, character classes, a quoted
//! pattern, `-attr`, `!attr` and `attr=value` states, directory-only patterns, precedence
//! between a root and nested files, and a macro (allowed in the root file, rejected in a
//! nested one). The test skips when `git` isn't installed.

use linguist::{GitAttributes, LinguistAttributes};
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = "\
[attr]thirdparty linguist-vendored linguist-detectable=false
*.inc linguist-language=PHP
*.min.js linguist-generated
/build/** linguist-generated
docs/*.md linguist-documentation
**/vendor/** thirdparty
src/**/gen/*.rs linguist-generated=true
*.[ch]pp linguist-language=C++
file[0-9].txt linguist-detectable
\"with space.txt\" linguist-language=Text
*.txt -linguist-detectable
keep.txt !linguist-detectable
lib/?/x.js linguist-vendored=false
dir/ linguist-vendored
*.proto linguist-language=Protocol-Buffer
";

const WEB: &str = "\
*.inc linguist-language=HTML
/local.js linguist-vendored
[attr]ignored linguist-generated
*.ign ignored
*.min.js -linguist-generated
";

const SRC_A: &str = "\
** linguist-documentation=false
*.rs !linguist-generated
";

/// Attributes files in git's order of precedence, lowest first.
const FILES: &[(&str, &str)] = &[("", ROOT), ("src/a", SRC_A), ("web", WEB)];

const PATHS: &[&str] = &[
    "a.inc",
    "web/a.inc",
    "web/x/a.inc",
    "app.min.js",
    "web/app.min.js",
    "build/x/y.js",
    "x/build/y.js",
    "docs/a.md",
    "docs/sub/a.md",
    "x/docs/a.md",
    "vendor/lib.c",
    "a/b/vendor/c/d.js",
    "src/x/gen/a.rs",
    "src/gen/a.rs",
    "src/a/gen/b.rs",
    "src/a/b/c.py",
    "foo.cpp",
    "foo.hpp",
    "foo.cxx",
    "file1.txt",
    "fileA.txt",
    "with space.txt",
    "keep.txt",
    "other.txt",
    "lib/q/x.js",
    "lib/qq/x.js",
    "dir/a.js",
    "dir",
    "web/local.js",
    "web/sub/local.js",
    "web/a.ign",
    "api.proto",
];

const ATTRIBUTES: [&str; 5] = [
    "linguist-language",
    "linguist-vendored",
    "linguist-generated",
    "linguist-documentation",
    "linguist-detectable",
];

/// A scratch repository, removed on drop.
struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(repo: &Path) -> Command {
    let mut command = Command::new("git");
    // Only the repository's own `.gitattributes` files: no system, global or XDG config.
    command
        .current_dir(repo)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", repo.join(".git/empty-config"))
        .env("XDG_CONFIG_HOME", repo.join(".git/xdg"))
        .env("HOME", repo.join(".git/home"));
    command
}

/// Upstream's `boolean_attribute` applied to `git check-attr`'s output.
fn boolean(value: &str) -> Option<bool> {
    match value {
        "unspecified" => None,
        "set" => Some(true),
        "unset" => Some(false),
        value => Some(value != "false"),
    }
}

#[test]
fn matches_git_check_attr() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("git is not installed; skipping");
        return;
    }
    let repo = Repo(std::env::temp_dir().join(format!(
        "linguist-check-attr-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )));
    std::fs::create_dir_all(&repo.0).unwrap();
    assert!(
        git(&repo.0)
            .args(["init", "-q", "."])
            .status()
            .unwrap()
            .success()
    );
    std::fs::write(repo.0.join(".git/empty-config"), "").unwrap();

    let mut attributes = GitAttributes::new();
    for (dir, text) in FILES {
        std::fs::create_dir_all(repo.0.join(dir)).unwrap();
        std::fs::write(repo.0.join(dir).join(".gitattributes"), text).unwrap();
        attributes.add(text, dir);
    }

    let output = git(&repo.0)
        .arg("check-attr")
        .args(ATTRIBUTES)
        .arg("--")
        .args(PATHS)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();

    let mut expected: Vec<(String, LinguistAttributes)> = PATHS
        .iter()
        .map(|path| (path.to_string(), LinguistAttributes::default()))
        .collect();
    for line in stdout.lines() {
        // `path: attribute: value`; the path itself may contain spaces.
        let mut parts = line.rsplitn(3, ": ");
        let (value, attribute, path) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        let attrs = &mut expected.iter_mut().find(|(p, _)| p == path).unwrap().1;
        match attribute {
            "linguist-language" => {
                attrs.language =
                    (!matches!(value, "unspecified" | "set" | "unset")).then(|| value.to_string())
            }
            "linguist-vendored" => attrs.vendored = boolean(value),
            "linguist-generated" => attrs.generated = boolean(value),
            "linguist-documentation" => attrs.documentation = boolean(value),
            "linguist-detectable" => attrs.detectable = boolean(value),
            other => panic!("unexpected attribute {other}"),
        }
    }

    let specified = expected
        .iter()
        .filter(|(_, attrs)| *attrs != LinguistAttributes::default())
        .count();
    assert!(specified >= 20, "only {specified} paths have attributes");
    for (path, want) in expected {
        assert_eq!(attributes.for_path(&path).unwrap(), want, "{path}");
    }
}
