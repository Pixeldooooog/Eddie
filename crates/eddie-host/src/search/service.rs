use super::{search, Mode, Query};
use crate::{lifecycle::Grant, lock};
use eddie_core::{
    commands::{Fault, Result},
    files::{Batch, Visibility},
    workspace::VERSION,
};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

struct Job {
    cancel: Arc<AtomicBool>,
    received: Mutex<Receiver<Result<Batch>>>,
    touched: Mutex<Instant>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release)
    }
}
#[derive(Clone, PartialEq, Eq)]
struct Key {
    token: String,
    path: String,
    visibility: Visibility,
}
struct Index {
    key: Key,
    names: Arc<Vec<String>>,
    at: Instant,
}
#[derive(Default)]
struct Cache {
    items: VecDeque<Index>,
    revision: u64,
}
impl Cache {
    fn indexed(&mut self, key: &Key) -> Option<Arc<Vec<String>>> {
        self.items
            .retain(|i| i.at.elapsed() < Duration::from_secs(60));
        self.items
            .iter()
            .find(|i| i.key == *key)
            .map(|i| i.names.clone())
    }
}
#[derive(Default)]
pub struct Searches {
    jobs: Mutex<HashMap<(String, String), Arc<Job>>>,
    indexes: Arc<Mutex<Cache>>,
    running: Arc<AtomicUsize>,
}
struct Running(Arc<AtomicUsize>);
impl Drop for Running {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Searches {
    pub fn invalidate(&self, token: &str) -> Result<()> {
        let mut cache = lock(&self.indexes)?;
        cache.revision = cache.revision.wrapping_add(1);
        cache.items.retain(|i| i.key.token != token);
        Ok(())
    }
    pub fn release(&self, token: &str) -> Result<()> {
        lock(&self.jobs)?.retain(|(owner, _), _| owner != token);
        self.invalidate(token)
    }
    pub fn start(&self, grant: Grant, query: Query) -> Result<()> {
        grant.check()?;
        query.compile()?;
        let mut jobs = lock(&self.jobs)?;
        jobs.retain(|_, j| {
            j.touched
                .lock()
                .is_ok_and(|t| t.elapsed() < Duration::from_secs(30))
        });
        let key = (grant.ticket.token.clone(), query.id.clone());
        if jobs.contains_key(&key) || jobs.len() >= 8 {
            return Err(Fault::Busy);
        }
        self.running
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                (v < 6).then_some(v + 1)
            })
            .map_err(|_| Fault::Busy)?;
        let count = Running(self.running.clone());
        let (send, receive) = sync_channel(6);
        let cancel = Arc::new(AtomicBool::new(false));
        let item = Arc::new(Job {
            cancel: cancel.clone(),
            received: Mutex::new(receive),
            touched: Mutex::new(Instant::now()),
        });
        let indexes = self.indexes.clone();
        thread::Builder::new()
            .name("file-search".into())
            .spawn(move || {
                let _count = count;
                if let Err(e) = run(&grant, &query, &cancel, &send, indexes) {
                    let _ = deliver(&send, Err(e), &cancel);
                }
            })
            .map_err(|_| Fault::Busy)?;
        jobs.insert(key, item);
        Ok(())
    }
    pub fn cancel(&self, grant: &Grant, id: &str) -> Result<()> {
        if let Some(job) = lock(&self.jobs)?.remove(&(grant.ticket.token.clone(), id.into())) {
            job.cancel.store(true, Ordering::Release)
        }
        Ok(())
    }
    pub fn next(&self, grant: &Grant, id: &str) -> Result<Batch> {
        grant.check()?;
        let key = (grant.ticket.token.clone(), id.to_owned());
        let job = lock(&self.jobs)?
            .get(&key)
            .cloned()
            .ok_or(Fault::Cancelled)?;
        *lock(&job.touched)? = Instant::now();
        let result = match lock(&job.received)?.recv_timeout(Duration::from_millis(90)) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Ok(empty(id)),
            Err(RecvTimeoutError::Disconnected) => Err(Fault::Cancelled),
        };
        if !matches!(&result,Ok(batch) if !batch.done) {
            lock(&self.jobs)?.remove(&key);
        }
        if grant.cancelled() || job.cancel.load(Ordering::Acquire) {
            return Err(Fault::Cancelled);
        }
        result
    }
}
fn empty(id: &str) -> Batch {
    Batch {
        version: VERSION,
        query: id.into(),
        hits: vec![],
        scanned: 0,
        skipped: 0,
        done: false,
        truncated: false,
    }
}
fn deliver(
    out: &SyncSender<Result<Batch>>,
    mut msg: Result<Batch>,
    cancel: &AtomicBool,
) -> Result<()> {
    let start = Instant::now();
    loop {
        if cancel.load(Ordering::Acquire) || start.elapsed() > Duration::from_secs(10) {
            return Err(Fault::Cancelled);
        }
        match out.try_send(msg) {
            Ok(()) => return Ok(()),
            Err(TrySendError::Full(m)) => {
                msg = m;
                thread::sleep(Duration::from_millis(8));
            }
            Err(_) => return Err(Fault::Cancelled),
        }
    }
}
fn run(
    grant: &Grant,
    query: &Query,
    cancel: &AtomicBool,
    out: &SyncSender<Result<Batch>>,
    indexes: Arc<Mutex<Cache>>,
) -> Result<()> {
    let key = Key {
        token: grant.ticket.token.clone(),
        path: query.path.clone(),
        visibility: query.visibility,
    };
    let (index, revision) = {
        let mut cache = lock(&indexes)?;
        (
            if query.mode == Mode::Files {
                cache.indexed(&key)
            } else {
                None
            },
            cache.revision,
        )
    };
    let mut batch = empty(&query.id);
    let mut started = Instant::now();
    let mut first = true;
    let stats = search(
        grant,
        query,
        cancel,
        index.as_deref().map(Vec::as_slice),
        |hit| {
            batch.hits.push(hit);
            if first || batch.hits.len() >= 128 || started.elapsed() > Duration::from_millis(35) {
                deliver(
                    out,
                    Ok(std::mem::replace(&mut batch, empty(&query.id))),
                    cancel,
                )?;
                started = Instant::now();
                first = false;
            }
            Ok(())
        },
    )?;
    if query.mode == Mode::Files && index.is_none() && stats.scanned == stats.names.len() {
        let mut cache = lock(&indexes)?;
        if cache.revision == revision && !cancel.load(Ordering::Acquire) {
            cache.items.retain(|i| i.key != key);
            cache.items.push_front(Index {
                key,
                names: Arc::new(stats.names),
                at: Instant::now(),
            });
            cache.items.truncate(3);
        }
    }
    batch.done = true;
    batch.scanned = stats.scanned;
    batch.truncated = stats.truncated;
    batch.skipped = stats.skipped;
    deliver(out, Ok(batch), cancel)
}
