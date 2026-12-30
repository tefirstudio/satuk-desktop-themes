#![forbid(unsafe_code)]

pub mod cli;
pub mod export;
pub mod import;
pub mod locale;
pub mod preset;
pub mod profiles;
pub mod resolve;
pub mod store;
pub mod tokens;

pub const NAME: &str = "satuk-themes";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SCHEMA: u32 = preset::SCHEMA;
