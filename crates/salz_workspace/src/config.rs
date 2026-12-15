//! Reading `salz.toml` and salt-lint's `.salt-lint`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use salz_salt::UnsupportedVersion;
use serde::Deserialize;
use serde_json::Value;

/// Native configuration file name.
pub const SALZ_TOML: &str = "salz.toml";
/// salt-lint's configuration file name.
pub const SALT_LINT: &str = ".salt-lint";

/// Configuration, whichever file it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Directory patterns are relative to: the config file's directory.
    pub root: PathBuf,
    /// Rule IDs or tags to run; empty means all rules.
    pub select: Vec<String>,
    /// Rule IDs or tags never to run.
    pub ignore: Vec<String>,
    /// gitignore-style patterns of files to skip.
    pub exclude: Vec<String>,
    /// gitignore-style pattern → rule IDs or tags to skip for matching files.
    pub per_file_ignores: Vec<(String, Vec<String>)>,
    pub verbosity: u8,
    /// Unknown rule IDs/tags are warnings instead of errors (set for
    /// `.salt-lint`, which salt-lint never validated; old files often name
    /// removed rules).
    pub lenient_selectors: bool,
    /// Salt version for the version rules (`"3008"`, `"3008.6"`), validated
    /// when the settings are resolved; `None` disables those rules.
    pub salt_version: Option<String>,
    /// Installed Salt extensions, as written by the user.
    pub extensions: Vec<String>,
    /// Directories templates are searched in, in order, relative to `root`
    /// (Salt's `file_roots` of the `base` environment).
    pub file_roots: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            root: PathBuf::from("."),
            select: Vec::new(),
            ignore: Vec::new(),
            exclude: Vec::new(),
            per_file_ignores: Vec::new(),
            verbosity: 0,
            lenient_selectors: false,
            salt_version: None,
            extensions: Vec::new(),
            file_roots: vec![".".to_owned()],
        }
    }
}

/// A configuration problem; salz exits with status 2.
#[derive(Debug)]
pub enum ConfigError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse {
        path: PathBuf,
        message: String,
    },
    Unsupported {
        path: PathBuf,
        key: String,
        hint: String,
    },
    UnknownSelector {
        name: String,
    },
    UnsupportedSaltVersion(UnsupportedVersion),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            ConfigError::Parse { path, message } => write!(f, "{}: {message}", path.display()),
            ConfigError::Unsupported { path, key, hint } => {
                write!(f, "{}: `{key}` is not supported: {hint}", path.display())
            }
            ConfigError::UnknownSelector { name } => {
                write!(
                    f,
                    "unknown rule or tag `{name}` (see `salz rule --all` and `salz tag`)"
                )
            }
            ConfigError::UnsupportedSaltVersion(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Load a configuration file. `salz.toml` is read as TOML, `.salt-lint` as
/// salt-lint YAML; any other name is tried as TOML, then as YAML. Returns the
/// settings and any warnings to show the user.
pub fn load_config(path: &Path) -> Result<(Settings, Vec<String>), ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_owned(),
        source,
    })?;
    let root = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_owned(),
        _ => PathBuf::from("."),
    };
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    match name {
        SALZ_TOML => parse_salz_toml(path, &text, root).map(|s| (s, Vec::new())),
        SALT_LINT => parse_salt_lint(path, &text, root),
        _ => match parse_salz_toml(path, &text, root.clone()) {
            Ok(s) => Ok((s, Vec::new())),
            Err(_) => parse_salt_lint(path, &text, root),
        },
    }
}

/// The `salz.toml` schema.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct SalzToml {
    select: Vec<String>,
    ignore: Vec<String>,
    exclude: Vec<String>,
    per_file_ignores: BTreeMap<String, Vec<String>>,
    verbosity: u8,
    salt_version: Option<VersionValue>,
    extensions: Vec<String>,
    file_roots: Option<Vec<String>>,
}

