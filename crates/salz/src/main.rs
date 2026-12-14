use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

/// A fast linter for SaltStack state files.
#[derive(Debug, Parser)]
#[command(name = "salz", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Lint SaltStack state and Jinja files.
    Check(CheckArgs),
    /// Show documentation for a rule, or for all rules.
    Rule(RuleArgs),
    /// List all tags and the rules carrying them.
    Tag,
}

#[derive(Debug, Args)]
struct CheckArgs {
    /// Files, directories or glob patterns to lint; `-` reads from stdin.
    paths: Vec<String>,
}

#[derive(Debug, Args)]
struct RuleArgs {
    /// Rule ID, e.g. 206.
    id: Option<String>,
    /// Show all rules.
    #[arg(long, conflicts_with = "id")]
    all: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Check(_) | Command::Rule(_) | Command::Tag => ExitCode::SUCCESS,
    }
}
