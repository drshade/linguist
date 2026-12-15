use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_linguist"))
}

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("linguist-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn run(&self, args: &[&str]) -> String {
        let output = cli().current_dir(&self.0).args(args).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn normal_and_explained_detection_share_precedence() {
    let dir = Fixture::new("trace");
    fs::write(dir.0.join("script.rb"), "#!/usr/bin/env python3\n").unwrap();
    fs::write(dir.0.join("main.rs"), "fn main() {}\n").unwrap();
    assert_eq!(dir.run(&["script.rb"]), "Python\n");
    assert_eq!(
        dir.run(&["main.rs", "script.rb"]),
        "main.rs\tRust\nscript.rb\tPython\n"
    );
    let trace = dir.run(&["--explain", "script.rb"]);
    assert!(trace.contains("Shebang") && trace.contains("Result"));
    assert!(!trace.contains("Ruby"));
    let trace: Value = serde_json::from_str(&dir.run(&["--json", "--explain", "main.rs"])).unwrap();
    assert_eq!(trace[0]["languages"], serde_json::json!(["Rust"]));
    assert_eq!(trace[0]["steps"][0]["strategy"], "Extension");
    assert_eq!(trace[0]["steps"][1]["strategy"], "Heuristics");
    assert!(dir.run(&["-e", "script.rb"]).contains("Ruby"));
}

#[test]
fn scan_counts_bytes_once_and_filters_repository_noise() {
    let dir = Fixture::new("scan");
    fs::create_dir(dir.0.join("node_modules")).unwrap();
    fs::create_dir(dir.0.join(".git")).unwrap();
    for file in [
        "node_modules/vendor.py",
        ".git/internal.py",
        "ignored.py",
        "source.py",
    ] {
        fs::write(dir.0.join(file), "pass").unwrap();
    }
    fs::write(dir.0.join(".gitignore"), "ignored.py\n").unwrap();
    fs::write(dir.0.join("binary.py"), b"\0foo").unwrap();
    fs::write(dir.0.join("empty.js"), "").unwrap();
    let rows: Value = serde_json::from_str(&dir.run(&["--json", "."])).unwrap();
    let python = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["language"] == "Python")
        .unwrap();
    assert_eq!(python["files"], 1);
    assert_eq!(python["bytes"], 4);
    assert_eq!(python["share"], 100.0);
    assert!(dir.run(&["."]).contains("100.0%"));
    assert_eq!(dir.run(&["binary.py"]), "Binary\n");
    assert!(!dir.run(&["--files", "."]).contains("vendor.py"));
    let files = dir.run(&["--files", "--include-vendored", "."]);
    assert!(files.contains("vendor.py"));
    assert!(!files.contains("ignored.py") && !files.contains("binary.py"));
}

#[test]
fn stdin_keeps_spaces_and_reports_partial_failure() {
    let dir = Fixture::new("stdin");
    fs::write(dir.0.join("my file.py"), "pass").unwrap();
    let mut child = cli()
        .current_dir(&dir.0)
        .arg("--stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"missing.rs\nmy file.py\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing.rs"));
    assert_eq!(output.stdout, b"my file.py\tPython\n");
}
