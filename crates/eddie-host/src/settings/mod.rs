mod files;
mod transaction;
use crate::{
    lifecycle::{Grant, Sessions},
    lock, opaque,
};
use eddie_core::{
    catalog::{catalog, commands, resolve, Definition, Layers, Scope, Settings},
    commands::{Fault, Result},
    workspace::{Access, Ticket},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};
use transaction::Pending;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "action")]
pub enum Request {
    Inspect,
    Preview {
        scope: Scope,
        key: String,
        value: Option<Value>,
    },
    Apply {
        token: String,
    },
    Undo {
        token: String,
    },
}
#[derive(Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub ticket: Option<Ticket>,
    pub generation: u32,
}

pub struct Service {
    home: PathBuf,
    overrides: Layers,
    pending: Mutex<HashMap<String, Pending>>,
}

impl Service {
    pub fn new(home: PathBuf, overrides: Layers) -> Self {
        Self {
            home,
            overrides,
            pending: Mutex::default(),
        }
    }
    pub fn desktop(home: PathBuf) -> Self {
        let mut environment = Settings::new();
        let mut arguments = Settings::new();
        if let Some(theme) = std::env::var_os("EDDIE_THEME") {
            environment.insert("window.theme".into(), json!(theme.to_string_lossy()));
        }
        for arg in std::env::args().skip(1) {
            if let Some(theme) = arg.strip_prefix("--theme=") {
                arguments.insert("window.theme".into(), json!(theme));
            }
        }
        Self::new(
            home,
            vec![
                (Scope::Environment, environment),
                (Scope::Argument, arguments),
            ],
        )
    }
    fn grant(&self, sessions: &Sessions, window: &str, context: &Context) -> Result<Option<Grant>> {
        let state = sessions.current(window)?;
        if state.generation != context.generation {
            return Err(Fault::Expired);
        }
        let Some(ticket) = &context.ticket else {
            return Ok(None);
        };
        let root = eddie_core::trust::authorize(&state, window, ticket, Access::Browse)?;
        if !root.trusted || root.single_file {
            return Ok(None);
        }
        sessions.grant(window, ticket, Access::Edit).map(Some)
    }
    pub fn run(
        &self,
        sessions: &Sessions,
        window: &str,
        context: Context,
        request: Request,
    ) -> Result<Value> {
        let mut pending = lock(&self.pending)?;
        pending.retain(|_, p| p.expires > Instant::now());
        let grant = self.grant(sessions, window, &context)?;
        let layers = self.read(grant.as_ref())?;
        match request {
            Request::Inspect => {
                let items = catalog()
                    .into_iter()
                    .map(|d| resolve(d, &layers))
                    .collect::<Result<Vec<_>>>()?;
                Ok(
                    json!({"version":1,"items":items,"commands":commands(),"project":grant.is_some()}),
                )
            }
            Request::Preview { scope, key, value } => {
                scope.filename()?;
                let def = Definition::get(&key)?;
                def.check(scope, value.as_ref())?;
                let change = Pending::preview(window, context, scope, key, value, &layers)?;
                let token = opaque();
                let preview = change.describe(&token, &layers)?;
                if pending.len() >= 128 {
                    return Err(Fault::Busy);
                }
                pending.insert(token, change);
                Ok(preview)
            }
            Request::Apply { ref token } | Request::Undo { ref token } => {
                let undo = matches!(request, Request::Undo { .. });
                let item = pending.get(token).ok_or(Fault::Stale)?;
                if item.window != window || item.context != context || item.undo != undo {
                    return Err(Fault::Stale);
                }
                let mut item = pending.remove(token).ok_or(Fault::Stale)?;
                item.check(&layers)?;
                let _guard = grant.as_ref().map(|g| g.guard(Access::Edit)).transpose()?;
                self.commit(grant.as_ref(), &item)?;
                let actual = self.read(grant.as_ref())?;
                let def = Definition::get(&item.key)?;
                let readback = resolve(def, &actual)?;
                let stored = transaction::at(&actual, item.scope, &item.key)?;
                if stored != item.value {
                    return Err(Fault::Incomplete);
                }
                let receipt = if undo {
                    None
                } else {
                    std::mem::swap(&mut item.value, &mut item.previous);
                    item.undo = true;
                    item.expires = Instant::now() + Duration::from_secs(1800);
                    let token = opaque();
                    pending.insert(token.clone(), item);
                    Some(token)
                };
                Ok(json!({"version":1,"result":readback,"undo":receipt}))
            }
        }
    }
}
