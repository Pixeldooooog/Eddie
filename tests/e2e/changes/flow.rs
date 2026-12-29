use eddie_core::{
    changes::{Phase, Receipt},
    commands::{Fault, Result},
    workspace::{Access, Ticket},
};
use eddie_host::{
    changes::Service,
    documents::Documents,
    files::operations::Operations,
    lifecycle::Sessions,
    search::{scan, Query},
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
use tempfile::tempdir;

struct Workspace {
    ticket: Ticket,
    sessions: Sessions,
    service: Service,
    docs: Documents,
    ops: Operations,
}
impl Workspace {
    fn open(base: &Path) -> Self {
        let sessions = Sessions::new(base.join("metadata"));
        let ticket = sessions
            .open("win", 0, vec![base.join("src")], false)
            .unwrap()
            .roots
            .remove(0)
            .ticket;
        sessions.trust("win", &ticket, true).unwrap();
        Self {
            sessions,
            ticket,
            service: Service::new(base.join("log")),
            docs: Documents::default(),
            ops: Operations::new(base.join("bin")),
        }
    }
    fn run(&self, query: Value) -> Result<Value> {
        self.service.run(
            &self.sessions,
            "win",
            &self.docs,
            &self.ops,
            serde_json::from_value(json!({"ticket":self.ticket,"query":query})).unwrap(),
        )
    }
    fn preview(&self) -> Value {
        let query = json!({"id":"fixture","mode":"text","term":"item([0-9]+)","pattern":true,
            "caseSensitive":true,"visibility":{"hidden":false,"ignored":false,"excluded":false},"path":"","limit":10000,"buffers":{}});
        let q: Query = serde_json::from_value(query.clone()).unwrap();
        let mut hits = vec![];
        let grant = self
            .sessions
            .grant("win", &self.ticket, Access::Browse)
            .unwrap();
        let result = scan(&grant, &q, &AtomicBool::new(false), |hit| {
            hits.push(hit);
            Ok(())
        })
        .unwrap();
        assert!(!result.truncated);
        assert_eq!(hits.len(), 20);
        self.run(json!({"action":"replace","query":query,"hits":hits,"replacement":"编号 $1"}))
            .unwrap()["plan"]
            .clone()
    }
}
fn seed(dir: &Path) {
    fs::create_dir(dir.join("src")).unwrap();
    for i in 0..10 {
        fs::write(
            dir.join(format!("src/{i}.txt")),
            "\u{feff}🍎item42\r\nanchor\nitem7",
        )
        .unwrap()
    }
}
fn read(base: &Path, i: usize) -> String {
    fs::read_to_string(base.join(format!("src/{i}.txt"))).unwrap()
}
fn pick(plan: &Value, how_many: usize) -> Value {
    let picks = (0..how_many)
        .map(|i| json!({"path":format!("{i}.txt"),"hunks":[0]}))
        .collect::<Vec<_>>();
    json!({"action":"apply","id":plan["id"],"bindings":[],"picks":picks})
}
const BEFORE: &str = "\u{feff}🍎item42\r\nanchor\nitem7";
const AFTER: &str = "\u{feff}🍎编号 42\r\nanchor\nitem7";

#[test]
fn a11_replace_only_selected_blocks_preflight_all_and_reject_repeat() {
    let dir = tempdir().unwrap();
    let base = dir.path();
    seed(base);
    let ws = Workspace::open(base);
    let plan = ws.preview();
    assert_eq!(plan["items"].as_array().unwrap().len(), 10);
    fs::write(base.join("src/2.txt"), "external").unwrap();
    assert_eq!(ws.run(pick(&plan, 3)), Err(Fault::Conflict));
    assert_eq!(read(base, 0), BEFORE);
    fs::write(base.join("src/2.txt"), BEFORE).unwrap();
    let plan = ws.preview();
    let selected = pick(&plan, 3);
    let done = ws.run(selected.clone()).unwrap();
    assert_eq!(done["receipt"]["complete"], true);
    assert_eq!(ws.run(selected), Err(Fault::Stale));
    assert_eq!(read(base, 0), AFTER);
    assert_eq!(read(base, 3), BEFORE);
    let id = &done["receipt"]["id"];
    let undo = ws
        .run(json!({"action":"undo","id":id,"paths":["1.txt"]}))
        .unwrap();
    let r=ws.run(json!({"action":"apply","id":undo["id"],"bindings":[],"picks":[{"path":"1.txt","hunks":[0]}]})).unwrap();
    assert_eq!(r["receipt"]["entries"][0]["phase"], "reverted");
    assert_eq!(read(base, 1), BEFORE);
    assert_eq!(read(base, 2), AFTER);
}
#[test]
fn a11_restart_during_fifth_file_never_replays() {
    if let Some(dir) = std::env::var_os("EDDIE_CHANGE_FIXTURE") {
        let ws = Workspace::open(&PathBuf::from(dir));
        let request = json!({"ticket":ws.ticket,"query":pick(&ws.preview(),10)});
        ws.service
            .run_observed(
                &ws.sessions,
                "win",
                &ws.docs,
                &ws.ops,
                serde_json::from_value(request).unwrap(),
                |r: &Receipt| {
                    if r.entries[4].phase == Phase::Writing {
                        std::process::exit(65)
                    }
                },
            )
            .unwrap();
        panic!("expected interruption")
    }
    let dir = tempdir().unwrap();
    let base = dir.path();
    seed(base);
    let code = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a11_restart_during_fifth_file_never_replays"])
        .env("EDDIE_CHANGE_FIXTURE", base)
        .status()
        .unwrap();
    assert_eq!(code.code(), Some(65));
    let ws = Workspace::open(base);
    let history = ws.run(json!({"action":"history"})).unwrap();
    assert_eq!(history[0]["complete"], false);
    let g = ws
        .sessions
        .grant("win", &ws.ticket, Access::Browse)
        .unwrap();
    let inventory = ws.service.inventory().unwrap();
    assert_eq!(inventory.len(), 1);
    let checked = ws.service.reconcile(&g, &inventory[0].id).unwrap();
    assert_eq!(checked[3].observed, "target");
    assert_eq!(checked[4].observed, "original");
    assert_eq!(checked[4].phase, Phase::Writing);
    assert_eq!(history[0]["entries"][3]["phase"], "applied");
    assert_eq!(history[0]["entries"][4]["phase"], "writing");
    assert_eq!(history[0]["entries"][5]["phase"], "pending");
    assert_eq!(read(base, 3), AFTER);
    assert_eq!(read(base, 4), BEFORE);
    assert_eq!(read(base, 5), BEFORE);
    assert_eq!(ws.run(json!({"action":"history"})).unwrap(), history);
}
