//! Configuration, file discovery and rule selection for salz.

mod config;

pub use config::{ConfigError, Settings, discover_config, load_config};
