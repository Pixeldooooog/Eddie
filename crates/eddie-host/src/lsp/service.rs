use super::{client::Client, peer::Peer};
use crate::{lifecycle::Grant, lock};
use eddie_core::{
    commands::{Fault, Result},
    languages::Lease,
    workspace::{Access, Ticket},
};
use std::{
    collections::HashMap,
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex, Weak,
    },
    thread,
    time::Duration,
};
struct Slot {
    owner: Ticket,
    lease: std::sync::OnceLock<Lease>,
    server: String,
    args: Vec<String>,
    sleeping: AtomicBool,
    cancel: Arc<AtomicBool>,
    client: Mutex<Option<Client>>,
}
impl Slot {
    fn stop(&self) {
        self.cancel.store(true, Ordering::Release);
        if let Ok(mut handle) = self.client.try_lock() {
            if let Some(client) = handle.take() {
                client.shutdown()
            }
        }
    }
    fn watch(slot: Weak<Self>) {
        loop {
            thread::sleep(Duration::from_millis(500));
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
            let idle = crate::resources::sleep_due(
                client.docs.len(),
                client.touched.elapsed().as_secs(),
                client.docs.is_empty() && crate::resources::pressure() == Some(true),
            );
            if idle || client.grant.cancelled() || client.drain().is_err() {
                slot.sleeping.store(idle, Ordering::Release);
                slot.cancel.store(true, Ordering::Release);
                if let Some(client) = handle.take() {
                    client.shutdown()
                }
                return;
            }
        }
    }
}

