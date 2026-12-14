//! Stand-ins for the objects Salt passes to its Jinja templates.
//!
//! They make templates render without a master or minion: `pillar` and
//! `grains` are empty, `pillar.get(key, default)` returns the default, and
//! execution-module calls (`salt['cmd.run'](...)`) return undefined.

use std::sync::Arc;

use minijinja::value::{Enumerator, Object, ObjectRepr, Value};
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
    if let Some(default) = args.iter().filter(|a| !a.is_kwargs()).nth(1) {
        return default.clone();
    }
    args.iter()
        .filter(|a| a.is_kwargs())
        .filter_map(|kw| kw.get_attr("default").ok())
        .find(|v| !v.is_undefined())
        .unwrap_or(Value::from(()))
}

/// `pillar`, `grains`, `opts`: an empty mapping with `.get()`.
#[derive(Debug)]
pub(crate) struct EmptyData;

impl Object for EmptyData {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, _key: &Value) -> Option<Value> {
        None
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Empty
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        args: &[Value],
    ) -> Result<Value, Error> {
        match method {
            "get" => Ok(default_arg(args)),
            _ => Err(Error::from(ErrorKind::UnknownMethod)),
        }
    }
}

/// `salt`: `salt['mod.fn']` and `salt.mod.fn` give a callable.
#[derive(Debug)]
pub(crate) struct SaltFunctions;

impl Object for SaltFunctions {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let name = key.as_str()?;
        Some(if name.contains('.') {
            Value::from_object(SaltFunction(name.to_owned()))
        } else {
            Value::from_object(SaltModule(name.to_owned()))
        })
    }
}

#[derive(Debug)]
struct SaltModule(String);

impl Object for SaltModule {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let function = key.as_str()?;
        Some(Value::from_object(SaltFunction(format!(
            "{}.{function}",
            self.0
        ))))
    }
}

#[derive(Debug)]
struct SaltFunction(String);

impl Object for SaltFunction {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn call(self: &Arc<Self>, _state: &mut State<'_, '_>, args: &[Value]) -> Result<Value, Error> {
        if DEFAULT_RETURNING.contains(&self.0.as_str()) {
            Ok(default_arg(args))
        } else {
            Ok(Value::UNDEFINED)
        }
    }
}
