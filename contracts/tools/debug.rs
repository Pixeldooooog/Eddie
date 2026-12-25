use crate::workspace::{Ticket, VERSION};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Adapter {
    Lldb,
    Delve,
    Python,
}
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Starting,
    Running,
    Stopped,
    Exited,
    Failed,
}
#[derive(Serialize, Deserialize, Clone, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub version: u8,
    pub ticket: Ticket,
    pub id: String,
    pub serial: u32,
    pub adapter: Adapter,
}
impl Session {
    pub fn owns(&self, ticket: &Ticket) -> bool {
        self.version == VERSION && !self.id.is_empty() && self.serial > 0 && &self.ticket == ticket
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Breakpoint {
    pub path: String,
    pub line: u32,
    pub condition: Option<String>,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Config {
    pub adapter: Adapter,
    pub program: String,
    pub cwd: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub stop_on_entry: bool,
    pub breakpoints: Vec<Breakpoint>,
}
#[derive(Serialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub id: i64,
    pub name: String,
    pub path: Option<String>,
    pub line: u32,
    pub column: u32,
}
#[derive(Serialize)]
pub struct Variable {
    pub name: String,
    pub value: String,
    pub kind: String,
    pub reference: i64,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Continue,
    Pause,
    Next,
    Into,
    Out,
}
impl Step {
    pub fn allowed(self, state: State) -> bool {
        if self == Self::Pause {
            state == State::Running
        } else {
            state == State::Stopped
        }
    }
}
