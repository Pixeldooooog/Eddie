//! Native S4 diagnostics. No GUI start, no access outside the fixed synthetic files.
use eddie_core::{
    documents::{Mode, Opened},
    workspace::Access,
};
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
            values.push(json!({"logClassUs":log,"lineClassUs":single,"backToSmallUs":small}));
        }
    }
    sessions.close("bench", ws.generation).unwrap();
    assert!(docs.open(&g, "events.log", Mode::Full).is_err());
    assert!(g.cancelled());
    println!(
        "{}",
        json!({"samples":values,"peakRssBytes":[rss,peak_rss()],"revoked":true})
    );
}
