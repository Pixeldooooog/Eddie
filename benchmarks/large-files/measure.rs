//! Native S4 diagnostics. No GUI start, no access outside the fixed synthetic files.
use eddie_core::workspace::Location;
use eddie_core::{
    documents::{Mode, Opened},
    workspace::Access,
};
use eddie_host::files::large::{read, Answer, Slice, PAGE};
use eddie_host::{documents::Documents, lifecycle::Sessions};
use serde_json::json;
use std::{fs, mem::MaybeUninit, path::PathBuf, time::Instant};

fn peak_rss() -> i64 {
    let mut usage = MaybeUninit::<libc::rusage>::uninit();
    // getrusage fills this exact struct. On macOS ru_maxrss is in bytes.
    unsafe {
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()), 0);
        usage.assume_init().ru_maxrss
    }
}
fn main() {
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("provide the generated S4 folder"),
    );
    assert_eq!(path.file_name().unwrap(), "S4");
    let small = path.with_file_name("S1");
    assert_eq!(
        fs::metadata(path.join("events.log")).unwrap().len(),
        104857600
    );
    assert_eq!(
        fs::metadata(path.join("long.json")).unwrap().len(),
        20971520
    );
    assert_eq!(
        fs::read(path.join("invalid.txt")).unwrap(),
        [0x61, 0xc3, 0x28, 0xff, 0x62, 0x0a]
    );
    let temp = tempfile::tempdir().unwrap();
    let sessions = Sessions::new(temp.path().join("private"));
    let docs = Documents::default();
    let ws = sessions
        .open("bench", 0, vec![path.clone(), small.clone()], false)
        .unwrap();
    let grant = |i: usize| {
        sessions
            .grant("bench", &ws.roots[i].ticket, Access::Browse)
            .unwrap()
    };
    let g = grant(0);
    let s = grant(1);
    let mut values = Vec::new();
    let rss = peak_rss();
    for i in 0..105 {
        let start = Instant::now();
        let Opened::Large { size, stamp, .. } = docs.open(&g, "events.log", Mode::Preview).unwrap()
        else {
            panic!()
        };
        assert_eq!(size, 104857600);
        assert!(!stamp.is_empty());
        let log = start.elapsed().as_micros();
        let start = Instant::now();
        let Opened::Large {
            size: line_size,
            stamp: line_stamp,
            ..
        } = docs.open(&g, "long.json", Mode::Preview).unwrap()
        else {
            panic!()
        };
        assert_eq!(line_size, 20971520);
        assert!(!line_stamp.is_empty());
        let single = start.elapsed().as_micros();
        let query = |path: &str, stamp: &str, start: u64| Slice {
            location: Location {
                ticket: g.ticket.clone(),
                path: path.into(),
            },
            stamp: stamp.into(),
            start,
            seek: None,
            hex: false,
        };
        let page = |q: &Slice| match read(&g, q).unwrap() {
            Answer::Page {
                hex: false, text, ..
            } => text,
            _ => panic!(),
        };
        let head = query("events.log", &stamp, 0);
        let start = Instant::now();
        assert!(page(&head).starts_with("event=000001"));
        let first = start.elapsed().as_micros();
        let start = Instant::now();
        assert!(page(&query("events.log", &stamp, size - PAGE)).contains("event=819200"));
        let last = start.elapsed().as_micros();
        assert!(page(&query("long.json", &line_stamp, line_size - PAGE)).contains("EDDIE_JSON_END"));
        if i == 0 {
            let mut scan = query("events.log", &stamp, 0);
            scan.seek = Some(819199);
            while scan.seek.is_some() {
                let Answer::Cursor { start, remaining } = read(&g, &scan).unwrap() else {
                    panic!()
                };
                assert!(start > scan.start);
                scan.start = start;
                scan.seek = (remaining > 0).then_some(remaining);
            }
            assert!(page(&scan).starts_with("event=819200"));
        }
        assert!(matches!(
            docs.open(&g, "all-bytes.bin", Mode::Preview),
            Ok(Opened::Binary { size: 256, .. })
        ));
        assert!(matches!(
            docs.open(&g, "invalid.txt", Mode::Preview),
            Ok(Opened::Encoding { size: 6, .. })
        ));
        let start = Instant::now();
        let Opened::Text { document } = docs.open(&s, "main.go", Mode::ReadOnly).unwrap() else {
            panic!()
        };
        assert!(document.text.contains("EDDIE_FIRST_SCREEN"));
        let small = start.elapsed().as_micros();
        if i >= 5 {
            values.push(json!({"logClassUs":log,"lineClassUs":single,"backToSmallUs":small,"logHeadUs":first,"logTailUs":last}));
        }
    }
    let mut scan = Slice {
        location: Location {
            ticket: g.ticket.clone(),
            path: "events.log".into(),
        },
        stamp: eddie_host::documents::disk::stamp(&g.boundary.file("events.log").unwrap()).unwrap(),
        start: 0,
        seek: Some(819199),
        hex: false,
    };
    let Answer::Cursor { start, remaining } = read(&g, &scan).unwrap() else {
        panic!()
    };
    scan.start = start;
    scan.seek = Some(remaining);
    sessions.close("bench", ws.generation).unwrap();
    assert!(read(&g, &scan).is_err());
    assert!(docs.open(&g, "events.log", Mode::Full).is_err());
    assert!(g.cancelled());
    println!(
        "{}",
        json!({"samples":values,"peakRssBytes":[rss,peak_rss()],"revoked":true})
    );
}
