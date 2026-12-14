//! Salt knowledge for salz: per-version state data, extension list,
//! Jinja rendering with Salt stubs and state extraction.

mod data;

pub use data::{
    Extensions, SaltVersion, UnsupportedVersion, VersionData, canonical_package_name, extensions,
    version_data,
};