#[derive(Default)]
pub struct Service {
    serial: AtomicU32,
    active: Mutex<HashMap<u32, Arc<Slot>>>,
}
impl Service {
    pub(super) fn start(
        &self,
        g: &Grant,
        name: &str,
        args: &[String],
        cmd: &mut Command,
    ) -> Result<Lease> {
        drop(g.guard(Access::Execute)?);
        let mut active = lock(&self.active)?;
        active.retain(|_, entry| !entry.cancel.load(Ordering::Acquire));
        if let Some(existing) = active
            .values()
            .find(|e| e.owner == g.ticket && e.server == name && e.args == args)
        {
            let mut handle = existing.client.try_lock().map_err(|_| Fault::Busy)?;
            let client = handle.as_mut().ok_or(Fault::Busy)?;
            client.touched = std::time::Instant::now();
            return Ok(client.lease().clone());
        }
        if crate::resources::service_limit(
            active.len(),
            active
                .values()
                .filter(|slot| slot.owner.window == g.ticket.window)
                .count(),
            crate::resources::pressure() == Some(true),
        ) {
            return Err(Fault::Busy);
        }
        let serial = self
            .serial
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
            .map_err(|_| Fault::Limit)?
            + 1;
        let entry = Arc::new(Slot {
            owner: g.ticket.clone(),
            sleeping: AtomicBool::new(false),
            lease: std::sync::OnceLock::new(),
            server: name.into(),
            args: args.into(),
            cancel: Arc::new(AtomicBool::new(false)),
            client: Mutex::new(None),
        });
        active.insert(serial, entry.clone());
        drop(active);
        let mut run = || -> Result<Lease> {
            let mut handle = lock(&entry.client)?;
            let peer = {
                let _hold = g.guard(Access::Execute)?;
                if entry.cancel.load(Ordering::Acquire) {
                    return Err(Fault::Cancelled);
                }
                Peer::spawn(cmd)?
            };
            let client = Client::connect(g, name, serial, peer, entry.cancel.clone())?;
            g.check()?;
            if entry.cancel.load(Ordering::Acquire) {
                return Err(Fault::Cancelled);
            }
            let lease = client.lease().clone();
            entry.lease.set(lease.clone()).map_err(|_| Fault::Stale)?;
            *handle = Some(client);
            let weak = Arc::downgrade(&entry);
            thread::Builder::new()
                .name("lsp-idle".into())
                .spawn(move || Slot::watch(weak))
                .map_err(|_| Fault::Unavailable)?;
            Ok(lease)
        };
        let result = run();
        if result.is_err() {
            entry.stop();
            lock(&self.active)?.remove(&serial);
        }
        result
    }
    fn find(&self, g: &Grant, lease: &Lease) -> Result<Arc<Slot>> {
        drop(g.guard(Access::Execute)?);
        let slot = lock(&self.active)?
            .get(&lease.generation)
            .cloned()
            .ok_or(Fault::Stale)?;
        if slot.owner != g.ticket
            || slot.lease.get() != Some(lease)
            || slot.cancel.load(Ordering::Acquire)
        {
            return Err(Fault::Stale);
        }
        Ok(slot)
    }
    pub(super) fn with<T>(
        &self,
        g: &Grant,
        lease: &Lease,
        run: impl FnOnce(&mut Client) -> Result<T>,
    ) -> Result<T> {
        let entry = self.find(g, lease)?;
        let mut handle = entry.client.try_lock().map_err(|_| Fault::Busy)?;
        let client = handle.as_mut().ok_or(Fault::Stale)?;
        if client.lease() != lease || entry.cancel.load(Ordering::Acquire) {
            return Err(Fault::Stale);
        }
        let result = run(client);
        client.touched = std::time::Instant::now();
        if matches!(result, Err(Fault::Unavailable | Fault::Timeout))
            || entry.cancel.load(Ordering::Acquire)
        {
            entry.cancel.store(true, Ordering::Release);
            handle.take();
            if result.is_ok() {
                return Err(Fault::Cancelled);
            }
        }
        g.check()?;
        result
    }
    /// Local diagnostics only. Never accept a process identifier from the WebView.
    pub fn inspect(&self, window: &str, out: &mut Vec<crate::diagnostics::Row>) -> Result<()> {
        for slot in lock(&self.active)?.values().filter(|v| {
            v.owner.window == window
                && (!v.cancel.load(Ordering::Acquire) || v.sleeping.load(Ordering::Acquire))
        }) {
            let guard = slot.client.try_lock().ok();
            let client = guard.as_ref().and_then(|h| h.as_ref());
            let mut row = crate::diagnostics::Row::new(
                &slot.server,
                Some(slot.owner.root.clone()),
                client.map(|c| c.peer.pid()),
            );
            if slot.sleeping.load(Ordering::Acquire) {
                row.sleeping = true;
                row.busy = false;
            } else {
                row.lease = slot.lease.get().cloned();
            }
            if let Some(c) = client {
                row.documents = c.docs.len();
                row.idle = Some(c.touched.elapsed().as_secs());
            }
            out.push(row);
        }
        Ok(())
    }
    pub fn instance(&self, g: &Grant, lease: &Lease) -> Result<(u32, Option<String>)> {
        self.with(g, lease, |c| Ok((c.peer.pid(), c.features.version.clone())))
    }
    pub fn stop(&self, g: &Grant, lease: &Lease) -> Result<()> {
        self.stop_inner(g, lease, false)
    }
    pub(super) fn release_idle(&self, g: &Grant, lease: &Lease) -> Result<()> {
        self.stop_inner(g, lease, true)
    }
    fn stop_inner(&self, g: &Grant, lease: &Lease, protect: bool) -> Result<()> {
        let slot = self.find(g, lease)?;
        if slot.server != lease.server || g.ticket.root != lease.root {
            return Err(Fault::Stale);
        }
        {
            let mut active = lock(&self.active)?;
            if !active
                .get(&lease.generation)
                .is_some_and(|e| Arc::ptr_eq(e, &slot))
            {
                return Err(Fault::Stale);
            }
            let _idle = protect
                .then(|| slot.client.try_lock().map_err(|_| Fault::Busy))
                .transpose()?;
            slot.cancel.store(true, Ordering::Release);
            active.remove(&lease.generation);
        }
        slot.stop();
        Ok(())
    }
    pub fn release(&self, token: &str) -> Result<()> {
        let mut slots = vec![];
        lock(&self.active)?.retain(|_, slot| {
            if slot.owner.token == token {
                slots.push(slot.clone());
                false
            } else {
                true
            }
        });
        for entry in &slots {
            entry.cancel.store(true, Ordering::Release)
        }
        for entry in slots {
            entry.stop()
        }
        Ok(())
    }
}
