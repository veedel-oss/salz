//! Configuration, file discovery and rule selection for salz.

mod config;
mod files;
mod resolver;

pub use config::{ConfigError, SALT_LINT, SALZ_TOML, Settings, discover_config, load_config};
pub use files::collect_files;
pub use resolver::{Overrides, Resolver};
