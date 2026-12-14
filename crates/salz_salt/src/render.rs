//! The minijinja environment SLS files are rendered in.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};

use minijinja::value::{Rest, Serde, Value};
use minijinja::{AutoEscape, Environment, Error, ErrorKind, UndefinedBehavior};

use crate::stubs::{Data, SaltFunctions};
use crate::{SaltVersion, version_data};

/// Instruction budget for one render; stops runaway loops.
const FUEL: u64 = 10_000_000;
/// Include/import/macro nesting limit; stops recursive includes early.
const RECURSION_LIMIT: usize = 64;

/// Renders SLS files of one project: templates are looked up below `root`.
/// Shared across threads; the environment is built on first use.
pub struct RenderEnv {
    root: PathBuf,
    version: SaltVersion,
    env: OnceLock<Environment<'static>>,
}

impl RenderEnv {
    pub fn new(root: PathBuf, version: SaltVersion) -> Self {
        RenderEnv {
            root,
            version,
            env: OnceLock::new(),
        }
    }

    /// Render `source` (already preprocessed) as the file at `path`.
    pub(crate) fn render(&self, path: &Path, source: &str) -> Result<String, Error> {
        let name = self.template_name(path);
        let ctx = file_context(&name);
        self.environment().render_named_str(&name, source, ctx)
    }

    fn environment(&self) -> &Environment<'static> {
        self.env
            .get_or_init(|| build_environment(&self.root, self.version))
    }

    /// `path` relative to the root, with `/` separators: the name relative
    /// imports are resolved against. Paths outside the root keep their name.
    fn template_name(&self, path: &Path) -> String {
        let relative = path
            .strip_prefix(&self.root)
            .ok()
            .map(Path::to_owned)
            .or_else(|| {
                let abs_path = std::path::absolute(path).ok()?;
                let abs_root = std::path::absolute(&self.root).ok()?;
                abs_path.strip_prefix(abs_root).ok().map(Path::to_owned)
            });
        let relative = relative.unwrap_or_else(|| path.to_owned());
        let parts: Vec<String> = relative
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        parts.join("/")
    }
}

/// Salt's per-file template variables.
fn file_context(name: &str) -> Value {
    let (dir, file) = name.rsplit_once('/').unwrap_or(("", name));
    let stem = file.strip_suffix(".sls").unwrap_or(file);
    let sls = match (dir, stem) {
        ("", stem) => stem.to_owned(),
        (dir, "init") => dir.replace('/', "."),
        (dir, stem) => format!("{}.{stem}", dir.replace('/', ".")),
    };
    let tpldir = if dir.is_empty() { "." } else { dir };
    let mut ctx = BTreeMap::new();
    ctx.insert("sls", Value::from(sls));
    ctx.insert("slspath", Value::from(dir));
    ctx.insert("tpldir", Value::from(tpldir));
    ctx.insert("tplpath", Value::from(name));
    ctx.insert("tplfile", Value::from(name));
    Value::from(ctx)
}

