//! S3 native diagnostics only. This binary never loads WebKit or starts project programs.
use eddie_core::{
    files::{Listing, Visibility},
    workspace::{Access, Location},
};
use eddie_host::{
    files::directory::Directories,
    lifecycle::{Grant, Sessions},
    search::{scan, Mode, Query, Searches},
};
use serde_json::json;
use std::{fs, mem::MaybeUninit, path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn memory() -> Option<(u64, u64)> {
    let mut info = MaybeUninit::<libc::rusage_info_v0>::uninit();
    // RUSAGE_INFO_V0 initializes this exact layout on success. Inspect this process only.
    let stats = unsafe {
        if libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V0,
            info.as_mut_ptr().cast(),
        ) != 0
        {
            return None;
        }
        info.assume_init()
    };
    Some((stats.ri_phys_footprint, stats.ri_resident_size))
}
fn query(term: &str, mode: Mode, ignored: bool) -> Query {
    Query {
        id: "tree-diagnostic".into(),
        term: term.into(),
        mode,
        pattern: false,
        case_sensitive: true,
        visibility: Visibility {
            ignored,
            ..Visibility::default()
        },
        path: "".into(),
        limit: 500,
        buffers: Default::default(),
    }
}
fn names(search: &Searches, grant: &Grant) -> (u128, u128) {
    let start = Instant::now();
    let q = query("service.go", Mode::Files, false);
    let id = q.id.clone();
    search.start(grant.clone(), q).unwrap();
    let mut first = None;
    let mut hits = vec![];
    loop {
        let page = search.next(grant, &id).unwrap();
        if !page.hits.is_empty() {
            first.get_or_insert(start.elapsed().as_micros());
        }
        hits.extend(page.hits.into_iter().map(|h| h.path));
        if page.done {
            break;
        }
    }
    hits.sort();
    assert_eq!(hits, ["api/orders/service.go", "archive/orders/service.go"]);
    (first.unwrap(), start.elapsed().as_micros())
}
fn main() {
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("provide the generated S3 root"),
    );
    assert_eq!(path.file_name().unwrap(), "S3");
    assert_eq!(fs::read(path.join(".gitignore")).unwrap(), b"ignored/\n");
    assert!(path.join("api/orders/service.go").is_file() && path.join("repos").is_dir());
    let temp = tempfile::tempdir().unwrap();
    let sessions = Sessions::new(temp.path().join("state"));
    let dir = Directories::default();
    let mut opening = Vec::new();
    let mut pages = Vec::new();
    let mut footprint = vec![memory()];
    let mut last = None;
    for n in 0..100 {
        let start = Instant::now();
        let w = sessions
            .open("bench", n, vec![path.clone()], false)
            .unwrap();
        let ticket = w.roots[0].ticket.clone();
        let g = sessions.grant("bench", &ticket, Access::Browse).unwrap();
        let mut q = Listing {
            location: Location {
                ticket,
                path: String::new(),
            },
            visibility: Visibility::default(),
            revision: None,
            offset: 0,
            reverse: false,
        };
        let root = dir.page(&g, &q).unwrap();
        opening.push(start.elapsed().as_micros());
        assert!(root.entries.iter().any(|e| e.name == "wide"));
        q.location.path = "wide".into();
        let start = Instant::now();
        while q.offset < 10000 {
            let page = dir.page(&g, &q).unwrap();
            assert_eq!(page.total, 10000);
            assert!(!page.entries.is_empty());
            q.offset += page.entries.len();
            q.revision = Some(page.revision);
        }
        pages.push(start.elapsed().as_micros());
        dir.clear(&g.ticket.token).unwrap();
        assert_eq!(dir.count().unwrap(), (0, 0));
        footprint.push(memory());
        last = Some(g);
    }
    let grant = last.unwrap();
    let service = Searches::default();
    let cold = names(&service, &grant);
    let warm = (0..100)
        .map(|_| names(&service, &grant))
        .collect::<Vec<_>>();
    let mut text = vec![];
    for (ignored, expected) in [(false, 101), (true, 104)] {
        let mut hits = 0;
        let start = Instant::now();
        let result = scan(
            &grant,
            &query("EDDIE_NEEDLE", Mode::Text, ignored),
            &AtomicBool::default(),
            |_| {
                hits += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(hits, expected);
        text.push(json!({"ignored":ignored,"scanned":result.scanned,"hits":hits,"us":start.elapsed().as_micros()}));
    }
    println!(
        "{}",
        json!({"rootUs":opening,"allPagesUs":pages,"memoryBytes":footprint,"firstNameUs":cold,"warmNameUs":warm,"text":text})
    );
}
