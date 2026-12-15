//! What the version rules need to know about the user's Salt setup.

use std::collections::BTreeSet;
use std::fmt;

use salz_salt::{RenderEnv, SaltVersion, extensions};

/// The Salt setup the version rules (301, 302) check against.
pub struct VersionContext {
    pub version: SaltVersion,
    /// Declared Salt extensions, as written in the configuration.
    pub extensions: Vec<String>,
    /// State modules from the project's `_states` directories.
    pub custom_modules: BTreeSet<String>,
    /// Renders the project's SLS files.
    pub render: RenderEnv,
    /// Modules provided by the declared extensions.
    from_extensions: BTreeSet<String>,
}

impl VersionContext {
    pub fn new(
        version: SaltVersion,
        extensions_declared: Vec<String>,
        custom_modules: BTreeSet<String>,
        render: RenderEnv,
    ) -> Self {
        let from_extensions = extensions_declared
            .iter()
            .filter_map(|e| extensions().modules_of(e))
            .flatten()
            .cloned()
            .collect();
        VersionContext {
            version,
            extensions: extensions_declared,
            custom_modules,
            render,
            from_extensions,
        }
    }

    /// Whether `module` comes from a declared extension or a custom module
    /// (and so is available whatever Salt core contains).
    pub(crate) fn outside_core(&self, module: &str) -> bool {
        self.custom_modules.contains(module) || self.from_extensions.contains(module)
    }
}

impl fmt::Debug for VersionContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VersionContext")
            .field("version", &self.version)
            .field("extensions", &self.extensions)
            .field("custom_modules", &self.custom_modules)
            .finish_non_exhaustive()
    }
}

/// Options for [`crate::lint_with`].
#[derive(Default, Clone, Copy)]
pub struct LintOptions<'a> {
    /// Enables the version rules; `None` skips them (no rendering).
    pub version: Option<&'a VersionContext>,
}
