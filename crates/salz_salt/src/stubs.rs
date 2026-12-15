//! Stand-ins for the objects Salt passes to its Jinja templates.
//!
//! They make templates render without a master or minion: `pillar` is
//! empty, `grains` holds only the Salt version, `pillar.get(key, default)`
//! returns the default, and execution-module calls (`salt['cmd.run'](...)`)
//! return undefined.

use std::collections::BTreeMap;
use std::sync::Arc;

use minijinja::value::{Enumerator, Object, ObjectExt, ObjectRepr, Value, ValueKind};
use minijinja::{Error, ErrorKind, State};

/// Salt functions whose result salz can predict: they return their default
/// argument when the data is absent, as here.
const DEFAULT_RETURNING: &[&str] = &[
    "pillar.get",
    "grains.get",
    "config.get",
    "config.option",
    "defaults.get",
];

/// The default of a `get(key, default)` call: second positional argument or
/// `default=` keyword, else none.
pub(crate) fn default_arg(args: &[Value]) -> Value {
    default_arg_or(args, Value::from(()))
}

/// As [`default_arg`], with `fallback` when no default is given.
fn default_arg_or(args: &[Value], fallback: Value) -> Value {
    if let Some(default) = args.iter().filter(|a| !a.is_kwargs()).nth(1) {
        return default.clone();
    }
    args.iter()
        .filter(|a| a.is_kwargs())
        .filter_map(|kw| kw.get_attr("default").ok())
        .find(|v| !v.is_undefined())
        .unwrap_or(fallback)
}

/// `pillar`, `grains`, `opts`: a fixed mapping (usually empty) with
/// `.get(key, default)`.
#[derive(Debug, Default)]
pub(crate) struct Data(BTreeMap<String, Value>);

impl Data {
    /// The grains salz knows: the configured Salt version, as Salt's
    /// `saltversion` (`"3008.6"`) and `saltversioninfo` (`[3008, 6]`).
    pub(crate) fn version_grains(salt_tag: &str) -> Data {
        let info: Vec<Value> = salt_tag
            .split('.')
            .filter_map(|n| n.parse::<i64>().ok())
            .map(Value::from)
            .collect();
        Data(BTreeMap::from([
            ("saltversion".to_owned(), Value::from(salt_tag)),
            ("saltversioninfo".to_owned(), Value::from(info)),
        ]))
    }

    /// `.get(key, default)`: the value, else the default, else `fallback`.
    fn get(&self, args: &[Value], fallback: Value) -> Value {
        let key = args.iter().find(|a| !a.is_kwargs()).and_then(Value::as_str);
        match key.and_then(|k| self.0.get(k)) {
            Some(v) => v.clone(),
            None => default_arg_or(args, fallback),
        }
    }
}

impl Object for Data {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        self.0.get(key.as_str()?).cloned()
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        self.mapped_enumerator(|this| Box::new(this.0.keys().cloned().map(Value::from)))
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        args: &[Value],
    ) -> Result<Value, Error> {
        match method {
            "get" => Ok(self.get(args, Value::from(()))),
            _ => Err(Error::from(ErrorKind::UnknownMethod)),
        }
    }
}

/// `salt`: `salt['mod.fn']` and `salt.mod.fn` give a callable.
/// `grains.get` reads the same grains as the `grains` variable.
#[derive(Debug)]
pub(crate) struct SaltFunctions {
    pub(crate) grains: Arc<Data>,
}

impl Object for SaltFunctions {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        // A key that is not a string (often undefined, computed from data
        // salz does not have) still names some function: one returning
        // undefined.
        let Some(name) = key.as_str() else {
            return Some(self.function(String::new()));
        };
        Some(if name.contains('.') {
            self.function(name.to_owned())
        } else {
            Value::from_object(SaltModule {
                name: name.to_owned(),
                functions: self.clone(),
            })
        })
    }
}

impl SaltFunctions {
    fn function(self: &Arc<Self>, name: String) -> Value {
        Value::from_object(SaltFunction {
            name,
            grains: self.grains.clone(),
        })
    }
}

#[derive(Debug)]
struct SaltModule {
    name: String,
    functions: Arc<SaltFunctions>,
}

impl Object for SaltModule {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let function = key.as_str()?;
        Some(self.functions.function(format!("{}.{function}", self.name)))
    }
}

#[derive(Debug)]
struct SaltFunction {
    name: String,
    grains: Arc<Data>,
}

impl Object for SaltFunction {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn call(self: &Arc<Self>, _state: &mut State<'_, '_>, args: &[Value]) -> Result<Value, Error> {
        // Salt's getter functions default to '' (dict.get on `pillar`, `grains`
        // gives none).
        if self.name == "grains.get" {
            Ok(self.grains.get(args, Value::from("")))
        } else if DEFAULT_RETURNING.contains(&self.name.as_str()) {
            Ok(default_arg_or(args, Value::from("")))
        } else {
            Ok(Value::UNDEFINED)
        }
    }
}

/// Methods minijinja lacks: Python's (minijinja-contrib `pycompat`), plus
/// methods on undefined values chain (undefined; `.get` gives its default),
/// and mutating methods do nothing, since minijinja values are immutable.
pub(crate) fn unknown_method(
    state: &mut State<'_, '_>,
    value: &Value,
    method: &str,
    args: &[Value],
) -> Result<Value, Error> {
    if value.is_undefined() {
        return Ok(match method {
            "get" => default_arg(args),
            _ => Value::UNDEFINED,
        });
    }
    match (value.kind(), method) {
        (ValueKind::Map, "update") | (ValueKind::Seq, "append" | "extend" | "insert") => {
            Ok(Value::from(()))
        }
        (ValueKind::Map, "setdefault") => {
            let existing = args.first().and_then(|k| value.get_item(k).ok());
            Ok(match existing {
                Some(v) if !v.is_undefined() => v,
                _ => args.get(1).cloned().unwrap_or(Value::from(())),
            })
        }
        // Undefined arguments (data salz does not have) format as ''.
        (ValueKind::String, "format") if args.iter().any(Value::is_undefined) => {
            let args: Vec<Value> = args
                .iter()
                .map(|a| {
                    if a.is_undefined() {
                        Value::from("")
                    } else {
                        a.clone()
                    }
                })
                .collect();
            minijinja_contrib::pycompat::unknown_method_callback(state, value, method, &args)
        }
        _ => minijinja_contrib::pycompat::unknown_method_callback(state, value, method, args),
    }
}

/// A Salt Jinja global: callable with any arguments, returns undefined.
#[derive(Debug)]
pub(crate) struct UndefinedFunction;

impl Object for UndefinedFunction {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn call(self: &Arc<Self>, _state: &mut State<'_, '_>, _args: &[Value]) -> Result<Value, Error> {
        Ok(Value::UNDEFINED)
    }
}
