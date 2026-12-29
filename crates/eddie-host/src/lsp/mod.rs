//! Language tools are local, trust-gated and requested by the user. Browsing never starts a server.
mod client;
mod document;
pub mod edits;
pub mod navigation;
mod negotiate;
pub mod peer;
mod rename;
mod service;
#[cfg(test)]
mod tests;
pub mod uri;

use crate::{executable::Environment, lifecycle::Sessions};
use eddie_core::{
    commands::{Fault, Result},
    languages::{pack, Discovery, Document, Lease, Tool},
    workspace::{Access, Ticket, VERSION},
};
use serde::Deserialize;
use serde_json::{json, Value};
pub use service::Service;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub ticket: Ticket,
    pub query: Action,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Discover {
        language: String,
    },
    Start {
        language: String,
    },
    ReleaseIdle {
        lease: Lease,
    },
    Stop {
        lease: Lease,
    },
    Sync {
        lease: Lease,
        doc: Document,
        saved: bool,
    },
    Close {
        lease: Lease,
        path: String,
        version: u32,
    },
    Edits {
        lease: Lease,
        query: edits::Query,
    },
    Navigate {
        lease: Lease,
        query: navigation::Query,
    },
    Diagnostics {
        lease: Lease,
        path: String,
        version: u32,
        pull: bool,
    },
}
pub fn discover(env: &Environment, language: &str) -> Result<Discovery> {
    let p = pack(language)?;
    let tool = |name: &Option<String>| {
        name.as_ref().map(|name| Tool {
            name: name.clone(),
            installed: env.resolve(name, None).is_ok(),
        })
    };
    Ok(Discovery {
        version: VERSION,
        language: language.into(),
        server: tool(&p.server),
        sdk: tool(&p.sdk),
        formatter: tool(&p.formatter),
        debugger: tool(&p.debugger),
    })
}
impl Service {
    pub fn run(
        &self,
        s: &Sessions,
        window: &str,
        review: &crate::changes::Service,
        request: Request,
    ) -> Result<Value> {
        let Request { ticket, query } = request;
        if let Action::Discover { language } = query {
            s.grant(window, &ticket, Access::Browse)?;
            return Ok(json!(discover(
                &Environment::for_window(s, window)?,
                &language
            )?));
        }
        let grant = s.grant(window, &ticket, Access::Execute)?;
        let g = &grant;
        match query {
            Action::Discover { .. } => Err(Fault::Invalid),
            Action::Start { language } => {
                let spec = pack(&language)?;
                let name = spec.server.as_deref().ok_or(Fault::Unsupported)?;
                let env = Environment::for_window(s, window)?;
                let mut command = env.tool(g, name, &spec.args)?;
                Ok(json!(self.start(g, name, &spec.args, &mut command)?))
            }
            Action::ReleaseIdle { lease } => {
                self.release_idle(g, &lease)?;
                Ok(json!(true))
            }
            Action::Stop { lease } => {
                self.stop(g, &lease)?;
                Ok(json!(true))
            }
            Action::Sync { lease, doc, saved } => self.with(g, &lease, |c| {
                c.sync(doc, saved)?;
                Ok(json!(true))
            }),
            Action::Close {
                lease,
                path,
                version,
            } => self.with(g, &lease, |c| {
                c.close(&path, version)?;
                Ok(json!(true))
            }),
            Action::Edits { lease, query } => {
                let edit = s.grant(window, &ticket, Access::Edit)?;
                self.with(g, &lease, |c| c.edits(&edit, review, query))
            }
            Action::Navigate { lease, query } => self.with(g, &lease, |c| c.navigate(query)),
            Action::Diagnostics {
                lease,
                path,
                version,
                pull,
            } => self.with(g, &lease, |c| c.diagnostics(&path, version, pull)),
        }
    }
}
