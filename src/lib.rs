pub mod config;
pub mod fuzzy;
pub mod ipc;
pub mod logfile;
pub mod mcp;
pub mod path_complete;
pub mod search;
pub mod selection;
pub mod session;
pub mod snippet;
pub mod stdin;
pub mod zoom;

pub const APP_NAME: &str = "Nox";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");
