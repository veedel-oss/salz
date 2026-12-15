//! States of an SLS file: render, parse the YAML, collect state declarations.

use std::fmt;
use std::path::Path;

use serde_json::Value as Yaml;

use crate::{RenderEnv, Renderer, renderer_for, rewrite_salt_tags};

/// One state declaration: `<id>: {<module>.<function>: …}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRef {
    pub id: String,
    pub module: String,
    /// `None` for the short form without a function (`pkg:` with no bare
    /// string in its list).
    pub function: Option<String>,
}

/// Why a file's states could not be extracted.
#[derive(Debug)]
pub enum RenderError {
    /// A `#!` renderer other than Jinja/YAML; carries the shebang.
    Unsupported(String),
    Jinja(String),
    Yaml(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::Unsupported(shebang) => write!(f, "unsupported renderer {shebang}"),
            RenderError::Jinja(msg) => write!(f, "jinja: {msg}"),
            RenderError::Yaml(msg) => write!(f, "yaml: {msg}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Render `source` (the normalised text of the SLS file at `path`) and
/// return its state declarations, ordered by state ID, then module.
pub fn extract_states(
    path: &Path,
    source: &str,
    env: &RenderEnv,
) -> Result<Vec<StateRef>, RenderError> {
    let rendered = match renderer_for(source) {
        Renderer::Unsupported(shebang) => return Err(RenderError::Unsupported(shebang)),
        Renderer::Yaml => blank_shebang(source),
        Renderer::JinjaYaml => env
            .render(path, &rewrite_salt_tags(&blank_shebang(source)))
            .map_err(|e| RenderError::Jinja(error_chain(&e)))?,
    };
    if rendered
        .lines()
        .all(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
    {
        return Ok(Vec::new());
    }
    let document: Yaml =
        serde_saphyr::from_str(&rendered).map_err(|e| RenderError::Yaml(e.to_string()))?;
    let mut states = Vec::new();
    collect(&document, &mut states);
    Ok(states)
}

/// The shebang line is a renderer directive, not template text.
/// The error and its causes, outermost first: an error in an included
/// template names the include, its source names the actual problem.
fn error_chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(e) = cause {
        text.push_str(": ");
        text.push_str(&e.to_string());
        cause = e.source();
    }
    text
}

fn blank_shebang(source: &str) -> String {
    if source.starts_with("#!") {
        match source.find('\n') {
            Some(end) => source[end..].to_owned(),
            None => String::new(),
        }
    } else {
        source.to_owned()
    }
}

fn collect(document: &Yaml, states: &mut Vec<StateRef>) {
    let Yaml::Object(top) = document else {
        return;
    };
    for (id, body) in top {
        match id.as_str() {
            "include" | "exclude" => {}
            "extend" => collect(body, states),
            _ => collect_declarations(id, body, states),
        }
    }
}

fn collect_declarations(id: &str, body: &Yaml, states: &mut Vec<StateRef>) {
    let Yaml::Object(declarations) = body else {
        return;
    };
    for (key, value) in declarations {
        if key.starts_with("__") {
            continue;
        }
        let (module, function) = match key.split_once('.') {
            Some((module, function)) => (module.to_owned(), Some(function.to_owned())),
            None => (key.clone(), first_bare_string(value)),
        };
        states.push(StateRef {
            id: id.to_owned(),
            module,
            function,
        });
    }
}

fn first_bare_string(value: &Yaml) -> Option<String> {
    let Yaml::Array(items) = value else {
        return None;
    };
    items
        .iter()
        .find_map(|item| item.as_str().map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::Instant;

    use super::*;
    use crate::SaltVersion;

    struct Fixture {
        dir: tempfile::TempDir,
    }

    impl Fixture {
        fn new() -> Self {
            Fixture {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn write(&self, name: &str, content: &str) -> &Self {
            let path = self.dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
            self
        }

        fn env(&self) -> RenderEnv {
            RenderEnv::new(self.dir.path().to_owned(), SaltVersion::V3008)
        }

        fn states(&self, name: &str, source: &str) -> Result<Vec<StateRef>, RenderError> {
            extract_states(&self.dir.path().join(name), source, &self.env())
        }

        /// An environment whose file roots are `roots`, relative to the
        /// fixture directory.
        fn roots_env(&self, roots: &[&str]) -> RenderEnv {
            let top = self.dir.path().to_owned();
            let roots = roots.iter().map(|r| top.join(r)).collect();
            RenderEnv::with_file_roots(top, roots, SaltVersion::V3008)
        }

        fn rooted_ids(&self, roots: &[&str], name: &str, source: &str) -> Vec<String> {
            let path = self.dir.path().join(name);
            extract_states(&path, source, &self.roots_env(roots))
                .unwrap()
                .into_iter()
                .map(|s| s.id)
                .collect()
        }
    }

    fn state(id: &str, module: &str, function: Option<&str>) -> StateRef {
        StateRef {
            id: id.into(),
            module: module.into(),
            function: function.map(Into::into),
        }
    }

    fn states(source: &str) -> Vec<StateRef> {
        Fixture::new().states("a.sls", source).unwrap()
    }

    #[test]
    fn literal_state() {
        assert_eq!(
            states("vim:\n  pkg.installed: []\n"),
            [state("vim", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn short_form_function_from_list() {
        assert_eq!(
            states("vim:\n  pkg:\n    - installed\n    - version: 1\n"),
            [state("vim", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn module_without_function() {
        assert_eq!(
            states("vim:\n  pkg:\n    - version: 1\n"),
            [state("vim", "pkg", None)]
        );
    }

    #[test]
    fn several_states_under_one_id() {
        assert_eq!(
            states("/etc/x:\n  file.managed: []\n  cmd.run:\n    - name: x\n"),
            [
                state("/etc/x", "cmd", Some("run")),
                state("/etc/x", "file", Some("managed")),
            ]
        );
    }

    #[test]
    fn extend_states_included() {
        assert_eq!(
            states("extend:\n  vim:\n    pkg.installed:\n      - version: 2\n"),
            [state("vim", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn include_and_exclude_skipped() {
        assert_eq!(
            states("include:\n  - web\nexclude:\n  - id: x\nvim:\n  pkg.removed: []\n"),
            [state("vim", "pkg", Some("removed"))]
        );
    }

    #[test]
    fn dunder_keys_skipped() {
        assert_eq!(
            states("vim:\n  __env__: base\n  __sls__: a\n  pkg.installed: []\n"),
            [state("vim", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn loop_over_literal_list_generates_states() {
        let src = "{% for name in ['a', 'b'] %}\n{{ name }}:\n  docker_container.running: []\n{% endfor %}\n";
        assert_eq!(
            states(src),
            [
                state("a", "docker_container", Some("running")),
                state("b", "docker_container", Some("running")),
            ]
        );
    }

    #[test]
    fn pillar_get_returns_default() {
        let src = "{% set pkgs = pillar.get('pkgs', ['vim']) %}\n\
                   {% set svc = salt['pillar.get']('svc:name', 'nginx') %}\n\
                   {% for p in pkgs %}{{ p }}:\n  pkg.installed: []\n{% endfor %}\n\
                   {{ svc }}:\n  service.running: []\n\
                   {% if grains['os'] == 'Debian' %}deb:\n  pkg.installed: []\n{% endif %}\n";
        assert_eq!(
            states(src),
            [
                state("nginx", "service", Some("running")),
                state("vim", "pkg", Some("installed")),
            ]
        );
    }

    #[test]
    fn salt_call_is_harmless() {
        let src = "{% set x = salt['cmd.run']('id') %}{% set y = salt.network.ip_addrs() %}\n\
                   a{{ x }}{{ y }}:\n  test.nop: []\n";
        assert_eq!(states(src), [state("a", "test", Some("nop"))]);
    }

    #[test]
    fn unknown_salt_filter_passes_through() {
        let src = "{{ 'a' | to_bool }}{{ 'b' | yaml_encode }}:\n  test.nop: []\n\
                   {% if 'x' is match('x') %}no:\n  test.nop: []\n{% endif %}\n";
        assert_eq!(states(src), [state("ab", "test", Some("nop"))]);
    }

    #[test]
    fn builtin_filters_keep_their_behaviour() {
        let src = "{{ ['b', 'a', 'b'] | unique | join('-') }}:\n  test.nop: []\n";
        assert_eq!(states(src), [state("b-a", "test", Some("nop"))]);
    }

    #[test]
    fn import_yaml_relative_to_template() {
        let fx = Fixture::new();
        fx.write("web/defaults.yaml", "name: {{ 'nginx' }}\n");
        let src = "{% import_yaml './defaults.yaml' as d %}\n{{ d.name }}:\n  pkg.installed: []\n";
        assert_eq!(
            fx.states("web/init.sls", src).unwrap(),
            [state("nginx", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn load_yaml_block() {
        let src = "{% load_yaml as d %}\nname: apache\n{% endload %}\n{{ d.name }}:\n  pkg.installed: []\n";
        assert_eq!(states(src), [state("apache", "pkg", Some("installed"))]);
    }

    #[test]
    fn from_map_jinja_import() {
        let fx = Fixture::new();
        fx.write(
            "web/map.jinja",
            "{% set web = {'pkg': 'httpd'} %}{% macro svc(n) %}{{ n }}-svc{% endmacro %}",
        );
        let src = "{% from 'web/map.jinja' import web, svc with context %}\n\
                   {{ web.pkg }}:\n  pkg.installed: []\n{{ svc('x') }}:\n  service.running: []\n";
        assert_eq!(
            fx.states("web/init.sls", src).unwrap(),
            [
                state("httpd", "pkg", Some("installed")),
                state("x-svc", "service", Some("running")),
            ]
        );
    }

    #[test]
    fn salt_url_and_template_variables() {
        let fx = Fixture::new();
        fx.write("web/map.jinja", "{% set name = 'from-map' %}");
        let src = "{% from 'salt://web/map.jinja' import name %}\n\
                   {{ name }}-{{ tpldir }}-{{ sls }}-{{ slspath }}-{{ saltenv }}:\n  test.nop: []\n";
        assert_eq!(
            fx.states("web/init.sls", src).unwrap(),
            [state("from-map-web-web-web-base", "test", Some("nop"))]
        );
    }

    #[test]
    fn missing_import_renders_empty() {
        let src = "{% import_yaml 'nope.yaml' as d %}{% include 'nope.sls' %}\n\
                   a{{ d.x }}:\n  test.nop: []\n";
        assert_eq!(states(src), [state("a", "test", Some("nop"))]);
    }

    #[test]
    fn py_shebang_is_unsupported_error() {
        let err = Fixture::new()
            .states("a.sls", "#!py\ndef run():\n    return {}\n")
            .unwrap_err();
        assert_eq!(err.to_string(), "unsupported renderer #!py");
    }

    #[test]
    fn yaml_shebang_skips_jinja() {
        assert_eq!(
            states("#!yaml\n'{{ x }}':\n  test.nop: []\n"),
            [state("{{ x }}", "test", Some("nop"))]
        );
    }

    #[test]
    fn invalid_yaml_is_yaml_error() {
        let err = Fixture::new().states("a.sls", "a: [\n").unwrap_err();
        assert!(matches!(err, RenderError::Yaml(_)), "{err}");
        assert!(err.to_string().starts_with("yaml: "));
    }

    #[test]
    fn jinja_syntax_error_is_jinja_error() {
        let err = Fixture::new().states("a.sls", "{% if %}\n").unwrap_err();
        assert!(matches!(err, RenderError::Jinja(_)), "{err}");
        assert!(err.to_string().starts_with("jinja: "));
    }

    #[test]
    fn non_mapping_yaml_yields_no_states() {
        for src in [
            "",
            "# only a comment\n",
            "- a\n- b\n",
            "just text\n",
            "a: 1\n",
        ] {
            assert_eq!(states(src), [], "{src:?}");
        }
    }

    #[test]
    fn recursive_include_is_render_error() {
        let fx = Fixture::new();
        fx.write("a.sls", "{% include 'b.sls' %}");
        fx.write("b.sls", "{% include 'a.sls' %}");
        let err = fx.states("a.sls", "{% include 'b.sls' %}").unwrap_err();
        assert!(matches!(err, RenderError::Jinja(_)), "{err}");
    }

    const IMPORT_X: &str = "{% from 'm.jinja' import x %}\n{{ x }}:\n  pkg.installed: []\n";

    #[test]
    fn file_roots_first_root_wins() {
        let fx = Fixture::new();
        fx.write("a/m.jinja", "{% set x = 'one' %}");
        fx.write("b/m.jinja", "{% set x = 'two' %}");
        assert_eq!(fx.rooted_ids(&["a", "b"], "a.sls", IMPORT_X), ["one"]);
    }

    #[test]
    fn import_found_in_later_root() {
        let fx = Fixture::new();
        fx.write("b/m.jinja", "{% set x = 'two' %}");
        assert_eq!(fx.rooted_ids(&["a", "b"], "a.sls", IMPORT_X), ["two"]);
    }

    #[test]
    fn file_roots_name_files_relative_to_their_root() {
        let fx = Fixture::new();
        let src = "{{ sls }}-{{ tpldir }}:\n  pkg.installed: []\n";
        assert_eq!(
            fx.rooted_ids(&["salt"], "salt/nginx/init.sls", src),
            ["nginx-nginx"]
        );
    }

    #[test]
    fn dot_dot_path_named_from_its_root() {
        let fx = Fixture::new();
        fx.write("salt/nginx/map.jinja", "{% set x = 'web' %}");
        let src = "{% from './map.jinja' import x %}\n{{ x }}-{{ sls }}:\n  pkg.installed: []\n";
        assert_eq!(
            fx.rooted_ids(&["salt"], "docs/../salt/nginx/init.sls", src),
            ["web-nginx"]
        );
    }

    #[test]
    fn relative_import_inside_a_root() {
        let fx = Fixture::new();
        fx.write("salt/nginx/map.jinja", "{% set x = 'web' %}");
        let src = "{% from './map.jinja' import x %}\n{{ x }}:\n  pkg.installed: []\n";
        assert_eq!(
            fx.rooted_ids(&["salt"], "salt/nginx/init.sls", src),
            ["web"]
        );
    }

    #[test]
    fn file_roots_confine_each_root() {
        let fx = Fixture::new();
        fx.write("secret.jinja", "{% set leaked = 'yes' %}");
        let src =
            "{% from '../secret.jinja' import leaked %}\nx{{ leaked }}:\n  pkg.installed: []\n";
        assert_eq!(fx.rooted_ids(&["salt"], "salt/a.sls", src), ["x"]);
    }

    #[test]
    fn file_outside_roots_named_from_project_root() {
        let fx = Fixture::new();
        let src = "{{ sls }}:\n  pkg.installed: []\n";
        assert_eq!(fx.rooted_ids(&["salt"], "other/x.sls", src), ["other.x"]);
    }

    #[test]
    fn overlapping_roots_first_one_names_the_file() {
        let fx = Fixture::new();
        let src = "{{ sls }}:\n  pkg.installed: []\n";
        assert_eq!(
            fx.rooted_ids(&[".", "salt"], "salt/nginx/init.sls", src),
            ["salt.nginx"]
        );
    }

    fn ids(source: &str) -> Vec<String> {
        states(source).into_iter().map(|s| s.id).collect()
    }

    #[test]
    fn yaml_and_json_filters_accept_options() {
        let src = "{% set d = {'a': 1} %}\
                   {{ 'x' if d | yaml(False) else 'y' }}{{ 'z' if d | json(sort_keys=False) else 'w' }}:\n  \
                   pkg.installed: []\n";
        assert_eq!(ids(src), ["xz"]);
    }

    #[test]
    fn default_filter_boolean_keyword() {
        let src = "{{ '' | default('web', boolean=True) }}-{{ '' | default('db') }}x:\n  pkg.installed: []\n";
        assert_eq!(ids(src), ["web-x"]);
    }

    #[test]
    fn salt_getters_default_to_empty_string() {
        let src = "{{ salt['config.get']('x') | length }}-{{ salt['pillar.get']('y') ~ 'a' }}\
                   {{ salt['grains.get']('nope') ~ 'b' }}:\n  pkg.installed: []\n";
        assert_eq!(ids(src), ["0-ab"]);
    }

    #[test]
    fn salt_with_undefined_key_is_callable() {
        let src = "{% set m = {}.method %}{% set v = salt[m]('q', default=[], x=1) %}\
                   web{{ v }}:\n  pkg.installed: []\n";
        assert_eq!(ids(src), ["web"]);
    }

    #[test]
    fn salt_stubs_take_keyword_arguments() {
        let src = "{{ 'web' | regex_escape(flags=1) }}{{ 'x' if not ('a' is match('b', flags=1)) }}\
                   {{ ifelse('a', 1, default=2) }}:\n  pkg.installed: []\n";
        assert_eq!(ids(src), ["webx"]);
    }

    #[test]
    fn traverse_filter_follows_colon_paths() {
        let src = "{% set d = {'values': {'sources': ['a']}} %}\
                   {{ (d | traverse('values:sources'))[0] }}{{ d | traverse('values:nope', 'x') }}\
                   {{ [1, 2] | traverse('1') }}{{ d | traverse('values/sources/0', delimiter='/') }}:\n  \
                   pkg.installed: []\n";
        assert_eq!(ids(src), ["ax2a"]);
    }

    #[test]
    fn format_with_undefined_arguments() {
        let src = "{% set d = {} %}{{ '{0}web{1}'.format(d.cmd, d.dir) }}{{ 'x{}'.format(d.a) }}:\n  \
                   pkg.installed: []\n";
        assert_eq!(ids(src), ["webx"]);
    }

    #[test]
    fn callable_test() {
        let src = "{{ 'c' if salt['status.time'] is callable else 'n' }}\
                   {{ 'c' if 1 is callable else 'n' }}{{ 'c' if {} is callable else 'n' }}:\n  \
                   pkg.installed: []\n";
        assert_eq!(ids(src), ["cnn"]);
    }

    #[test]
    fn version_grains_follow_configured_version() {
        let src = "{% if grains['saltversioninfo'] >= [3008] %}\n\
                   new:\n  a.b: []\n\
                   {% else %}\n\
                   old:\n  c.d: []\n\
                   {% endif %}\n\
                   {% if grains.get('saltversioninfo', [0])[0] == 3008\n   \
                      and salt['grains.get']('saltversion', '') == '3008.6'\n   \
                      and grains.saltversion == '3008.6' %}\n\
                   both:\n  e.f: []\n\
                   {% endif %}\n";
        assert_eq!(
            states(src),
            vec![state("both", "e", Some("f")), state("new", "a", Some("b"))]
        );
        let fx = Fixture::new();
        let env = RenderEnv::new(fx.dir.path().to_owned(), SaltVersion::V3006);
        let old = extract_states(&fx.dir.path().join("a.sls"), src, &env).unwrap();
        assert_eq!(old, vec![state("old", "c", Some("d"))]);
    }

    #[test]
    fn methods_on_undefined_values_chain() {
        let src = "{% set os = salt['grains.filter_by']({'Debian': {'pkg': 'n'}}) %}\
                   {% for k, v in os.items() %}{{ k }}:\n  bad.state: []\n{% endfor %}\
                   {{ os.get('pkg', 'nginx') }}{{ os.keys() }}:\n  pkg.installed: []\n";
        assert_eq!(states(src), vec![state("nginx", "pkg", Some("installed"))]);
    }

    #[test]
    fn mutating_methods_are_no_ops() {
        let src = "{% set d = {'pkg': 'nginx'} %}{% do d.update({'pkg': 'x'}) %}\
                   {% set l = [] %}{% do l.append(1) %}{% do l.extend([2]) %}\
                   {% do l.insert(0, 3) %}\
                   {{ d.setdefault('pkg', 'apache') }}-{{ d.setdefault('svc', 'web') }}:\n  \
                   pkg.installed: []\n";
        assert_eq!(
            states(src),
            vec![state("nginx-web", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn imported_files_with_lone_carriage_returns() {
        let fx = Fixture::new();
        fx.write("d.yaml", "{%- set n = 'web' -%}\rname: {{ n }}\rkind: x\r");
        fx.write("m.jinja", "{%- macro m() -%}\rok\r{%- endmacro -%}\r");
        let src = "{% import_yaml 'd.yaml' as d %}{% from 'm.jinja' import m %}\n\
                   {{ d.name }}-{{ d.kind }}-{{ m() }}:\n  pkg.installed: []\n";
        assert_eq!(
            fx.states("a.sls", src).unwrap(),
            vec![state("web-x-ok", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn imported_yaml_is_not_escaped() {
        let fx = Fixture::new();
        fx.write("d.yaml", "name: {{ 'web' }}-{{ 'a<b' }}\n");
        let src = "{% import_yaml 'd.yaml' as d %}\n{{ d.name }}:\n  pkg.installed: []\n";
        assert_eq!(
            fx.states("a.sls", src).unwrap(),
            vec![state("web-a<b", "pkg", Some("installed"))]
        );
    }

    #[test]
    fn nested_render_error_names_the_cause() {
        let fx = Fixture::new();
        fx.write("m.jinja", "ok\n{{ 'a' ~ 1 | no_such_filter }}\n");
        let err = fx.states("a.sls", "{% include 'm.jinja' %}").unwrap_err();
        let text = err.to_string();
        assert!(text.contains("m.jinja"), "{text}");
        assert!(text.contains("no_such_filter"), "{text}");
    }

    #[test]
    fn self_import_yaml_is_render_error() {
        let fx = Fixture::new();
        fx.write("self.yaml", "{% import_yaml 'self.yaml' as x %}\na: 1\n");
        let src = "{% import_yaml 'self.yaml' as x %}\nweb:\n  pkg.installed: []\n";
        let err = fx.states("a.sls", src).unwrap_err();
        assert!(matches!(err, RenderError::Jinja(_)), "{err}");
    }

    #[test]
    fn import_yaml_cycle_is_render_error() {
        let fx = Fixture::new();
        fx.write("y1.yaml", "{% import_yaml 'y2.yaml' as y %}\na: 1\n");
        fx.write("y2.yaml", "{% import_json 'y1.yaml' as y %}\nb: 1\n");
        let src = "{% import_yaml 'y1.yaml' as x %}\nweb:\n  pkg.installed: []\n";
        let err = fx.states("a.sls", src).unwrap_err();
        assert!(matches!(err, RenderError::Jinja(_)), "{err}");
    }

    #[test]
    fn imports_share_the_fuel_limit() {
        let fx = Fixture::new();
        fx.write(
            "heavy.yaml",
            "{% for i in range(3000) %}{% for j in range(1000) %}{% endfor %}{% endfor %}x: 1\n",
        );
        let src = "{% for n in range(30) %}{% import_yaml 'heavy.yaml' as h %}{% endfor %}\n\
                   web:\n  pkg.installed: []\n";
        let start = Instant::now();
        let err = fx.states("a.sls", src).unwrap_err();
        assert!(matches!(err, RenderError::Jinja(_)), "{err}");
        assert!(start.elapsed().as_secs_f64() < 1.0, "{:?}", start.elapsed());
    }

    #[test]
    fn runaway_loop_hits_fuel_limit() {
        let src =
            "{% for i in range(100000) %}{% for j in range(100000) %}{% endfor %}{% endfor %}";
        let start = Instant::now();
        let err = Fixture::new().states("a.sls", src).unwrap_err();
        assert!(matches!(err, RenderError::Jinja(_)), "{err}");
        assert!(start.elapsed().as_secs_f64() < 1.0, "{:?}", start.elapsed());
    }

    #[test]
    fn template_outside_root_is_missing() {
        let outer = tempfile::tempdir().unwrap();
        fs::write(
            outer.path().join("secret.jinja"),
            "{% set leaked = 'yes' %}",
        )
        .unwrap();
        let root = outer.path().join("root");
        fs::create_dir(&root).unwrap();
        let env = RenderEnv::new(root.clone(), SaltVersion::V3008);
        for name in ["../secret.jinja", "./../secret.jinja", "/etc/hostname"] {
            let src = format!(
                "{{% from '{name}' import leaked %}}\nx{{{{ leaked }}}}:\n  test.nop: []\n"
            );
            assert_eq!(
                extract_states(&root.join("a.sls"), &src, &env).unwrap(),
                [state("x", "test", Some("nop"))],
                "{name}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_out_of_root_is_missing() {
        let outer = tempfile::tempdir().unwrap();
        fs::write(
            outer.path().join("secret.jinja"),
            "{% set leaked = 'yes' %}",
        )
        .unwrap();
        let root = outer.path().join("root");
        fs::create_dir(&root).unwrap();
        std::os::unix::fs::symlink(outer.path().join("secret.jinja"), root.join("link.jinja"))
            .unwrap();
        let env = RenderEnv::new(root.clone(), SaltVersion::V3008);
        let src = "{% from 'link.jinja' import leaked %}\nx{{ leaked }}:\n  test.nop: []\n";
        assert_eq!(
            extract_states(&root.join("a.sls"), src, &env).unwrap(),
            [state("x", "test", Some("nop"))]
        );
    }

    #[test]
    fn path_outside_root_still_renders() {
        let env = RenderEnv::new("/nonexistent-root".into(), SaltVersion::V3006);
        let found = extract_states(Path::new("other/a.sls"), "a:\n  test.nop: []\n", &env).unwrap();
        assert_eq!(found, [state("a", "test", Some("nop"))]);
    }
}
