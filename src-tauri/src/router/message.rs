use eddie_core::{
    documents::{Edit, Encoding, Format, Mode},
    files::{Listing, Observe},
    workspace::{Location, Ticket},
};
use eddie_host::{files::operations::Operation, panels, recovery, search::Query, settings};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "camelCase",
    tag = "service",
    content = "args"
)]
pub enum Request {
    Workspace,
    Commands,
    Zoom {
        percent: u16,
    },
    ForgetRecord(eddie_host::privacy::Delete),
    DiagnosticReport,
    RecoveryCenter,
    Reconcile {
        ticket: Ticket,
        id: String,
    },
    Resources,
    Otto(eddie_host::otto::Request),
    Debug(eddie_host::debug::Request),
    Shell(eddie_core::panels::Launch),
    GitEdit(eddie_host::git::Edit),
    Lsp(eddie_host::lsp::Request),
    Symbols {
        ticket: Ticket,
        query: eddie_host::symbols::Query,
    },
    TextDiff {
        ticket: Ticket,
        original: String,
        local: String,
    },
    Changes(eddie_host::changes::Request),
    Git(eddie_host::git::Request),
    Locate(eddie_core::panels::Link),
    ReadExternal(eddie_core::panels::Link),
    Providers,
    Launch {
        config: eddie_core::panels::Launch,
        choose: bool,
    },
    Panel(panels::Action),
    Slice(eddie_host::files::large::Slice),
    NewWindow,
    FocusWindow {
        owner: String,
    },
    FinishWindow,
    Recovery(recovery::Action),
    ExportCopy {
        text: String,
        format: Format,
    },
    Save {
        edit: Edit,
    },
    SaveAs {
        location: Location,
        text: String,
        format: Format,
    },
    Stamp {
        location: Location,
    },
    Read {
        location: Location,
        mode: Mode,
        encoding: Option<Encoding>,
    },
    Mark {
        ticket: Ticket,
        lease: String,
        version: u32,
        dirty: bool,
    },
    Release {
        ticket: Ticket,
        lease: String,
    },
    SearchStart {
        ticket: Ticket,
        query: Query,
    },
    SearchNext {
        ticket: Ticket,
        id: String,
    },
    SearchCancel {
        ticket: Ticket,
        id: String,
    },
    FileOperation {
        ticket: Ticket,
        operation: Operation,
    },
    Directory(Listing),
    Watch {
        ticket: Ticket,
        known: Vec<Observe>,
        last: u32,
    },
    Settings {
        context: settings::Context,
        request: settings::Request,
    },
    Choose {
        #[serde(default)]
        discard: Vec<eddie_host::documents::Discard>,
        generation: u32,
        append: bool,
    },
    Close {
        #[serde(default)]
        discard: Vec<eddie_host::documents::Discard>,
        generation: u32,
    },
    Recent,
    Reopen {
        #[serde(default)]
        discard: Vec<eddie_host::documents::Discard>,
        generation: u32,
        id: String,
    },
    Trust {
        #[serde(default)]
        discard: Vec<eddie_host::documents::Discard>,
        ticket: Ticket,
        enabled: bool,
    },
}