/// `salt_version = "3008"` or `salt_version = 3008`; a float such as
/// `3008.6` is read only to say that it must be quoted.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum VersionValue {
    Text(String),
    Number(u64),
    Float(f64),
}

fn parse_salz_toml(path: &Path, text: &str, root: PathBuf) -> Result<Settings, ConfigError> {
    let t: SalzToml = toml::from_str(text).map_err(|e| ConfigError::Parse {
        path: path.to_owned(),
        message: e.to_string(),
    })?;
    Ok(Settings {
        root,
        select: t.select,
        ignore: t.ignore,
        exclude: t.exclude,
        per_file_ignores: t.per_file_ignores.into_iter().collect(),
        verbosity: t.verbosity,
        lenient_selectors: false,
        salt_version: match t.salt_version {
            None => None,
            Some(VersionValue::Text(s)) => Some(s),
            Some(VersionValue::Number(n)) => Some(n.to_string()),
            Some(VersionValue::Float(f)) => {
                return Err(ConfigError::Parse {
                    path: path.to_owned(),
                    message: format!(
                        r#"salt_version {f} is a number; write it as a string: "{f}""#
                    ),
                });
            }
        },
        extensions: t.extensions,
        file_roots: t.file_roots.unwrap_or_else(|| vec![".".to_owned()]),
    })
}

/// Map salt-lint's YAML keys onto [`Settings`]; see the README's mapping table.
fn parse_salt_lint(
    path: &Path,
    text: &str,
    root: PathBuf,
) -> Result<(Settings, Vec<String>), ConfigError> {
    let parse_err = |message: String| ConfigError::Parse {
        path: path.to_owned(),
        message,
    };
    let value: Value = serde_saphyr::from_str(text).map_err(|e| parse_err(e.to_string()))?;
    let map = match value {
        Value::Null => serde_json::Map::new(),
        Value::Object(map) => map,
        _ => return Err(parse_err("expected a mapping at the top level".into())),
    };

    let mut settings = Settings {
        root,
        lenient_selectors: true,
        ..Settings::default()
    };
    let mut warnings = Vec::new();
    for (key, value) in map {
        match key.as_str() {
            "tags" => settings.select = selector_list(&value),
            "skip_list" => settings.ignore = selector_list(&value),
            "exclude_paths" => settings.exclude = scalar_list(&value),
            "verbosity" => {
                settings.verbosity = value.as_u64().map_or(0, |v| v.min(u8::MAX.into()) as u8);
            }
            "rules" => {
                let Value::Object(rules) = value else {
                    return Err(parse_err("`rules` must be a mapping".into()));
                };
                for (name, rule) in rules {
                    let Some(ignore) = rule.get("ignore") else {
                        continue;
                    };
                    let Value::String(patterns) = ignore else {
                        return Err(parse_err(format!(
                            "`rules.{name}.ignore` should contain file patterns (a string)"
                        )));
                    };
                    for pattern in patterns.lines().map(str::trim).filter(|p| !p.is_empty()) {
                        settings
                            .per_file_ignores
                            .push((pattern.to_owned(), vec![name.clone()]));
                    }
                }
            }
            "json" | "severity" | "codeclimate" => warnings.push(format!(
                "{}: `{key}` is ignored; use `--output-format` instead",
                path.display()
            )),
            "rulesdir" | "use_default_rules" => {
                return Err(ConfigError::Unsupported {
                    path: path.to_owned(),
                    key,
                    hint: "salz has no plugin system; custom rules belong in the salz code base"
                        .into(),
                });
            }
            _ => warnings.push(format!(
                "{}: unknown key `{key}` is ignored",
                path.display()
            )),
        }
    }
    Ok((settings, warnings))
}

/// A YAML scalar as text (`206` and `'206'` are the same rule ID).
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// A scalar or a list of scalars.
fn scalar_list(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.iter().filter_map(scalar).collect(),
        other => scalar(other).into_iter().collect(),
    }
}

