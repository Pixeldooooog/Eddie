//! Eddie's native workspace. Desktop integration belongs in the host.

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod catalog;
#[path = "../../../contracts/commands/mod.rs"]
pub mod commands;
pub mod trust;
#[path = "../../../contracts/workspace/mod.rs"]
pub mod workspace;
pub mod workspace_state;

#[path = "../../../contracts/files/mod.rs"]
pub mod files;

#[path = "../../../contracts/documents/mod.rs"]
pub mod documents;

#[path = "../../../contracts/panels/mod.rs"]
pub mod panels;

#[path = "../../../contracts/changes/mod.rs"]
pub mod changes;
#[path = "../../../contracts/diagnostics/mod.rs"]
pub mod diagnostics;
#[path = "../../../contracts/languages/mod.rs"]
pub mod languages;
#[path = "../../../contracts/otto/mod.rs"]
pub mod otto;
pub mod positions;
pub mod review;
#[path = "../../../contracts/tools/mod.rs"]
pub mod tools;
