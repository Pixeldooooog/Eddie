use super::Summary;
use crate::{documents::disk, io, local, lock};
use eddie_core::{
    commands::{Fault, Result},
    documents::Recovery,
    trust::relative,
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use std::{
    fs,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
    sync::Mutex,
};

const COUNT: u64 = 64;
const TOTAL: u64 = 256 * 1024 * 1024;
pub struct Store {
    dir: PathBuf,
    active: Mutex<()>,
}
fn invalid(_: rusqlite::Error) -> Fault {
    Fault::Unsupported
}
fn incomplete(_: rusqlite::Error) -> Fault {
    Fault::Incomplete
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            active: Mutex::new(()),
        }
    }
    fn open(&self) -> Result<Connection> {
        local::private(&self.dir)?;
        let path = self
            .dir
            .canonicalize()
            .map_err(io)?
            .join("recovery.sqlite3");
        let new = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(_) => true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(e) => return Err(io(e)),
        };
        let m = fs::symlink_metadata(&path).map_err(io)?;
        if !m.is_file() || m.nlink() != 1 || m.mode() & 0o077 != 0 {
            return Err(Fault::Denied);
        }
        let db = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(invalid)?;
        db.busy_timeout(std::time::Duration::from_millis(600))
            .map_err(invalid)?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL; PRAGMA secure_delete=ON;",
        )
        .map_err(invalid)?;
        let version: u32 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(invalid)?;
        if new {
            db.execute_batch("BEGIN IMMEDIATE;
        CREATE TABLE drafts(id TEXT PRIMARY KEY,root TEXT NOT NULL,path TEXT NOT NULL,at INTEGER NOT NULL,
        version INTEGER NOT NULL,bytes INTEGER NOT NULL,meta TEXT NOT NULL,content TEXT NOT NULL,checksum TEXT NOT NULL);
        PRAGMA user_version=1; COMMIT;").map_err(incomplete)?;
        } else if version != 1 {
            return Err(Fault::Unsupported);
        }
        Ok(db)
    }
    pub(crate) fn put(&self, mut record: Recovery) -> Result<Summary> {
        relative(&record.path, false)?;
        let summary = Summary::from(&record);
        if summary.size > disk::FULL {
            return Err(Fault::Limit);
        }
        let text = std::mem::take(&mut record.text);
        let checksum = disk::digest(text.as_bytes());
        let json = serde_json::to_string(&record).map_err(|_| Fault::Invalid)?;
        let _guard = lock(&self.active)?;
        let mut db = self.open()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(incomplete)?;
        let (count, used): (u64, u64) = tx
            .query_row(
                "SELECT COUNT(*),COALESCE(SUM(bytes),0) FROM drafts WHERE id<>?1",
                [&record.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(invalid)?;
        if count >= COUNT || used.saturating_add(summary.size) > TOTAL {
            return Err(Fault::Limit);
        }
        let rows=tx.execute("INSERT INTO drafts VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
      ON CONFLICT(id) DO UPDATE SET at=excluded.at,version=excluded.version,bytes=excluded.bytes,
      meta=excluded.meta,content=excluded.content,checksum=excluded.checksum
      WHERE drafts.root=excluded.root AND drafts.path=excluded.path AND
      (drafts.version<excluded.version OR (drafts.version=excluded.version AND drafts.checksum=excluded.checksum))",
      params![record.id,record.root,record.path,record.at,record.document_version,summary.size,json,text,checksum]).map_err(incomplete)?;
        if rows != 1 {
            return Err(Fault::Stale);
        }
        tx.commit().map_err(incomplete)?;
        Ok(summary)
    }
    pub fn list(&self, root: Option<&str>) -> Result<Vec<Summary>> {
        let _guard = lock(&self.active)?;
        if !self.dir.join("recovery.sqlite3").try_exists().map_err(io)? {
            return Ok(vec![]);
        }
        let db = self.open()?;
        let mut query=db.prepare("SELECT id,root,path,at,version,bytes FROM drafts WHERE ?1 IS NULL OR root=?1 ORDER BY at DESC LIMIT 65").map_err(invalid)?;
        let rows = query
            .query_map([root], |r| {
                Ok(Summary {
                    id: r.get(0)?,
                    root: r.get(1)?,
                    path: r.get(2)?,
                    at: r.get(3)?,
                    document_version: r.get(4)?,
                    size: r.get(5)?,
                })
            })
            .map_err(invalid)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(invalid)?;
        if rows.len() > COUNT as usize
            || rows
                .iter()
                .any(|r| r.size > disk::FULL || relative(&r.path, false).is_err())
        {
            return Err(Fault::Unsupported);
        }
        Ok(rows)
    }
    pub fn get(&self, id: &str) -> Result<Recovery> {
        let _guard = lock(&self.active)?;
        let db = self.open()?;
        let (meta,text,digest,version,size):(String,String,String,u32,u64)=db.query_row(
      "SELECT meta,content,checksum,version,bytes FROM drafts WHERE id=?1 AND length(meta)<65536 AND length(cast(content AS BLOB))<=?2",
      params![id,disk::FULL],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(invalid)?.ok_or(Fault::Missing)?;
        let mut record: Recovery = serde_json::from_str(&meta).map_err(|_| Fault::Unsupported)?;
        if record.id != id
            || record.version != 1
            || record.document_version != version
            || size != text.len() as u64
            || disk::digest(text.as_bytes()) != digest
            || relative(&record.path, false).is_err()
        {
            return Err(Fault::Unsupported);
        }
        record.text = text;
        Ok(record)
    }
    pub fn remove(&self, root: &str, id: &str, version: u32, exact: bool) -> Result<()> {
        let _guard = lock(&self.active)?;
        let db = self.open()?;
        let n=db.execute("DELETE FROM drafts WHERE id=?1 AND root=?2 AND (version=?3 OR (?4=0 AND version<?3))",params![id,root,version,exact]).map_err(incomplete)?;
        if exact && n != 1 {
            return Err(Fault::Stale);
        }
        Ok(())
    }
}