/// Rule IDs or tags; every entry may hold several, comma-separated.
fn selector_list(value: &Value) -> Vec<String> {
    scalar_list(value)
        .iter()
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Find the configuration for `start`: the first directory from `start`
/// upwards containing `salz.toml` or `.salt-lint`, not looking above a
/// directory that contains `.git`. If a directory has both, `salz.toml` wins
/// and a warning is returned.
pub fn discover_config(start: &Path) -> (Option<PathBuf>, Vec<String>) {
    for dir in start.ancestors() {
        let toml = dir.join(SALZ_TOML);
        let salt_lint = dir.join(SALT_LINT);
        match (toml.is_file(), salt_lint.is_file()) {
            (true, true) => {
                let warning = format!(
                    "both {} and {} found; using {}",
                    toml.display(),
                    salt_lint.display(),
                    SALZ_TOML
                );
                return (Some(toml), vec![warning]);
            }
            (true, false) => return (Some(toml), Vec::new()),
            (false, true) => return (Some(salt_lint), Vec::new()),
            (false, false) => {}
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    (None, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn salz_toml_salt_version_string_and_int() {
        let dir = tempfile::tempdir().unwrap();
        for (text, expected) in [
            ("salt_version = \"3008\"\n", "3008"),
            ("salt_version = 3006\n", "3006"),
            ("salt_version = \"3008.6\"\n", "3008.6"),
        ] {
            let path = write(dir.path(), SALZ_TOML, text);
            let (s, _) = load_config(&path).unwrap();
            assert_eq!(s.salt_version.as_deref(), Some(expected), "{text}");
        }
        let path = write(
            dir.path(),
            SALZ_TOML,
            "extensions = [\"saltext.dockermod\", \"saltext-vault\"]\n",
        );
        let (s, _) = load_config(&path).unwrap();
        assert_eq!(s.extensions, ["saltext.dockermod", "saltext-vault"]);
        assert_eq!(s.salt_version, None);
    }

    #[test]
    fn salz_toml_file_roots() {
        let dir = tempfile::tempdir().unwrap();
        let text = "file_roots = [\"salt\", \"formulas/nginx-formula\"]\n";
        let path = write(dir.path(), SALZ_TOML, text);
        let (s, _) = load_config(&path).unwrap();
        assert_eq!(s.file_roots, ["salt", "formulas/nginx-formula"]);
        let path = write(dir.path(), SALZ_TOML, "");
        let (s, _) = load_config(&path).unwrap();
        assert_eq!(s.file_roots, ["."]);
    }

    #[test]
    fn salz_toml_salt_version_float_asks_for_a_string() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), SALZ_TOML, "salt_version = 3008.6\n");
        let err = load_config(&path).unwrap_err().to_string();
        assert!(
            err.contains(r#"salt_version 3008.6 is a number; write it as a string: "3008.6""#),
            "{err}"
        );
        assert!(!err.contains("VersionValue"), "{err}");
    }

    #[test]
    fn salt_lint_has_no_salt_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), SALT_LINT, "salt_version: 3008\n");
        let (s, warnings) = load_config(&path).unwrap();
        assert_eq!(s.salt_version, None);
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].contains("unknown key `salt_version`"),
            "{warnings:?}"
        );
    }

    #[test]
    fn salz_toml_all_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            SALZ_TOML,
            r#"
