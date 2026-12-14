//! Turning command-line arguments into the list of files to lint.

use std::path::{Path, PathBuf};

use globset::GlobBuilder;
use ignore::WalkBuilder;
use salz_linter::FileType;

use crate::resolver::Resolver;

/// Expand `args` (files, directories, glob patterns) into the files to lint,
/// sorted and without duplicates, leaving out excluded files.
///
/// - A file is linted as given, whatever its extension.
/// - A directory is walked recursively for `.sls` and Jinja files, respecting
///   `.gitignore` and skipping hidden files.
/// - Anything else containing `*`, `?` or `[` is a glob pattern.
///
/// Each argument that matches nothing produces an error message.
pub fn collect_files(args: &[String], resolver: &Resolver) -> (Vec<PathBuf>, Vec<String>) {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for arg in args {
        let path = Path::new(arg);
        if path.is_file() {
            files.push(path.to_owned());
        } else if path.is_dir() {
            files.extend(walk(path).filter(|p| FileType::from_path(p) != FileType::Other));
        } else if arg.contains(['*', '?', '[']) {
            match glob(arg) {
                Ok(found) if !found.is_empty() => files.extend(found),
                Ok(_) => errors.push(format!("{arg}: no files match this pattern")),
                Err(e) => errors.push(format!("{arg}: {e}")),
            }
        } else {
            errors.push(format!("{arg}: no such file or directory"));
        }
    }
    files.retain(|f| !resolver.is_excluded(f));
    files.sort();
    files.dedup();
    (files, errors)
}

/// All files below `dir`, displayed relative to it (`./` dropped).
fn walk(dir: &Path) -> impl Iterator<Item = PathBuf> {
    WalkBuilder::new(dir)
        .require_git(false)
        .build()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .map(|e| {
            let p = e.into_path();
            p.strip_prefix("./").map(Path::to_owned).unwrap_or(p)
        })
}

/// Files matching `pattern`; `*` does not cross `/`, `**` does.
fn glob(pattern: &str) -> Result<Vec<PathBuf>, globset::Error> {
    // `walk` drops a leading `./`, so the pattern must not have one either.
    let mut pattern = pattern;
    while let Some(rest) = pattern.strip_prefix("./") {
        pattern = rest;
    }
    let matcher = GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()?
        .compile_matcher();
    // Walk from the longest leading part without glob characters.
    let base: PathBuf = Path::new(pattern)
        .components()
        .take_while(|c| !c.as_os_str().to_string_lossy().contains(['*', '?', '[']))
        .collect();
    let base = if base.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        base
    };
    Ok(walk(&base).filter(|p| matcher.is_match(p)).collect())
}
