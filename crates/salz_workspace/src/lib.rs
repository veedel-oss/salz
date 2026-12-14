//! Configuration, file discovery and rule selection for salz.

mod config;
mod custom_states;
mod files;
mod resolver;

pub use config::{ConfigError, SALT_LINT, SALZ_TOML, Settings, discover_config, load_config};
pub use custom_states::discover_custom_modules;
pub use files::collect_files;
pub use resolver::{Overrides, Resolver};
