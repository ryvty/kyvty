//! Doza core: everything the launcher does, without any UI.

pub mod args;
pub mod assets;
pub mod auth;
pub mod crash;
pub mod download;
pub mod error;
pub mod http;
pub mod install;
pub mod instance;
pub mod java;
pub mod launch;
pub mod loaders;
pub mod logparse;
pub mod meta;
pub mod modrinth;
pub mod mods;
pub mod mrpack;
pub mod natives;
pub mod paths;
pub mod skins;

pub use error::{Error, Result};
pub use install::Core;
pub use paths::Paths;
