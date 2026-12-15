mod cli;
mod output;

use clap::Parser;
use cli::Cli;
use ignore::WalkBuilder;
use linguist::{
    DetectedLanguage, Strategy, detect_language, detect_language_by_extension,
    detect_language_by_filename, detect_language_by_modeline, detect_language_by_shebang,
    detect_language_with_trace, disambiguate, is_binary, is_vendored,
};
use output::{FileResult, Report, Step};
use std::fs::File;
use std::io::{self, BufRead, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Error = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let mut args = Cli::parse();
    let mut paths = std::mem::take(&mut args.paths);
    if args.stdin {
        for line in io::stdin().lock().lines() {
            match line {
                Ok(line) if !line.is_empty() => paths.push(PathBuf::from(line)),
                Ok(_) => {}
                Err(error) => {
                    eprintln!("stdin: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }

    let directory = paths.iter().any(|path| path.is_dir());
    let summary = directory && !args.files && !args.explain && !args.raw();
    let mut report = Report::new(summary);
    let mut failed = false;
    for path in &paths {
        if path.is_dir() {
            let walker = WalkBuilder::new(path)
                .hidden(false)
                .require_git(false)
                .sort_by_file_path(Path::cmp)
                .filter_entry(|entry| entry.file_name() != ".git")
                .build();
            for entry in walker {
                match entry {
                    Ok(entry) if entry.file_type().is_some_and(|kind| kind.is_file()) => {
                        failed |= !process(entry.path(), Some(path), &args, &mut report);
                    }
                    Ok(_) => {}
                    Err(error) => {
                        eprintln!("{error}");
                        failed = true;
                    }
                }
            }
        } else {
            failed |= !process(path, None, &args, &mut report);
        }
    }
    let show_path = directory || paths.len() != 1 || args.stdin || args.files;
    if let Err(error) = report.write(io::stdout().lock(), &args, show_path)
        && error.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn process(path: &Path, root: Option<&Path>, args: &Cli, report: &mut Report) -> bool {
    match inspect(path, root, args) {
        Ok(Some(file)) => report.add(file),
        Ok(None) => {}
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            return false;
        }
    }
    true
}

fn inspect(path: &Path, root: Option<&Path>, args: &Cli) -> Result<Option<FileResult>, Error> {
    if let Some(root) = root
        && !args.include_vendored
    {
        let relative = path.strip_prefix(root)?;
        let name = relative.to_str().ok_or("path is not valid UTF-8")?;
        if is_vendored(name.replace(std::path::MAIN_SEPARATOR, "/"))? {
            return Ok(None);
        }
    }

    let mut bytes = Vec::new();
    if !args.raw() || args.by_content || args.all {
        if !path.metadata()?.is_file() {
            return Err("expected a regular file".into());
        }
        let mut file = File::open(path)?;
        // Read only the prefix for binary files.
        file.by_ref()
            .take(linguist::BINARY_SCAN_LENGTH as u64)
            .read_to_end(&mut bytes)?;
        if is_binary(&bytes) {
            if root.is_some() {
                return Ok(None);
            }
            return Ok(Some(FileResult::binary(path, file.metadata()?.len())));
        }
        file.read_to_end(&mut bytes)?;
    }
    let content = std::str::from_utf8(&bytes).ok();
    let mut steps = Vec::new();
    let languages = if args.raw() {
        raw_matches(path, content, args, &mut steps)?
    } else if args.explain {
        detect_language_with_trace(path, content, |strategy, matches| {
            if !matches.is_empty() {
                steps.push(Step::new(strategy, matches));
            }
        })?
    } else {
        detect_language(path, content)?
    };
    Ok(Some(FileResult::new(
        path,
        bytes.len() as u64,
        &languages,
        steps,
    )))
}

fn raw_matches(
    path: &Path,
    content: Option<&str>,
    args: &Cli,
    steps: &mut Vec<Step>,
) -> linguist::Result<Vec<DetectedLanguage>> {
    let mut results = Vec::new();
    let mut collect = |strategy, matches: Vec<DetectedLanguage>| {
        if !matches.is_empty() {
            steps.push(Step::new(strategy, &matches));
        }
        for found in matches {
            if !results
                .iter()
                .any(|item: &DetectedLanguage| item.name == found.name)
            {
                results.push(found);
            }
        }
    };
    if args.all || args.by_extension {
        collect(Strategy::Extension, detect_language_by_extension(path)?);
    }
    if args.all || args.by_filename {
        collect(Strategy::Filename, detect_language_by_filename(path)?);
    }
    if (args.all || args.by_content)
        && let Some(text) = content
    {
        collect(Strategy::Modeline, detect_language_by_modeline(text)?);
        collect(Strategy::Shebang, detect_language_by_shebang(text)?);
        collect(Strategy::Heuristics, disambiguate(path, text)?);
    }
    Ok(results)
}
