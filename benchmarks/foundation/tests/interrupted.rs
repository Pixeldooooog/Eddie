use rusqlite::{Connection, OpenFlags};
use std::{
    fs, io::Write, os::unix::fs::DirBuilderExt, path::Path, process::Command, time::Duration,
};

const MARKER: &str = "T112-synthetic-only";

fn open(root: &Path) -> Connection {
    let db =
        Connection::open_with_flags(root.join("probe.sqlite"), OpenFlags::SQLITE_OPEN_READ_WRITE)
            .unwrap();
    db.busy_timeout(Duration::ZERO).unwrap();
    db.pragma_update(None, "synchronous", "FULL").unwrap();
    db
}

fn cut(root: &Path) -> ! {
    assert!(root.starts_with(std::env::temp_dir()));
    assert_eq!(fs::read_to_string(root.join("marker")).unwrap(), MARKER);
    let mut temp = fs::File::create_new(root.join("a.new")).unwrap();
    temp.write_all(br#"{"version":2,"text":"incom"#).unwrap();
    temp.sync_all().unwrap();
    let mut db = open(root);
    let tx = db.transaction().unwrap();
    tx.execute(
        "UPDATE drafts SET revision=2, body='unfinished' WHERE doc='a'",
        [],
    )
    .unwrap();
    tx.cache_flush().unwrap();
    // Do not unwind or run Drop. Only the isolated writer process exits.
    std::process::exit(37);
}

fn check(root: &Path) {
    fs::write(root.join("marker"), MARKER).unwrap();
    let initial = r#"{"version":1,"text":"订单🍎é\r\n"}"#;
    fs::write(root.join("a.json"), initial).unwrap();
    let db = Connection::open(root.join("probe.sqlite")).unwrap();
    db.pragma_update(None, "journal_mode", "WAL").unwrap();
    let mode: String = db
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    db.pragma_update(None, "synchronous", "FULL").unwrap();
    db.execute_batch(
        "CREATE TABLE drafts(doc TEXT PRIMARY KEY, revision INTEGER NOT NULL, body TEXT NOT NULL);",
    )
    .unwrap();
    db.execute("INSERT INTO drafts VALUES('a',1,?1), ('b',1,?1)", [initial])
        .unwrap();
    drop(db);
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "r24_keeps_last_commit"])
        .env("EDDIE_T112_CHILD", root)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(37));
    assert_eq!(fs::read_to_string(root.join("a.json")).unwrap(), initial);
    assert!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(root.join("a.new")).unwrap())
            .is_err()
    );

    let db = open(root);
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM drafts WHERE revision=1 AND body=?1",
            [initial],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
    let other = open(root);
    db.execute_batch("BEGIN IMMEDIATE; UPDATE drafts SET revision=2, body='新快照';")
        .unwrap();
    assert_eq!(
        other
            .execute_batch("BEGIN IMMEDIATE")
            .unwrap_err()
            .sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseBusy)
    );
    db.execute_batch("COMMIT").unwrap();
    assert_eq!(
        other
            .execute("UPDATE drafts SET revision=3 WHERE revision=1", [])
            .unwrap(),
        0
    );
    drop((db, other));
    let db = open(root);
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM drafts WHERE revision=2 AND body='新快照'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
    println!(
        "SQLite {} WAL FULL, interrupted write, busy, stale revision and reopen OK",
        rusqlite::version()
    );
}

#[test]
fn r24_keeps_last_commit() {
    if let Some(root) = std::env::var_os("EDDIE_T112_CHILD") {
        cut(Path::new(&root));
    }
    let root = std::env::temp_dir().join(format!("eddie-t112-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let result = std::panic::catch_unwind(|| check(&root));
    fs::remove_dir_all(root).unwrap();
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}
