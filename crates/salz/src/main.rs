mod output;

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use salz_workspace::{ConfigError, Overrides, Resolver, Settings, discover_config, load_config};

use crate::output::Reported;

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
    /// Only run these rules (IDs or tags, comma-separated); replaces the configured selection.
    #[arg(long, short = 't', value_delimiter = ',')]
    select: Option<Vec<String>>,
    /// Skip these rules (IDs or tags, comma-separated); adds to the configuration.
    #[arg(long, short = 'x', value_delimiter = ',')]
    ignore: Vec<String>,
    /// Skip files matching these gitignore-style patterns; adds to the configuration.
    #[arg(long, value_delimiter = ',')]
    exclude: Vec<String>,
    /// Use this configuration file (salz.toml or .salt-lint) instead of searching for one.
    #[arg(long, conflicts_with = "isolated")]
    config: Option<PathBuf>,
    /// Ignore all configuration files.
    #[arg(long)]
    isolated: bool,
    /// Output format.
    #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
    output_format: OutputFormat,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
}

#[derive(Debug, Args)]
struct RuleArgs {
    /// Rule ID, e.g. 206.
    id: Option<String>,
    /// Show all rules.
    #[arg(long, conflicts_with = "id")]
    all: bool,
}

/// Exit status: no findings.
const EXIT_CLEAN: u8 = 0;
/// Exit status: findings.
const EXIT_FINDINGS: u8 = 1;
/// Exit status: configuration, usage or I/O error.
const EXIT_ERROR: u8 = 2;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Check(args) => ExitCode::from(check(&args)),
        Command::Rule(_) | Command::Tag => ExitCode::SUCCESS,
    }
}

/// The settings for this run: `--isolated`, `--config`, or the discovered file.
fn load_settings(args: &CheckArgs) -> Result<Settings, ConfigError> {
    let path = if args.isolated {
        None
    } else if let Some(path) = &args.config {
        Some(path.clone())
    } else {
        let cwd = std::env::current_dir().map_err(|source| ConfigError::Io {
            path: PathBuf::from("."),
            source,
        })?;
        let (found, warnings) = discover_config(&cwd);
        print_warnings(&warnings);
        found
    };
    match path {
        Some(path) => {
            let (settings, warnings) = load_config(&path)?;
            print_warnings(&warnings);
            Ok(settings)
        }
        None => Ok(Settings::default()),
    }
}

fn print_warnings(warnings: &[String]) {
    for w in warnings {
        eprintln!("warning: {w}");
    }
}

fn check(args: &CheckArgs) -> u8 {
    let overrides = Overrides {
        select: args.select.clone(),
        ignore: args.ignore.clone(),
        exclude: args.exclude.clone(),
    };
    let resolver = match load_settings(args).and_then(|s| Resolver::new(s, overrides)) {
        Ok(r) => r,
        Err(err) => {
            eprintln!("error: {err}");
            return EXIT_ERROR;
        }
    };

    let mut errors = false;
    let mut reported = Vec::new();
    for path in &args.paths {
        if resolver.is_excluded(Path::new(path)) {
            continue;
        }
        let rules = resolver.rules_for(Path::new(path));
        match std::fs::read_to_string(path) {
            Ok(text) => {
                for finding in salz_linter::lint(Path::new(path), &text, &rules) {
                    reported.push(Reported {
                        path: path.clone(),
                        finding,
                    });
                }
            }
            Err(err) => {
                eprintln!("error: {path}: {err}");
                errors = true;
            }
        }
    }
    reported.sort_by(|a, b| {
        (&a.path, a.finding.line, a.finding.rule.id).cmp(&(
            &b.path,
            b.finding.line,
            b.finding.rule.id,
        ))
    });

    let mut stdout = io::stdout().lock();
    let written = match args.output_format {
        OutputFormat::Text => output::write_text(&mut stdout, &reported),
        OutputFormat::Json => output::write_json(&mut stdout, &reported),
    };
    if written.is_err() || errors {
        EXIT_ERROR
    } else if reported.is_empty() {
        EXIT_CLEAN
    } else {
        EXIT_FINDINGS
    }
}
