use super::{
    client::Client,
    config::{discover, Prepared},
    peer::Peer,
    Action, Command, Request,
};
use crate::{
    executable::Environment,
    files::operations::Operations,
    io,
    lifecycle::{Grant, Sessions},
    lock, opaque,
};
use eddie_core::{
    commands::{Fault, Result},
    tools::debug::{Adapter, Config, Session, State},
    workspace::Access,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex, Weak,
    },
    thread,
    time::{Duration, Instant},
};
struct Slot {
    session: Session,
    expires: Instant,
    fingerprint: String,
    taken: AtomicBool,
    cancel: Arc<AtomicBool>,
    client: Mutex<Option<Client>>,
    finished: Mutex<Option<Value>>,
}
impl Slot {
    fn close(&self) {
        self.cancel.store(true, Ordering::Release);
        if let Ok(mut c) = self.client.try_lock() {
            c.take();
        }
    }
    fn end(&self, client: &mut Option<Client>, failed: bool) {
        if let Some(mut c) = client.take() {
            if failed {
                c.peer.state = State::Failed;
            }
            if let Ok(mut done) = self.finished.lock() {
                *done = Some(c.status());
            }
        }
    }
    fn watch(slot: Weak<Self>) {
        loop {
            thread::sleep(Duration::from_millis(250));
            let Some(slot) = slot.upgrade() else { return };
            if slot.cancel.load(Ordering::Acquire) {
                return;
            }
            let Ok(mut handle) = slot.client.try_lock() else {
                continue;
            };
            let Some(client) = handle.as_mut() else {
                return;
            };
            client.peer.children.scan(client.peer.io.pid());
            let failed = client.peer.drain().is_err();
            if failed || client.peer.state == State::Exited {
                slot.end(&mut handle, failed);
                return;
            }
        }
    }
    fn start(
        self: &Arc<Self>,
        g: &Grant,
        ops: &Operations,
        env: &Environment,
        config: &Config,
    ) -> Result<Value> {
        let mut handle = lock(&self.client)?;
        let prepared = Prepared::new(g, ops, env, config)?;
        if prepared.fingerprint != self.fingerprint {
            return Err(Fault::Changed);
        }
        let home = tempfile::Builder::new()
            .prefix("eddie-dap-")
            .tempdir_in("/private/tmp")
            .map_err(io)?;
        let channel =
            prepared.spawn(g, env, home.path(), || self.cancel.load(Ordering::Acquire))?;
        let peer = Peer::new(channel, g, self.cancel.clone(), home);
        let mut client = Client::connect(peer, prepared.launch, prepared.sources)?;
        if self.cancel.load(Ordering::Acquire) {
            return Err(Fault::Cancelled);
        }
        g.check()?;
        let result = client.status();
        *handle = Some(client);
        let weak = Arc::downgrade(self);
        thread::Builder::new()
            .name("eddie-dap".into())
            .spawn(move || Slot::watch(weak))
            .map_err(io)?;
        Ok(result)
    }
    fn run(&self, ops: &Operations, cmd: Command) -> Result<Value> {
        let mut handle = self.client.try_lock().map_err(|_| Fault::Busy)?;
        let Some(c) = handle.as_mut() else {
            if matches!(cmd, Command::Poll) {
                return lock(&self.finished)?.take().ok_or(Fault::Stale);
            }
            return Err(Fault::Stale);
        };
        let result = c.request(ops, cmd);
        if self.cancel.load(Ordering::Acquire) {
            handle.take();
            return Err(Fault::Cancelled);
        }
        if matches!(
            result,
            Err(Fault::Unavailable | Fault::Timeout | Fault::DebugExited | Fault::Cancelled)
        ) {
            self.end(&mut handle, true);
            return Err(Fault::DebugExited);
        }
        if c.peer.state == State::Exited {
            self.end(&mut handle, false);
        }
        result
    }
}
#[derive(Default)]
pub struct Service {
    active: Mutex<HashMap<u32, Arc<Slot>>>,
    serial: AtomicU32,
}
impl Service {
    pub fn inspect(&self, window: &str, out: &mut Vec<crate::diagnostics::Row>) -> Result<()> {
        for slot in lock(&self.active)?.values().filter(|v| {
            v.session.ticket.window == window
                && v.taken.load(Ordering::Acquire)
                && !v.cancel.load(Ordering::Acquire)
        }) {
            let pid = slot
                .client
                .try_lock()
                .ok()
                .and_then(|h| h.as_ref().map(|c| c.peer.io.pid()));
            out.push(crate::diagnostics::Row::new(
                "DAP",
                Some(slot.session.ticket.root.clone()),
                pid,
            ));
        }
        Ok(())
    }
    fn slot(&self, g: &Grant, s: &Session) -> Result<Arc<Slot>> {
        if !s.owns(&g.ticket) {
            return Err(Fault::Expired);
        }
        lock(&self.active)?
            .get(&s.serial)
            .filter(|v| v.session == *s)
            .cloned()
            .ok_or(Fault::Stale)
    }
    pub fn release(&self, token: &str) -> Result<()> {
        let mut slots = lock(&self.active)?;
        slots.retain(|_, slot| {
            if slot.session.ticket.token == token {
                slot.close();
                false
            } else {
                true
            }
        });
        Ok(())
    }
    pub fn instance(&self, g: &Grant, session: &Session) -> Result<u32> {
        let slot = self.slot(g, session)?;
        let handle = lock(&slot.client)?;
        Ok(handle.as_ref().ok_or(Fault::Stale)?.peer.io.pid())
    }
    pub fn run(&self, s: &Sessions, window: &str, ops: &Operations, q: Request) -> Result<Value> {
        let g = s.grant(window, &q.ticket, Access::Execute)?;
        match q.query {
            Action::Discover => {
                let env = Environment::for_window(s, window)?;
                let items = [Adapter::Lldb, Adapter::Delve, Adapter::Python]
                    .map(|adapter| json!({"adapter":adapter,"path":discover(&env,adapter).ok()}));
                Ok(json!(items))
            }
            Action::Preview { config } => {
                let env = Environment::for_window(s, window)?;
                let plan = Prepared::new(&g, ops, &env, &config)?;
                let mut slots = lock(&self.active)?;
                slots.retain(|_, v| {
                    !v.cancel.load(Ordering::Acquire)
                        && if !v.taken.load(Ordering::Acquire) {
                            v.expires > Instant::now() && v.session.ticket != g.ticket
                        } else {
                            v.finished.lock().is_ok_and(|x| x.is_none())
                        }
                });
                if slots.len() >= 4 || slots.values().any(|v| v.session.ticket.window == window) {
                    return Err(Fault::Busy);
                }
                let serial = self
                    .serial
                    .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
                    .map_err(|_| Fault::Limit)?
                    + 1;
                let session = Session {
                    version: 1,
                    ticket: q.ticket,
                    id: opaque(),
                    serial,
                    adapter: config.adapter,
                };
                let view = json!({"session":session,"view":plan.view});
                slots.insert(
                    serial,
                    Arc::new(Slot {
                        session,
                        expires: Instant::now() + Duration::from_secs(90),
                        fingerprint: plan.fingerprint,
                        taken: AtomicBool::new(false),
                        cancel: Arc::default(),
                        client: Mutex::default(),
                        finished: Mutex::default(),
                    }),
                );
                Ok(view)
            }
            Action::Start { session, config } => {
                let slot = self.slot(&g, &session)?;
                if slot.expires < Instant::now() || slot.taken.swap(true, Ordering::AcqRel) {
                    return Err(Fault::Stale);
                }
                let run = Environment::for_window(s, window)
                    .and_then(|env| slot.start(&g, ops, &env, &config));
                if run.is_err() {
                    slot.close();
                    lock(&self.active)?.remove(&session.serial);
                }
                run
            }
            Action::Run { session, command } => self.slot(&g, &session)?.run(ops, command),
            Action::Stop { session } => {
                let slot = self.slot(&g, &session)?;
                lock(&self.active)?.remove(&session.serial);
                slot.close();
                Ok(Value::Bool(true))
            }
        }
    }
}
