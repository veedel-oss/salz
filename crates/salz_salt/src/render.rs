//! The minijinja environment SLS files are rendered in.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};

use minijinja::value::{Kwargs, ObjectRepr, Rest, Serde, Value};
use minijinja::{AutoEscape, Environment, Error, ErrorKind, UndefinedBehavior};

use crate::stubs::{Data, SaltFunctions, UndefinedFunction};
use crate::{SaltVersion, version_data};

/// Instruction budget for one render; stops runaway loops.
const FUEL: u64 = 10_000_000;
/// Include/import/macro nesting limit; stops recursive includes early.
const RECURSION_LIMIT: usize = 64;

/// Renders SLS files of one project: templates are looked up in its file
/// roots, in order, as Salt does for the `base` environment.
/// Shared across threads; the environment is built on first use.
pub struct RenderEnv {
    project_root: PathBuf,
    file_roots: Vec<PathBuf>,
    version: SaltVersion,
    env: OnceLock<Environment<'static>>,
}

impl RenderEnv {
    /// One file root: the project root.
    pub fn new(root: PathBuf, version: SaltVersion) -> Self {
        Self::with_file_roots(root.clone(), vec![root], version)
    }

    /// Templates are searched in `file_roots`, in order. A file inside no
    /// file root is named relative to `project_root`.
    pub fn with_file_roots(
        project_root: PathBuf,
        file_roots: Vec<PathBuf>,
        version: SaltVersion,
    ) -> Self {
        RenderEnv {
            project_root,
            file_roots,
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
            .get_or_init(|| build_environment(&self.file_roots, self.version))
    }

    /// `path` relative to the first file root containing it, else to the
    /// project root, with `/` separators: the name relative imports are
    /// resolved against. Paths outside all of them keep their name.
    fn template_name(&self, path: &Path) -> String {
        let relative = self
            .file_roots
            .iter()
            .chain(std::iter::once(&self.project_root))
            .find_map(|root| relative_to(path, root));
        let relative = relative.unwrap_or_else(|| path.to_owned());
        let parts: Vec<String> = relative
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        parts.join("/")
    }
}

/// `path` relative to `root`, comparing as given and as absolute paths.
fn relative_to(path: &Path, root: &Path) -> Option<PathBuf> {
    path.strip_prefix(root)
        .ok()
        .map(Path::to_owned)
        .or_else(|| {
            let abs_path = lexical_absolute(path)?;
            let abs_root = lexical_absolute(root)?;
            abs_path.strip_prefix(abs_root).ok().map(Path::to_owned)
        })
}

/// `path` made absolute with `.` and `..` folded away, without touching the
/// filesystem (`std::path::absolute` keeps `..` on Unix).
fn lexical_absolute(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in std::path::absolute(path).ok()?.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    Some(out)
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

/// Read a template from the first of `roots` (canonical paths) that has it;
/// anything missing, unreadable or outside every root is an empty template.
fn load_template(roots: &[PathBuf], name: &str) -> String {
    let Some(relative) = normalize(name) else {
        return String::new();
    };
    roots
        .iter()
        .find_map(|root| match root.join(&relative).canonicalize() {
            Ok(path) if path.starts_with(root) && path.is_file() => Some(path),
            _ => None,
        })
        .map(|path| {
            std::fs::read_to_string(path)
                .unwrap_or_default()
                .replace("\r\n", "\n")
        })
        .unwrap_or_default()
}

fn build_environment(file_roots: &[PathBuf], version: SaltVersion) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Chainable);
    // Salt never auto-escapes; minijinja would JSON-escape `*.yaml` names.
    env.set_auto_escape_callback(|_| AutoEscape::None);
    env.set_fuel(Some(FUEL));
    env.set_recursion_limit(RECURSION_LIMIT);
    env.set_unknown_method_callback(crate::stubs::unknown_method);

    let roots: Vec<PathBuf> = file_roots
        .iter()
        .filter_map(|r| r.canonicalize().ok())
        .collect();
    env.set_loader(move |name| {
        let source = load_template(&roots, name);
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
    // Salt's yaml/json filters take options (`yaml(False)`,
    // `json(sort_keys=False)`); the text only feeds further rendering.
    env.add_filter(
        "yaml",
        |v: Value, _flow: Option<Value>, _options: Kwargs| to_json_text(v),
    );
    env.add_filter(
        "json",
        |v: Value, _indent: Option<Value>, _options: Kwargs| to_json_text(v),
    );
    env.add_filter("default", jinja_default);
    env.add_filter("traverse", traverse);
    env.add_test("callable", |v: Value| {
        v.as_object()
            .is_some_and(|o| matches!(o.repr(), ObjectRepr::Plain))
    });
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
            env.add_filter(name.clone(), pass_through);
        }
    }
    for name in data.jinja_tests() {
        if unknown(format!("{{{{ 1 is {name} }}}}"), ErrorKind::UnknownTest) {
            env.add_test(name.clone(), never);
        }
    }
    for name in data.jinja_globals() {
        env.add_global(name.clone(), Value::from_object(UndefinedFunction));
    }
}

// Stubs take keywords and up to three positional arguments (minijinja's
// `Rest` and `&[Value]` reject keywords; five parameters at most).
fn pass_through(
    value: Value,
    _a: Option<Value>,
    _b: Option<Value>,
    _c: Option<Value>,
    _kwargs: Kwargs,
) -> Value {
    value
}

fn never(
    _value: Value,
    _a: Option<Value>,
    _b: Option<Value>,
    _c: Option<Value>,
    _kwargs: Kwargs,
) -> bool {
    false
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

/// Jinja's `default(default_value='', boolean=False)`, keywords included
/// (minijinja's takes positional arguments only).
fn jinja_default(
    value: Value,
    default_value: Option<Value>,
    boolean: Option<Value>,
    kwargs: Kwargs,
) -> Result<Value, Error> {
    let fallback = match default_value {
        Some(v) => v,
        None => kwargs
            .get::<Option<Value>>("default_value")?
            .unwrap_or_else(|| Value::from("")),
    };
    let boolean = match boolean {
        Some(v) => Some(v),
        None => kwargs.get::<Option<Value>>("boolean")?,
    }
    .is_some_and(|v| v.is_true());
    kwargs.assert_all_used()?;
    Ok(if value.is_undefined() || (boolean && !value.is_true()) {
        fallback
    } else {
        value
    })
}

/// Salt's `traverse(data, key, default=None, delimiter=':')`: the value at a
/// delimited path of mapping keys and list indices, else the default.
fn traverse(
    value: Value,
    key: String,
    default: Option<Value>,
    delimiter: Option<String>,
    kwargs: Kwargs,
) -> Result<Value, Error> {
    let default = match default {
        Some(v) => v,
        None => kwargs
            .get::<Option<Value>>("default")?
            .unwrap_or(Value::from(())),
    };
    let delimiter = match delimiter {
        Some(d) => d,
        None => kwargs
            .get::<Option<String>>("delimiter")?
            .unwrap_or_else(|| ":".to_owned()),
    };
    let mut current = value;
    for part in key.split(delimiter.as_str()) {
        let index = match part.parse::<i64>() {
            Ok(i) if current.kind() == minijinja::value::ValueKind::Seq => Value::from(i),
            _ => Value::from(part),
        };
        match current.get_item(&index) {
            Ok(next) if !next.is_undefined() => current = next,
            _ => return Ok(default),
        }
    }
    Ok(current)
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