/// Resolve `name` lexically to a path relative to the template root.
/// `None` if it is absolute or climbs above the root.
fn normalize(name: &str) -> Option<String> {
    let name = name.strip_prefix("salt://").unwrap_or(name);
    if name.starts_with('/') || name.contains('\\') || name.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Relative names (`./x`, `../x`) resolve against the importing template.
fn join_path<'s>(name: &'s str, parent: &'s str) -> Cow<'s, str> {
    if name.starts_with("./") || name.starts_with("../") {
        let dir = parent.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        Cow::Owned(if dir.is_empty() {
            name.to_owned()
        } else {
            format!("{dir}/{name}")
        })
    } else {
        Cow::Borrowed(name)
    }
}

/// Read a template below `root`; anything missing, unreadable or outside the
/// root is an empty template.
fn load_template(root: Option<&Path>, name: &str) -> String {
    let (Some(root), Some(relative)) = (root, normalize(name)) else {
        return String::new();
    };
    match root.join(relative).canonicalize() {
        Ok(path) if path.starts_with(root) && path.is_file() => std::fs::read_to_string(path)
            .unwrap_or_default()
            .replace("\r\n", "\n"),
        _ => String::new(),
    }
}

fn build_environment(root: &Path, version: SaltVersion) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Chainable);
    // Salt never auto-escapes; minijinja would JSON-escape `*.yaml` names.
    env.set_auto_escape_callback(|_| AutoEscape::None);
    env.set_fuel(Some(FUEL));
    env.set_recursion_limit(RECURSION_LIMIT);
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);

    let canonical_root = root.canonicalize().ok();
    env.set_loader(move |name| {
        let source = load_template(canonical_root.as_deref(), name);
        Ok(Some(crate::rewrite_salt_tags(&source)))
    });
    env.set_path_join_callback(join_path);

    let grains = Arc::new(Data::version_grains(version_data(version).salt_tag()));
    env.add_global("pillar", Value::from_object(Data::default()));
    env.add_global("grains", Value::from_dyn_object(grains.clone()));
    env.add_global("opts", Value::from_object(Data::default()));
    env.add_global("salt", Value::from_object(SaltFunctions { grains }));
    env.add_global("saltenv", "base");

    add_salt_stubs(&mut env, version);

    env.add_filter("load_yaml", |s: String| parse(&s, "yaml"));
    env.add_filter("load_json", |s: String| parse(&s, "json"));
    env.add_filter("yaml", to_json_text);
    env.add_filter("json", to_json_text);
    env.add_filter("salz_parse", salz_parse);
    env.add_function("odict", |_args: Rest<Value>| {
        Value::from(BTreeMap::<String, Value>::new())
    });
    env
}

/// Salt's own filters, tests and globals that minijinja lacks: filters pass
/// their input through, tests are false, globals are undefined.
fn add_salt_stubs(env: &mut Environment<'static>, version: SaltVersion) {
    let probe = Environment::new();
    let unknown =
        |src: String, kind: ErrorKind| probe.render_str(&src, ()).is_err_and(|e| e.kind() == kind);
    let data = version_data(version);
    for name in data.jinja_filters() {
        if unknown(format!("{{{{ 1 | {name} }}}}"), ErrorKind::UnknownFilter) {
            env.add_filter(name.clone(), |v: Value, _args: Rest<Value>| v);
        }
    }
    for name in data.jinja_tests() {
        if unknown(format!("{{{{ 1 is {name} }}}}"), ErrorKind::UnknownTest) {
            env.add_test(name.clone(), |_v: Value, _args: Rest<Value>| false);
        }
    }
    for name in data.jinja_globals() {
        env.add_function(name.clone(), |_args: Rest<Value>| Value::UNDEFINED);
    }
}

fn parse(text: &str, kind: &str) -> Result<Value, Error> {
    let parsed: serde_json::Value = match kind {
        "json" => serde_json::from_str(text).map_err(|e| invalid(e.to_string()))?,
        _ if text.trim().is_empty() => serde_json::Value::Null,
        _ => serde_saphyr::from_str(text).map_err(|e| invalid(e.to_string()))?,
    };
    Ok(Value::from(Serde(parsed)))
}

fn invalid(message: String) -> Error {
    Error::new(ErrorKind::InvalidOperation, message)
}

fn to_json_text(value: Value) -> Result<Value, Error> {
    serde_json::to_string(&value)
        .map(Value::from_safe_string)
        .map_err(|e| invalid(e.to_string()))
}

/// `{% import_yaml "f" as x %}` after rewriting: parse the included text;
/// missing, empty or invalid → empty mapping.
fn salz_parse(text: String, kind: String) -> Value {
    match parse(&text, &kind) {
        Ok(v) if !v.is_none() => v,
        _ => Value::from(BTreeMap::<String, Value>::new()),
    }
}