exclude = ["vendor/"]
select = ["formatting", "906"]
ignore = ["204"]
verbosity = 1
[per_file_ignores]
"legacy/*.sls" = ["206", "jinja"]
"#,
        );
        let (s, warnings) = load_config(&path).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(s.root, dir.path());
        assert_eq!(s.select, ["formatting", "906"]);
        assert_eq!(s.ignore, ["204"]);
        assert_eq!(s.exclude, ["vendor/"]);
        assert_eq!(
            s.per_file_ignores,
            [(
                "legacy/*.sls".to_owned(),
                vec!["206".to_owned(), "jinja".to_owned()]
            )]
        );
        assert_eq!(s.verbosity, 1);
    }

    #[test]
    fn salz_toml_unknown_key_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), SALZ_TOML, "selec = [\"204\"]\n");
        let err = load_config(&path).unwrap_err().to_string();
        assert!(err.contains("selec"), "{err}");
    }

    #[test]
    fn salt_lint_mapping() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            SALT_LINT,
            "---\nexclude_paths:\n  - excluded/\ntags:\n  - formatting\n  - 906\nskip_list:\n  - 207\n  - 208,209\nverbosity: 2\nrules:\n  formatting:\n    ignore: |\n      tests/a\n      tests/**/*.jinja\n  206:\n    ignore: legacy/*.sls\n",
        );
        let (s, warnings) = load_config(&path).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(s.select, ["formatting", "906"]);
        assert_eq!(s.ignore, ["207", "208", "209"]);
        assert_eq!(s.exclude, ["excluded/"]);
        assert_eq!(s.verbosity, 2);
        assert_eq!(
            s.per_file_ignores,
            [
                ("legacy/*.sls".to_owned(), vec!["206".to_owned()]),
                ("tests/a".to_owned(), vec!["formatting".to_owned()]),
                ("tests/**/*.jinja".to_owned(), vec!["formatting".to_owned()]),
            ]
        );
    }

    #[test]
    fn salt_lint_empty_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), SALT_LINT, "");
        let (s, _) = load_config(&path).unwrap();
        assert_eq!(
            s,
            Settings {
                root: dir.path().to_owned(),
                lenient_selectors: true,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn salt_lint_output_keys_are_warnings() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            SALT_LINT,
            "json: true\nseverity: true\ncodeclimate: false\n",
        );
        let (_, warnings) = load_config(&path).unwrap();
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(
            warnings.iter().any(|w| w.contains("`json`")),
            "{warnings:?}"
        );
    }

    #[test]
    fn salt_lint_rulesdir_is_unsupported() {
        let dir = tempfile::tempdir().unwrap();
        for key in ["rulesdir: [x]", "use_default_rules: true"] {
            let path = write(dir.path(), SALT_LINT, key);
            let err = load_config(&path).unwrap_err();
            assert!(
                matches!(err, ConfigError::Unsupported { .. }),
                "{key}: {err}"
            );
        }
    }

    #[test]
    fn salt_lint_non_string_ignore_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            SALT_LINT,
            "rules:\n  formatting:\n    ignore: [a, b]\n",
        );
        assert!(matches!(
            load_config(&path).unwrap_err(),
            ConfigError::Parse { .. }
        ));
    }

    #[test]
    fn salt_lint_invalid_yaml_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), SALT_LINT, "tags: [1,\n");
        assert!(matches!(
            load_config(&path).unwrap_err(),
            ConfigError::Parse { .. }
        ));
    }

    #[test]
    fn salt_lint_unknown_key_is_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), SALT_LINT, "colours: true\n");
        let (_, warnings) = load_config(&path).unwrap();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("colours"));
    }

    #[test]
    fn missing_file_is_io_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            load_config(&dir.path().join(SALZ_TOML)).unwrap_err(),
            ConfigError::Io { .. }
        ));
    }

    #[test]
    fn discovery_finds_config_in_parent() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = write(dir.path(), SALT_LINT, "");
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        assert_eq!(discover_config(&dir.path().join("a/b")).0, Some(cfg));
    }

    #[test]
    fn discovery_stops_at_git_root() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), SALZ_TOML, "");
        fs::create_dir_all(dir.path().join("repo/.git")).unwrap();
        fs::create_dir_all(dir.path().join("repo/states")).unwrap();
        assert_eq!(discover_config(&dir.path().join("repo/states")).0, None);
    }

    #[test]
    fn both_files_prefers_salz_toml_with_warning() {
        let dir = tempfile::tempdir().unwrap();
        let toml = write(dir.path(), SALZ_TOML, "");
        write(dir.path(), SALT_LINT, "");
        let (found, warnings) = discover_config(dir.path());
        assert_eq!(found, Some(toml));
        assert_eq!(warnings.len(), 1);
    }
}
