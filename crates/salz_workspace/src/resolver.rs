//! Which files to lint and which rules apply to each.

use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use salz_linter::{RenderEnv, Rule, SaltVersion, VersionContext, all_rules};
use salz_salt::extensions;

use crate::config::{ConfigError, Settings};
use crate::custom_states::discover_custom_modules;

const VERSION_TAG: &str = "version";

/// Command-line options that adjust the configuration.
#[derive(Debug, Clone, Default)]
pub struct Overrides {
    /// Replaces the configured `select` when given.
    pub select: Option<Vec<String>>,
    /// Added to the configured `ignore`.
    pub ignore: Vec<String>,
    /// Added to the configured `exclude`; relative to the working directory.
    pub exclude: Vec<String>,
    /// Replaces the configured `salt_version` when given.
    pub salt_version: Option<String>,
}

/// Settings plus overrides, ready to answer per-file questions.
#[derive(Debug)]
pub struct Resolver {
    select: Vec<String>,
    ignore: Vec<String>,
    exclude: Vec<Gitignore>,
    per_file_ignores: Vec<(Gitignore, Vec<String>)>,
    verbosity: u8,
    warnings: Vec<String>,
    version: Option<VersionContext>,
}

impl Resolver {
    /// Combine `settings` and `overrides`. Fails if a selector names no rule
    /// ID or tag (only a warning for lenient settings, see
    /// [`Settings::lenient_selectors`]; such names then match nothing), or a
    /// pattern is invalid.
    pub fn new(settings: Settings, overrides: Overrides) -> Result<Self, ConfigError> {
        let known = |name: &String| all_rules().iter().any(|r| r.matches_selector(name));
        let mut warnings = Vec::new();
        let configured = settings.select.iter().chain(&settings.ignore).chain(
            settings
                .per_file_ignores
                .iter()
                .flat_map(|(_, names)| names),
        );
        for name in configured.filter(|n| !known(n)) {
            if settings.lenient_selectors {
                warnings.push(format!(
                    "unknown rule or tag `{name}` in the configuration is ignored"
                ));
            } else {
                return Err(ConfigError::UnknownSelector { name: name.clone() });
            }
        }
        let mut from_cli = overrides.select.iter().flatten().chain(&overrides.ignore);
        if let Some(name) = from_cli.find(|n| !known(n)) {
            return Err(ConfigError::UnknownSelector { name: name.clone() });
        }

        let salt_version = overrides.salt_version.or(settings.salt_version);
        let version = salt_version
            .as_deref()
            .map(str::parse::<SaltVersion>)
            .transpose()
            .map_err(ConfigError::UnsupportedSaltVersion)?;

        let select = overrides.select.unwrap_or(settings.select);
        let mut ignore = settings.ignore;
        ignore.extend(overrides.ignore);

        let version_rules = || all_rules().iter().filter(|r| r.tags.contains(&VERSION_TAG));
        let named_in_select = select
            .iter()
            .any(|s| version_rules().any(|r| r.matches_selector(s)));
        let version_rules_on = version_rules().any(|r| {
            (select.is_empty() || select.iter().any(|s| r.matches_selector(s)))
                && !ignore.iter().any(|s| r.matches_selector(s))
        });
        if version.is_none() && named_in_select {
            warnings.push(
                "rules 301 and 302 need a Salt version (salt_version or --salt-version)".into(),
            );
        }
        for name in &settings.extensions {
            if extensions().modules_of(name).is_none() {
                warnings.push(format!(
                    r#"unknown Salt extension "{name}"; it provides no modules"#
                ));
            }
        }

        let root = absolute(&settings.root);
        let file_roots: Vec<PathBuf> = settings.file_roots.iter().map(|r| root.join(r)).collect();
        for (name, path) in settings.file_roots.iter().zip(&file_roots) {
            if !path.is_dir() {
                warnings.push(format!(r#"file_roots entry "{name}" does not exist"#));
            }
        }
        let cwd = absolute(Path::new("."));
        let exclude = vec![
            matcher(&root, &settings.exclude)?,
            matcher(&cwd, &overrides.exclude)?,
        ];
        let per_file_ignores = settings
            .per_file_ignores
            .into_iter()
            .map(|(pattern, names)| Ok((matcher(&root, &[pattern])?, names)))
            .collect::<Result<_, ConfigError>>()?;
        let version = match version {
            Some(version) if version_rules_on => {
                let matchers = exclude.clone();
                let excluded = move |p: &Path, is_dir: bool| {
                    matchers
                        .iter()
                        .any(|g| is_match_entry(g, &absolute(p), is_dir))
                };
                Some(VersionContext::new(
                    version,
                    settings.extensions,
                    discover_custom_modules(&root, excluded),
                    RenderEnv::with_file_roots(root.clone(), file_roots, version),
                ))
            }
            _ => None,
        };
        Ok(Resolver {
            select,
            ignore,
            exclude,
            per_file_ignores,
            verbosity: settings.verbosity,
            warnings,
            version,
        })
    }

    /// Whether `path` (relative to the working directory, or absolute) is excluded.
    pub fn is_excluded(&self, path: &Path) -> bool {
        let path = absolute(path);
        self.exclude.iter().any(|g| is_match(g, &path))
    }

    /// The rules enabled for `path`.
    pub fn rules_for(&self, path: &Path) -> Vec<&'static Rule> {
        let path = absolute(path);
        let file_ignores: Vec<&String> = self
            .per_file_ignores
            .iter()
            .filter(|(g, _)| is_match(g, &path))
            .flat_map(|(_, names)| names)
            .collect();
        all_rules()
            .iter()
            .filter(|r| self.select.is_empty() || self.select.iter().any(|s| r.matches_selector(s)))
            .filter(|r| !self.ignore.iter().any(|s| r.matches_selector(s)))
            .filter(|r| !file_ignores.iter().any(|s| r.matches_selector(s)))
            .collect()
    }

    /// Configured verbosity.
    pub fn verbosity(&self) -> u8 {
        self.verbosity
    }

    /// What the version rules need, when a Salt version is set and 301 or
    /// 302 is enabled.
    pub fn version_context(&self) -> Option<&VersionContext> {
        self.version.as_ref()
    }

    /// Problems worth telling the user about that do not stop the run.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

/// A gitignore matcher for `patterns`, relative to `root`.
fn matcher(root: &Path, patterns: &[String]) -> Result<Gitignore, ConfigError> {
    let mut builder = GitignoreBuilder::new(root);
    for pattern in patterns {
        builder
            .add_line(None, pattern)
            .map_err(|e| ConfigError::Parse {
                path: root.to_owned(),
                message: format!("invalid pattern `{pattern}`: {e}"),
            })?;
    }
    builder.build().map_err(|e| ConfigError::Parse {
        path: root.to_owned(),
        message: e.to_string(),
    })
}

/// Whether the absolute `path`, or a directory above it, matches. Paths
/// outside the matcher's root never match.
fn is_match(matcher: &Gitignore, path: &Path) -> bool {
    is_match_entry(matcher, path, false)
}

/// Like [`is_match`], for an entry known to be a directory or not, so that
/// directory-only patterns (`vendor/`) match the directory itself.
fn is_match_entry(matcher: &Gitignore, path: &Path, is_dir: bool) -> bool {
    match path.strip_prefix(matcher.path()) {
        Ok(rel) => matcher.matched_path_or_any_parents(rel, is_dir).is_ignore(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use salz_linter::SaltVersion;

    use super::*;

    fn settings() -> Settings {
        Settings {
            root: std::env::current_dir().unwrap(),
            ..Settings::default()
        }
    }

    fn ids(resolver: &Resolver, path: &str) -> Vec<&'static str> {
        resolver
            .rules_for(Path::new(path))
            .iter()
            .map(|r| r.id)
            .collect()
    }

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    fn with_version(version: &str) -> Settings {
        Settings {
            salt_version: Some(version.into()),
            ..settings()
        }
    }

    #[test]
    fn cli_salt_version_overrides_config() {
        let r = Resolver::new(
            with_version("3006"),
            Overrides {
                salt_version: Some("3008".into()),
                ..Overrides::default()
            },
        )
        .unwrap();
        assert_eq!(r.version_context().unwrap().version, SaltVersion::V3008);
        let r = Resolver::new(with_version("3006.31"), Overrides::default()).unwrap();
        assert_eq!(r.version_context().unwrap().version, SaltVersion::V3006);
        let r = Resolver::new(settings(), Overrides::default()).unwrap();
        assert!(r.version_context().is_none());
    }

    #[test]
    fn unsupported_salt_version_is_error() {
        let err = Resolver::new(with_version("3007"), Overrides::default()).unwrap_err();
        assert!(matches!(err, ConfigError::UnsupportedSaltVersion(_)));
        assert_eq!(
            err.to_string(),
            r#"unsupported Salt version "3007" (supported: 3006, 3008)"#
        );
        let err = Resolver::new(
            settings(),
            Overrides {
                salt_version: Some("2019.2".into()),
                ..Overrides::default()
            },
        )
        .unwrap_err();
        assert!(matches!(err, ConfigError::UnsupportedSaltVersion(_)));
    }

    #[test]
    fn unknown_extension_warns() {
        let s = Settings {
            extensions: strs(&["saltext.dockermod", "saltext-foo"]),
            ..with_version("3008")
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        assert_eq!(
            r.warnings(),
            [r#"unknown Salt extension "saltext-foo"; it provides no modules"#]
        );
        assert_eq!(
            r.version_context().unwrap().extensions,
            ["saltext.dockermod", "saltext-foo"]
        );
    }

    #[test]
    fn excluded_states_dir_pattern_with_trailing_slash() {
        let dir = tempfile::tempdir().unwrap();
        let module = dir.path().join("vendor/_states/docker_container.py");
        std::fs::create_dir_all(module.parent().unwrap()).unwrap();
        std::fs::write(&module, "").unwrap();
        let s = Settings {
            root: dir.path().to_owned(),
            exclude: strs(&["vendor/"]),
            ..with_version("3008")
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        let custom = &r.version_context().unwrap().custom_modules;
        assert!(!custom.contains("docker_container"), "{custom:?}");
    }

    #[test]
    fn missing_file_root_warns() {
        let s = Settings {
            file_roots: strs(&["nope"]),
            ..with_version("3008")
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        assert_eq!(r.warnings(), [r#"file_roots entry "nope" does not exist"#]);
    }

    #[test]
    fn version_rules_selected_without_version_warns() {
        for select in [&["301"][..], &["version"], &["302", "201"]] {
            let r = Resolver::new(
                settings(),
                Overrides {
                    select: Some(strs(select)),
                    ..Overrides::default()
                },
            )
            .unwrap();
            assert_eq!(
                r.warnings(),
                ["rules 301 and 302 need a Salt version (salt_version or --salt-version)"],
                "{select:?}"
            );
        }
        let r = Resolver::new(settings(), Overrides::default()).unwrap();
        assert!(r.warnings().is_empty());
    }

    #[test]
    fn no_context_when_version_rules_deselected() {
        let s = Settings {
            ignore: strs(&["version"]),
            ..with_version("3008")
        };
        assert!(
            Resolver::new(s, Overrides::default())
                .unwrap()
                .version_context()
                .is_none()
        );
        let o = Overrides {
            select: Some(strs(&["201"])),
            ..Overrides::default()
        };
        assert!(
            Resolver::new(with_version("3008"), o)
                .unwrap()
                .version_context()
                .is_none()
        );
        let o = Overrides {
            select: Some(strs(&["302"])),
            ..Overrides::default()
        };
        assert!(
            Resolver::new(with_version("3008"), o)
                .unwrap()
                .version_context()
                .is_some()
        );
    }

    #[test]
    fn custom_states_found_from_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("_states")).unwrap();
        std::fs::write(
            dir.path().join("_states/mymod.py"),
            "def present(name):\n    pass\n",
        )
        .unwrap();
        let s = Settings {
            root: dir.path().to_owned(),
            ..with_version("3008")
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        let ctx = r.version_context().unwrap();
        assert_eq!(ctx.custom_modules.iter().collect::<Vec<_>>(), ["mymod"]);
    }

    #[test]
    fn default_enables_all_rules() {
        let r = Resolver::new(settings(), Overrides::default()).unwrap();
        assert_eq!(ids(&r, "a.sls").len(), salz_linter::all_rules().len());
    }

    #[test]
    fn unknown_selector_is_error() {
        for (s, o) in [
            (
                Settings {
                    select: strs(&["formating"]),
                    ..settings()
                },
                Overrides::default(),
            ),
            (
                settings(),
                Overrides {
                    ignore: strs(&["999"]),
                    ..Overrides::default()
                },
            ),
            (
                Settings {
                    per_file_ignores: vec![("a/*".into(), strs(&["nope"]))],
                    ..settings()
                },
                Overrides::default(),
            ),
        ] {
            let err = Resolver::new(s, o).unwrap_err();
            assert!(matches!(err, ConfigError::UnknownSelector { .. }), "{err}");
        }
    }

    #[test]
    fn select_by_tag_and_id() {
        let s = Settings {
            select: strs(&["deprecation", "201"]),
            ..settings()
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        let got = ids(&r, "a.sls");
        assert!(
            got.contains(&"201") && got.contains(&"906") && !got.contains(&"206"),
            "{got:?}"
        );
        assert_eq!(got.len(), 16);
    }

    #[test]
    fn ignore_wins_over_select() {
        let s = Settings {
            select: strs(&["jinja"]),
            ignore: strs(&["206"]),
            ..settings()
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        assert_eq!(ids(&r, "a.sls"), ["202", "209", "211"]);
    }

    #[test]
    fn cli_select_replaces_and_ignore_extends() {
        let s = Settings {
            select: strs(&["jinja"]),
            ignore: strs(&["206"]),
            ..settings()
        };
        let o = Overrides {
            select: Some(strs(&["201", "206", "204"])),
            ignore: strs(&["204"]),
            ..Overrides::default()
        };
        let r = Resolver::new(s, o).unwrap();
        assert_eq!(ids(&r, "a.sls"), ["201"]);
    }

    #[test]
    fn per_file_ignores_use_gitignore_patterns_relative_to_root() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings {
            root: dir.path().to_owned(),
            per_file_ignores: vec![
                ("legacy/*.sls".into(), strs(&["206"])),
                ("vendor/".into(), strs(&["formatting"])),
            ],
            ..Settings::default()
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        let has = |p: &str, id: &str| r.rules_for(&dir.path().join(p)).iter().any(|x| x.id == id);
        assert!(!has("legacy/a.sls", "206"));
        assert!(has("legacy/a.sls", "201"));
        assert!(has("legacy/sub/d.sls", "206"), "* does not cross /");
        assert!(!has("vendor/x/b.sls", "201"));
        assert!(has("vendor/x/b.sls", "906"));
        assert!(
            has("other/legacy/a.sls", "206"),
            "pattern with a slash is anchored"
        );
    }

    #[test]
    fn exclude_patterns() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings {
            root: dir.path().to_owned(),
            exclude: strs(&["excluded/", "skipped.sls", "deep/**/*.jinja"]),
            ..Settings::default()
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        let ex = |p: &str| r.is_excluded(&dir.path().join(p));
        assert!(ex("excluded/a.sls"));
        assert!(ex("excluded/sub/b.sls"));
        assert!(ex("skipped.sls"));
        assert!(ex("sub/skipped.sls"), "no slash: any depth");
        assert!(ex("deep/a/b/c.jinja"));
        assert!(!ex("kept.sls"));
        assert!(!ex("excluded.sls"));
    }

    #[test]
    fn paths_outside_root_are_not_matched() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings {
            root: dir.path().join("sub"),
            exclude: strs(&["*.sls"]),
            ..Settings::default()
        };
        let r = Resolver::new(s, Overrides::default()).unwrap();
        assert!(!r.is_excluded(&dir.path().join("a.sls")));
        assert!(r.is_excluded(&dir.path().join("sub/a.sls")));
    }

    #[test]
    fn cli_exclude_relative_to_working_directory() {
        let o = Overrides {
            exclude: strs(&["generated/"]),
            ..Overrides::default()
        };
        let r = Resolver::new(
            Settings {
                root: PathBuf::from("/nonexistent-root"),
                ..Settings::default()
            },
            o,
        )
        .unwrap();
        assert!(r.is_excluded(Path::new("generated/a.sls")));
        assert!(!r.is_excluded(Path::new("a.sls")));
    }
}
