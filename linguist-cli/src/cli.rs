use clap::Parser;
use std::path::PathBuf;

/// Identify files or summarize a directory by language and byte count.
#[derive(Parser)]
#[command(name = "linguist", version)]
pub struct Cli {
    /// Files or directories to inspect
    #[arg(
        value_name = "PATH",
        required_unless_present = "stdin",
        conflicts_with = "stdin"
    )]
    pub paths: Vec<PathBuf>,

    /// Read one path per line from standard input
    #[arg(long)]
    pub stdin: bool,

    /// Show individual files instead of directory totals
    #[arg(long)]
    pub files: bool,

    /// Include vendored paths when scanning directories
    #[arg(long)]
    pub include_vendored: bool,

    /// Write a JSON array
    #[arg(long)]
    pub json: bool,

    /// Show the matches leading to each result
    #[arg(long, conflicts_with_all = ["by_extension", "by_filename", "by_content", "all"])]
    pub explain: bool,

    /// Show raw extension matches
    #[arg(short = 'e', long)]
    pub by_extension: bool,

    /// Show raw filename matches
    #[arg(short = 'f', long)]
    pub by_filename: bool,

    /// Show raw modeline, shebang and heuristic matches
    #[arg(short = 'c', long)]
    pub by_content: bool,

    /// Show all strategies independently
    #[arg(short = 'a', long)]
    pub all: bool,
}

impl Cli {
    pub fn raw(&self) -> bool {
        self.by_extension || self.by_filename || self.by_content || self.all
    }
}
