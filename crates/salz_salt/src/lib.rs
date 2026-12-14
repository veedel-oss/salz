//! Salt knowledge for salz: per-version state data, extension list,
//! Jinja rendering with Salt stubs and state extraction.

mod data;
mod preprocess;

pub use data::{
    Extensions, SaltVersion, UnsupportedVersion, VersionData, canonical_package_name, extensions,
    version_data,
};
pub use preprocess::{Renderer, renderer_for, rewrite_salt_tags};
