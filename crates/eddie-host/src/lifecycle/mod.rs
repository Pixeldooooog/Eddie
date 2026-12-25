mod recent;
use crate::{boundary::Boundary, lock, opaque};
use eddie_core::{
    commands::{Fault, Result},
    trust::authorize,
    workspace::{Access, Root, Ticket, Workspace, VERSION},
    workspace_state::{empty, replace},
};
pub use recent::Recent;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, RwLock, RwLockReadGuard},
};

type Roots = HashMap<String, Arc<Boundary>>;
struct Session {
    state: Workspace,
    roots: Roots,
    live: Arc<RwLock<bool>>,
}
impl Session {
    fn new(label: &str) -> Self {
        Self {
            state: empty(label, opaque()),
            roots: Roots::new(),
            live: Arc::new(RwLock::new(true)),
        }
    }
    fn retire(&self) -> Result<()> {
        *self.live.write().map_err(|_| Fault::Expired)? = false;
        Ok(())
    }
}

#[derive(Clone)]
pub struct Grant {
    pub ticket: Ticket,
    pub boundary: Arc<Boundary>,
    access: Access,
    live: Arc<RwLock<bool>>,
}
impl Grant {
    /// Retain the guard for the final critical section of a write or launch only.
    pub fn guard(&self, access: Access) -> Result<RwLockReadGuard<'_, bool>> {
        let live = self.live.read().map_err(|_| Fault::Expired)?;
        if !*live {
            return Err(Fault::Expired);
        }
        if access != Access::Browse && self.access != access {
            return Err(Fault::Forbidden);
        }
        self.boundary.verify()?;
        Ok(live)
    }
    pub fn check(&self) -> Result<()> {
        drop(self.guard(Access::Browse)?);
        Ok(())
    }
    pub fn cancelled(&self) -> bool {
        self.live.read().map(|ok| !*ok).unwrap_or(true)
    }
}

pub struct Sessions {
    data: PathBuf,
    sessions: Mutex<HashMap<String, Session>>,
    history: Mutex<()>,
}

impl Sessions {
    pub fn new(data: PathBuf) -> Self {
        Self {
            data,
            sessions: Mutex::default(),
            history: Mutex::new(()),
        }
    }
    pub fn current(&self, window: &str) -> Result<Workspace> {
        let mut all = lock(&self.sessions)?;
        Ok(all
            .entry(window.into())
            .or_insert_with(|| Session::new(window))
            .state
            .clone())
    }
    pub fn grant(&self, caller: &str, ticket: &Ticket, access: Access) -> Result<Grant> {
        let all = lock(&self.sessions)?;
        let session = all.get(caller).ok_or(Fault::Expired)?;
        authorize(&session.state, caller, ticket, access)?;
        let boundary = session
            .roots
            .get(&ticket.root)
            .ok_or(Fault::Expired)?
            .clone();
        let lease = Grant {
            ticket: ticket.clone(),
            boundary,
            access,
            live: session.live.clone(),
        };
        drop(all);
        lease.check()?;
        Ok(lease)
    }

    /// The native picker or a validated recent entry supplies paths. Never accept these from IPC.
    pub fn open(
        &self,
        window: &str,
        generation: u32,
        paths: Vec<PathBuf>,
        append: bool,
    ) -> Result<Workspace> {
        self.select(window, generation, paths, append, None)
    }
    fn select(
        &self,
        window: &str,
        generation: u32,
        paths: Vec<PathBuf>,
        append: bool,
        expected: Option<&recent::Entry>,
    ) -> Result<Workspace> {
        if paths.is_empty() || paths.len() > 32 {
            return Err(Fault::Invalid);
        }
        let choices = paths
            .into_iter()
            .map(|p| Boundary::select(&p).map(Arc::new))
            .collect::<Result<Vec<_>>>()?;
        let mut all = lock(&self.sessions)?;
        let session = all
            .entry(window.into())
            .or_insert_with(|| Session::new(window));
        if generation != session.state.generation {
            return Err(Fault::Expired);
        }
        let mut roots = if append {
            session.state.roots.clone()
        } else {
            vec![]
        };
        let mut grants = if append {
            session.roots.clone()
        } else {
            Roots::new()
        };
        for target in choices {
            let key = target.identity()?.key();
            if grants.contains_key(&key) {
                continue;
            }
            let ticket = Ticket {
                version: VERSION,
                window: String::new(),
                workspace: String::new(),
                generation,
                root: key.clone(),
                token: String::new(),
            };
            roots.push(Root {
                name: target.name()?,
                single_file: target.single().is_some(),
                trusted: false,
                ticket,
            });
            grants.insert(key, target);
        }
        if let Some(record) = expected {
            record.verify(&grants)?;
        }
        let id = expected.map(|r| r.id.clone()).unwrap_or_else(opaque);
        let state = replace(&session.state, generation, id, roots, opaque)?;
        let next = Session {
            state: state.clone(),
            roots: grants,
            live: Arc::new(RwLock::new(true)),
        };
        let entry = recent::Entry::from(&next)?;
        session.retire()?;
        *session = next;
        drop(all);
        // A full or incompatible history must not block opening a file.
        let _ = self.remember(entry);
        Ok(state)
    }
    pub fn trust(&self, window: &str, ticket: &Ticket, enabled: bool) -> Result<Workspace> {
        let mut all = lock(&self.sessions)?;
        let session = all.get_mut(window).ok_or(Fault::Expired)?;
        authorize(&session.state, window, ticket, Access::Browse)?;
        session
            .roots
            .get(&ticket.root)
            .ok_or(Fault::Expired)?
            .verify()?;
        let root = session
            .state
            .roots
            .iter_mut()
            .find(|r| r.ticket == *ticket)
            .ok_or(Fault::Expired)?;
        if root.trusted && !enabled {
            session.retire()?;
            session.live = Arc::new(RwLock::new(true));
            session.state = replace(
                &session.state,
                ticket.generation,
                session.state.id.clone(),
                session.state.roots.clone(),
                opaque,
            )?;
            for root in &mut session.state.roots {
                if root.ticket.root == ticket.root {
                    root.trusted = false
                }
            }
        } else {
            root.trusted = enabled;
        }
        Ok(session.state.clone())
    }
    pub fn close(&self, window: &str, generation: u32) -> Result<Workspace> {
        let mut all = lock(&self.sessions)?;
        let session = all.get_mut(window).ok_or(Fault::Expired)?;
        let state = replace(&session.state, generation, opaque(), vec![], opaque)?;
        session.retire()?;
        *session = Session {
            state: state.clone(),
            ..Session::new(window)
        };
        Ok(state)
    }
    pub fn remove(&self, window: &str) {
        if let Ok(mut all) = self.sessions.lock() {
            if let Some(old) = all.remove(window) {
                let _ = old.retire();
            }
        }
    }
}
