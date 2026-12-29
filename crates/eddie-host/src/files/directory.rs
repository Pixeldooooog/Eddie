use super::{
    entries,
    ignore::Rules,
    watch::{revision, Watch},
};
use crate::{lifecycle::Grant, lock};
use eddie_core::{
    commands::{Fault, Result},
    files::{Entry, Kind, Listing, Page, Visibility},
    workspace::VERSION,
};
use std::{
    cmp::Ordering,
    collections::VecDeque,
    fs::File,
    sync::{Arc, Mutex},
};

const MAX_ENTRIES: usize = 150_000;
const MAX_DIRS: usize = 128;
#[derive(PartialEq, Eq)]
struct Key {
    token: String,
    path: String,
    revision: String,
    visibility: Visibility,
    reverse: bool,
}
struct ListingCache {
    key: Key,
    entries: Vec<Entry>,
    skipped: u32,
}

#[derive(Default)]
pub struct Directories {
    cache: Mutex<VecDeque<Arc<ListingCache>>>,
    pub watch: Watch,
}
impl Directories {
    pub fn clear(&self, token: &str) -> Result<()> {
        lock(&self.cache)?.retain(|item| item.key.token != token);
        Ok(())
    }
    pub fn count(&self) -> Result<(usize, usize)> {
        let cache = lock(&self.cache)?;
        Ok((cache.len(), cache.iter().map(|i| i.entries.len()).sum()))
    }
    pub fn page(&self, grant: &Grant, q: &Listing) -> Result<Page> {
        if q.location.ticket != grant.ticket {
            return Err(Fault::Expired);
        }
        grant.check()?;
        let path = &q.location.path;
        let dir = grant.boundary.dir(path)?;
        let current = revision(&dir)?;
        if q.offset > 0 && q.revision.as_ref() != Some(&current) {
            return Err(Fault::Changed);
        }
        let key = Key {
            token: grant.ticket.token.clone(),
            path: path.clone(),
            revision: current,
            visibility: q.visibility,
            reverse: q.reverse,
        };
        let cached = {
            let mut cache = lock(&self.cache)?;
            cache
                .iter()
                .position(|i| i.key == key)
                .and_then(|index| cache.remove(index))
        };
        let listing = if let Some(entry) = cached {
            entry
        } else {
            Arc::new(scan(grant, &dir, key)?)
        };
        if revision(&dir)? != listing.key.revision {
            return Err(Fault::Changed);
        }
        let total = listing.entries.len();
        if q.offset > total {
            return Err(Fault::Changed);
        }
        let entries = listing.entries[q.offset..total.min(q.offset + 256)].to_vec();
        let page = Page {
            version: VERSION,
            entries,
            total,
            revision: listing.key.revision.clone(),
            offset: q.offset,
            skipped: listing.skipped,
        };
        grant.check()?;
        let mut cache = lock(&self.cache)?;
        cache.retain(|c| c.key.path != *path || c.key.token != grant.ticket.token);
        if crate::resources::pressure() == Some(true) {
            cache.clear();
        }
        cache.push_front(listing);
        let mut count = cache.iter().map(|i| i.entries.len()).sum::<usize>();
        while count > MAX_ENTRIES || cache.len() > MAX_DIRS {
            if let Some(dropped) = cache.pop_back() {
                count -= dropped.entries.len()
            } else {
                break;
            }
        }
        Ok(page)
    }
}

fn scan(grant: &Grant, dir: &File, key: Key) -> Result<ListingCache> {
    let mut entries = Vec::new();
    let rules = Rules::load(&grant.boundary, &key.path)?;
    let skipped = entries::each(dir, |name, identity, kind| {
        if grant.cancelled() {
            return Err(Fault::Expired);
        }
        let path = join(&key.path, name);
        let entry = Entry {
            name: name.to_string(),
            id: identity.key(),
            kind,
            hidden: name.starts_with('.'),
            ignored: rules.ignored(&path, kind == Kind::Directory),
            excluded: excluded(name),
        };
        if key.visibility.includes(&entry) {
            if entries.len() >= MAX_ENTRIES {
                return Err(Fault::Limit);
            }
            entries.push(entry);
        }
        Ok(())
    })?;
    entries.sort_unstable_by(|a, b| {
        let order = natural(a.name.as_bytes(), b.name.as_bytes());
        (b.kind == Kind::Directory)
            .cmp(&(a.kind == Kind::Directory))
            .then(if key.reverse { order.reverse() } else { order })
            .then(a.id.cmp(&b.id))
    });
    Ok(ListingCache {
        key,
        entries,
        skipped,
    })
}
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.into()
    } else {
        format!("{dir}/{name}")
    }
}
pub fn excluded(name: &str) -> bool {
    matches!(
        name,
        ".git" | ".hg" | ".svn" | "node_modules" | "target" | ".DS_Store"
    )
}

fn natural(mut a: &[u8], mut b: &[u8]) -> Ordering {
    while let (Some(first), Some(second)) = (a.first(), b.first()) {
        if first.is_ascii_digit() && second.is_ascii_digit() {
            let (x, ar) = digits(a);
            let (y, br) = digits(b);
            let order = x.len().cmp(&y.len()).then(x.cmp(y));
            if order != Ordering::Equal {
                return order;
            }
            a = ar;
            b = br;
        } else {
            let order = first.to_ascii_lowercase().cmp(&second.to_ascii_lowercase());
            if order != Ordering::Equal {
                return order;
            }
            a = &a[1..];
            b = &b[1..];
        }
    }
    a.len().cmp(&b.len())
}
fn digits(bytes: &[u8]) -> (&[u8], &[u8]) {
    let (n, tail) = bytes.split_at(bytes.iter().take_while(|c| c.is_ascii_digit()).count());
    (&n[n.iter().take_while(|c| **c == b'0').count()..], tail)
}
