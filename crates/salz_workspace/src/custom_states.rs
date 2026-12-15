//! Custom state modules from the project's `_states` directories.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use ignore::WalkBuilder;
use regex::Regex;

static VIRTUALNAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^__virtualname__\s*=\s*["']([^"']+)["']"#).unwrap());

/// Names of the state modules in `_states/*.py` below `root` (honouring
/// `.gitignore` and `is_excluded`): `__virtualname__` if set, else the file
/// stem. `is_excluded(path, is_dir)` is asked about every entry; an excluded
/// directory is not entered.
pub fn discover_custom_modules(
    root: &Path,
    is_excluded: impl Fn(&Path, bool) -> bool + Send + Sync + 'static,
) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    if !root.is_dir() {
        return found;
    }
    let walker = WalkBuilder::new(root)
        .require_git(false)
        .filter_entry(move |e| !is_excluded(e.path(), e.file_type().is_some_and(|t| t.is_dir())))
        .build();
    for entry in walker.flatten() {
        let path = entry.path();
        let in_states_dir = path.parent().and_then(Path::file_name) == Some("_states".as_ref());
        let is_module = entry.file_type().is_some_and(|t| t.is_file())
            && path.extension() == Some("py".as_ref())
            && path.file_name() != Some("__init__.py".as_ref());
        if !in_states_dir || !is_module {
            continue;
        }
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let name = match VIRTUALNAME.captures(&text) {
            Some(c) => c[1].to_owned(),
            None => path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        };
        found.insert(name);
    }
    found
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn write(root: &Path, name: &str, content: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn custom_states_virtualname_and_stem() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "_states/plain.py",
            "def present(name):\n    pass\n",
        );
        write(
            dir.path(),
            "salt/_states/named.py",
            "import os\n\n__virtualname__ = 'mysvc'\n\ndef __virtual__():\n    return __virtualname__\n",
        );
        write(dir.path(), "_states/__init__.py", "");
        write(dir.path(), "_states/notes.txt", "");
        write(dir.path(), "states/helper.py", "def present(name): pass\n");
        let found = discover_custom_modules(dir.path(), |_, _| false);
        assert_eq!(found.iter().collect::<Vec<_>>(), ["mysvc", "plain"]);
    }

    #[test]
    fn custom_states_respects_gitignore_and_exclude() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ".gitignore", "build/\n");
        write(dir.path(), "build/_states/ignored.py", "");
        write(dir.path(), "vendor/_states/excluded.py", "");
        write(dir.path(), "_states/kept.py", "");
        let found = discover_custom_modules(dir.path(), |p, _| {
            p.components().any(|c| c.as_os_str() == "vendor")
        });
        assert_eq!(found.iter().collect::<Vec<_>>(), ["kept"]);
    }

    #[test]
    fn missing_root_is_empty() {
        assert!(
            discover_custom_modules(Path::new("/nonexistent-salz-root"), |_, _| false).is_empty()
        );
    }

    #[test]
    fn excluded_directories_are_not_walked() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "vendor/deep/_states/x.py", "");
        write(dir.path(), "_states/y.py", "");
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let record = asked.clone();
        let found = discover_custom_modules(dir.path(), move |p, _| {
            record.lock().unwrap().push(p.to_owned());
            p.ends_with("vendor")
        });
        assert_eq!(found.iter().collect::<Vec<_>>(), ["y"]);
        let vendor = dir.path().join("vendor");
        let below: Vec<_> = asked
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.starts_with(&vendor) && **p != vendor)
            .cloned()
            .collect();
        assert!(below.is_empty(), "{below:?}");
    }
}
