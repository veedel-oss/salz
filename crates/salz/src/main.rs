mod docs;
mod output;

use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use rayon::prelude::*;
use salz_linter::{Finding, LintOptions, Rule};
use salz_workspace::{
    ConfigError, Overrides, Resolver, Settings, collect_files, discover_config, load_config,
};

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
    /// Salt version for the version rules 301 and 302 (3006 or 3008); overrides `salt_version`.
    #[arg(long, value_name = "VERSION")]
    salt_version: Option<String>,

    /// File name to use for input read from stdin (file type, rules 205/214, ignores).
    #[arg(long)]
    stdin_filename: Option<PathBuf>,
    /// Show the files being checked (repeatable); adds to `verbosity` from the configuration.
    #[arg(long, short = 'v', action = clap::ArgAction::Count, conflicts_with = "quiet")]
    verbose: u8,
    /// Print findings only, without the summary line.
    #[arg(long, short = 'q')]
    quiet: bool,
    /// Never colour the output (also honours NO_COLOR).
    #[arg(long)]
    no_color: bool,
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
        Command::Rule(args) => ExitCode::from(rule(&args)),
        Command::Tag => ExitCode::from(written(docs::write_tags(&mut io::stdout().lock()))),
    }
}

fn rule(args: &RuleArgs) -> u8 {
    let mut out = io::stdout().lock();
    if args.all {
        return written(docs::write_all_rules(&mut out));
    }
    let Some(id) = &args.id else {
        eprintln!("error: give a rule ID (e.g. `salz rule 206`) or `--all`");
        return EXIT_ERROR;
    };
    match salz_linter::find_rule(id) {
        Some(rule) => written(docs::write_rule(&mut out, rule)),
        None => {
            eprintln!("error: unknown rule `{id}` (see `salz rule --all`)");
            EXIT_ERROR
        }
    }
}

/// Exit status after writing to stdout.
fn written(result: io::Result<()>) -> u8 {
    if result.is_ok() {
        EXIT_CLEAN
    } else {
        EXIT_ERROR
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
        salt_version: args.salt_version.clone(),
    };
    let resolver = match load_settings(args).and_then(|s| Resolver::new(s, overrides)) {
        Ok(r) => {
            print_warnings(r.warnings());
            r
        }
        Err(err) => {
            eprintln!("error: {err}");
            return EXIT_ERROR;
        }
    };

    let verbosity = args.verbose + resolver.verbosity();
    let mut errors = 0usize;
    let mut reported = Vec::new();

    let read_stdin = args.paths.iter().any(|p| p == "-")
        || (args.stdin_filename.is_some() && args.paths.is_empty());
    if read_stdin {
        match lint_stdin(args, &resolver) {
            Ok(found) => reported.extend(found),
            Err(err) => {
                eprintln!("error: stdin: {err}");
                errors += 1;
            }
        }
    }

    let mut paths: Vec<String> = args.paths.iter().filter(|p| *p != "-").cloned().collect();
    if paths.is_empty() && !read_stdin {
        paths.push(".".to_owned());
    }
    let (files, collect_errors) = collect_files(&paths, &resolver);
    for err in &collect_errors {
        eprintln!("error: {err}");
    }
    errors += collect_errors.len();

    let results: Vec<_> = files
        .par_iter()
        .map(|path| {
            if verbosity > 0 {
                eprintln!("Checking {}", path.display());
            }
            let rules = resolver.rules_for(path);
            std::fs::read_to_string(path)
                .map(|text| (path, lint(path, &text, &rules, &resolver, verbosity)))
                .map_err(|err| format!("{}: {err}", path.display()))
        })
        .collect();
    for result in results {
        match result {
            Ok((path, findings)) => reported.extend(findings.into_iter().map(|finding| Reported {
                path: path.display().to_string(),
                finding,
            })),
            Err(err) => {
                eprintln!("error: {err}");
                errors += 1;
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
        OutputFormat::Text => {
            let style = output::Style {
                color: !args.no_color
                    && std::env::var_os("NO_COLOR").is_none()
                    && io::stdout().is_terminal(),
                summary: !args.quiet,
            };
            output::write_text(&mut stdout, &reported, style)
        }
        OutputFormat::Json => output::write_json(&mut stdout, &reported),
    };
    if written.is_err() || errors > 0 {
        EXIT_ERROR
    } else if reported.is_empty() {
        EXIT_CLEAN
    } else {
        EXIT_FINDINGS
    }
}

/// Lint one file's text; with `-v`, say why a file could not be rendered for
/// the version rules.
fn lint(
    path: &Path,
    text: &str,
    rules: &[&'static Rule],
    resolver: &Resolver,
    verbosity: u8,
) -> Vec<Finding> {
    let opts = LintOptions {
        version: resolver.version_context(),
    };
    let (findings, render_error) = salz_linter::lint_with(path, text, rules, &opts);
    if let (Some(err), true) = (render_error, verbosity > 0) {
        eprintln!("{}: not rendered: {err}", path.display());
    }
    findings
}

/// Lint standard input. Without `--stdin-filename` it is treated as an SLS
/// file and reported as `-`.
fn lint_stdin(args: &CheckArgs, resolver: &Resolver) -> io::Result<Vec<Reported>> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    let (lint_path, shown) = match &args.stdin_filename {
        Some(name) => (name.clone(), name.display().to_string()),
        None => (PathBuf::from("stdin.sls"), "-".to_owned()),
    };
    if args.stdin_filename.is_some() && resolver.is_excluded(&lint_path) {
        return Ok(Vec::new());
    }
    let rules = resolver.rules_for(&lint_path);
    let verbosity = args.verbose + resolver.verbosity();
    Ok(lint(&lint_path, &text, &rules, resolver, verbosity)
        .into_iter()
        .map(|finding| Reported {
            path: shown.clone(),
            finding,
        })
        .collect())
}
