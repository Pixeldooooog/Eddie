//! Launch-only DAP client. No attach, no arbitrary adapter commands and no
//! reverse requests. Each launch requires an expiring one-use approval.
mod children;
mod client;
mod config;
mod peer;
mod service;
#[cfg(test)]
mod tests;
use eddie_core::{
    tools::debug::{Breakpoint, Config, Session, Step},
    workspace::Ticket,
};
use serde::Deserialize;
pub use service::Service;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub ticket: Ticket,
    pub query: Action,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "action")]
pub enum Action {
    Discover,
    Preview { config: Config },
    Start { session: Session, config: Config },
    Run { session: Session, command: Command },
    Stop { session: Session },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "kind")]
pub enum Command {
    Poll,
    Breakpoints { points: Vec<Breakpoint> },
    Move { step: Step, stop: u32 },
    Inspect { stop: u32, query: Inspect },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "kind")]
pub enum Inspect {
    Stack { thread: Option<i64> },
    Scopes { frame: i64 },
    Variables { reference: i64, start: u32 },
    Evaluate { frame: i64, expression: String },
}
