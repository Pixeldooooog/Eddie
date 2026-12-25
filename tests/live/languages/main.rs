//! Offline, opt-in host verification. Only private temporary projects can be opened.
mod cases;
use cases::Case;
use eddie_core::{
    commands::{Fault, Result},
    documents::{Mode, Opened},
    languages::{Capability, Document, Lease, REGISTRY},
    workspace::{Access, Ticket},
};
use eddie_host::{
    changes, documents::Documents, executable::Environment, lifecycle::Sessions, lsp,
};
use serde_json::{json, Value};
use std::{
    fs,
    mem::MaybeUninit,
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn memory(pid: u32) -> Option<u64> {
    let mut usage = MaybeUninit::<libc::rusage_info_v0>::uninit();
    // The PID comes from this test's private service slot. No enumeration.
    unsafe {
        if libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V0, usage.as_mut_ptr().cast()) != 0 {
            return None;
        }
        Some(usage.assume_init().ri_phys_footprint)
    }
}
struct Run {
    s: Sessions,
    review: changes::Service,
    svc: lsp::Service,
    ticket: Ticket,
}
impl Run {
    fn call(&self, query: Value) -> Result<Value> {
        let req = json!({"ticket":self.ticket,"query":query});
        let mut attempts = 0;
        loop {
            match self.svc.run(&self.s, "main", &self.review, req_for(&req)?) {
                Err(Fault::Busy) if attempts < 3 => {
                    attempts += 1;
                    thread::sleep(Duration::from_millis(50))
                }
                other => return other,
            }
        }
    }
    fn measure(&self, c: &Case, r: &mut Value) -> Result<()> {
        let g = self.s.grant("main", &self.ticket, Access::Execute)?;
        let docs = Documents::default();
        let before = Instant::now();
        let Opened::Text { document } = docs.read_as(&g, c.path, Mode::ReadOnly, None)? else {
            return Err(Fault::Invalid);
        };
        r["readUs"] = json!(before.elapsed().as_micros());
        let before = Instant::now();
        let lease: Lease =
            serde_json::from_value(self.call(json!({"action":"start","language":c.language}))?)
                .map_err(|_| Fault::Invalid)?;
        r["startMs"] = json!(before.elapsed().as_millis());
        let (pid, version) = self.svc.instance(&g, &lease)?;
        r["serverVersion"] = json!(version);
        r["encoding"] = json!(lease.encoding);
        r["capabilities"] = json!(lease.capabilities);
        let mut doc = Document {
            path: c.path.into(),
            language: c.language.into(),
            document_version: 0,
            text: document.text,
            format: document.format,
            disk: document.disk,
            dirty: false,
        };
        self.call(json!({"action":"sync","lease":lease,"doc":doc,"saved":false}))?;
        let pos = c.position();
        let navigation = |capability: Capability| {
            self.call(json!({"action":"navigate","lease":lease,"query":{"path":c.path,"version":0,"position":pos,"capability":capability,"outgoing":false}}))
        };
        let target = |value: &Value| {
            value["locations"].as_array().is_some_and(|items| {
                items.iter().any(|x| {
                    let t = &x["target"];
                    t["path"] == c.definition
                        && t["start"]["line"] == c.expected_line
                        && t["start"]["utf16"] == c.expected_column
                })
            })
        };
        let nav = Instant::now();
        let mut attempts = 0;
        loop {
            attempts += 1;
            let a = navigation(Capability::Definition);
            if attempts == 1 {
                r["firstMs"] = json!(nav.elapsed().as_millis());
                r["firstExact"] = json!(a.as_ref().is_ok_and(target));
                if let Err(e) = &a {
                    r["firstFailure"] = json!(e)
                }
            }
            if matches!(&a, Err(Fault::Unavailable | Fault::Timeout)) {
                let failure = a.unwrap_err();
                r["failure"] = json!(failure);
                r["definition"] = json!(false);
                r["readAfterFailure"] = json!(matches!(
                    docs.read_as(&g, c.path, Mode::ReadOnly, None)?,
                    Opened::Text { .. }
                ));
                r["reaped"] = json!(
                    unsafe { libc::kill(pid as i32, 0) } == -1
                        && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
                );
                return Ok(());
            }
            if a.as_ref().is_ok_and(target)
                || attempts >= 6
                || nav.elapsed() > Duration::from_secs(10)
            {
                r["definition"] = json!(a.as_ref().is_ok_and(target));
                r["tries"] = json!(attempts);
                r["timeToResultMs"] = json!(nav.elapsed().as_millis());
                if let Err(error) = a {
                    r["definitionError"] = json!(error)
                }
                break;
            }
            thread::sleep(Duration::from_millis(450))
        }
        for (cap, key) in [
            (Capability::References, "references"),
            (Capability::DocumentSymbol, "symbols"),
            (Capability::Hover, "hover"),
            (Capability::Completion, "completion"),
            (Capability::CallHierarchy, "incoming"),
        ] {
            r[key] = match navigation(cap) {
                Ok(v) if cap == Capability::Hover => {
                    json!(v["hover"].as_str().is_some_and(|s| !s.is_empty()))
                }
                Ok(v) => json!(v[if cap == Capability::Completion {
                    "choices"
                } else {
                    "locations"
                }]
                .as_array()
                .map(Vec::len)),
                Err(e) => json!(e),
            }
        }
        for (cap, key) in [
            ("rename", "rename"),
            ("formatting", "format"),
            ("codeAction", "actions"),
        ] {
            let v=self.call(json!({"action":"edits","lease":lease,"query":{"path":c.path,"version":0,"span":{"start":pos,"end":pos},"capability":cap,"tabSize":4,"newName":"newPrice"}}));
            r[key] = match v {
                Err(e) => json!(e),
                Ok(body) => {
                    let res = &body["result"];
                    if res["kind"] == "review" {
                        let rows = res["plan"]["items"].as_array().ok_or(Fault::Invalid)?;
                        let paths = rows
                            .iter()
                            .map(|item| item["path"].as_str().unwrap_or(""))
                            .collect::<Vec<_>>();
                        let both = paths.contains(&c.path) && paths.contains(&c.definition);
                        let replaced = rows.iter().all(|item| {
                            item["hunks"].as_array().is_some_and(|h| {
                                h.iter().any(|v| {
                                    v["added"].as_str().is_some_and(|s| s.contains("newPrice"))
                                })
                            })
                        });
                        json!({"files":paths.len(),"both":both,"newName":replaced})
                    } else if res["kind"] == "options" {
                        json!(res["items"].as_array().map(Vec::len))
                    } else if res["kind"] == "buffer" && key == "rename" {
                        json!({"buffer":true,"newName":res["hunks"].as_array().is_some_and(|h|h.iter().any(|v|v["added"].as_str().is_some_and(|s|s.contains("newPrice"))))})
                    } else {
                        res["kind"].clone()
                    }
                }
            }
        }
        doc.document_version = 1;
        doc.dirty = true;
        doc.text = c.invalid();
        self.call(json!({"action":"sync","lease":lease,"doc":doc,"saved":false}))?;
        let t = Instant::now();
        let mut n = 0;
        loop {
            n += 1;
            let d=self.call(json!({"action":"diagnostics","lease":lease,"path":c.path,"version":1,"pull":n%4==1}))?;
            let exact = d["items"].as_array().is_some_and(|items| {
                items.iter().any(|a| {
                    a["documentVersion"] == 1
                        && a["target"]["path"] == c.path
                        && a["target"]["start"] == pos
                })
            });
            if exact || t.elapsed() > Duration::from_secs(5) {
                r["diagnostic"] = json!(exact);
                r["unversioned"] = d["unversioned"].clone();
                r["diagnosticMs"] = json!(t.elapsed().as_millis());
                break;
            }
            thread::sleep(Duration::from_millis(220))
        }
        r["unchanged"] = json!(
            fs::read_to_string(g.boundary.path().join(c.path)).unwrap() == c.source
                && c.extra.is_none_or(|(path, value)| fs::read_to_string(
                    g.boundary.path().join(path)
                )
                .unwrap()
                    == value)
        );
        r["footprintBytes"] = json!(memory(pid));
        let before = Instant::now();
        self.call(json!({"action":"close","lease":lease,"path":c.path,"version":1}))?;
        self.call(json!({"action":"stop","lease":lease}))?;
        r["stopMs"] = json!(before.elapsed().as_millis());
        r["reaped"] = json!(
            unsafe { libc::kill(pid as i32, 0) } == -1
                && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        );
        r["readAfterStop"] = json!(matches!(
            docs.read_as(&g, c.path, Mode::ReadOnly, None)?,
            Opened::Text { .. }
        ));
        Ok(())
    }
}

fn req_for(raw: &Value) -> Result<lsp::Request> {
    serde_json::from_value(raw.clone()).map_err(|_| Fault::Invalid)
}
fn run(dir: &Path, c: &Case) -> Result<Value> {
    let root = dir.join("project");
    fs::create_dir(&root).unwrap();
    c.write(&root);
    let s = Sessions::new(dir.join("state"));
    let ws = s.open("main", 0, vec![root], false)?;
    let ticket = ws.roots[0].ticket.clone();
    s.trust("main", &ticket, true)?;
    let runner = Run {
        s,
        ticket,
        review: changes::Service::new(dir.join("review")),
        svc: lsp::Service::default(),
    };
    let mut r = json!({"language":c.language});
    if let Err(e) = runner.measure(c, &mut r) {
        r["failure"] = json!(e);
        let g = runner.s.grant("main", &runner.ticket, Access::Browse)?;
        r["readAfterFailure"] = json!(matches!(
            Documents::default().read_as(&g, c.path, Mode::ReadOnly, None)?,
            Opened::Text { .. }
        ));
    }
    runner.svc.release(&runner.ticket.token)?;
    Ok(r)
}
fn main() {
    if std::env::args().nth(1).as_deref() != Some("--synthetic") {
        eprintln!("Specify --synthetic");
        std::process::exit(2)
    }
    let temp = tempfile::tempdir().unwrap();
    for (key, sub) in [
        ("HOME", "home"),
        ("TMPDIR", "tmp"),
        ("GOPATH", "go"),
        ("CARGO_HOME", "cargo"),
    ] {
        let item = temp.path().join(sub);
        fs::create_dir(&item).unwrap();
        std::env::set_var(key, item);
    }
    let env = Environment::new(vec![temp.path().into()]);
    for p in &REGISTRY.packs {
        println!("{}", json!({"probe":lsp::discover(&env,&p.id).unwrap()}));
    }
    for c in cases::cases() {
        if std::env::args().nth(2).is_some_and(|arg| arg != c.language) {
            continue;
        }
        let folder = tempfile::tempdir_in(temp.path()).unwrap();
        let result =
            run(folder.path(), &c).unwrap_or_else(|e| json!({"language":c.language,"failure":e}));
        println!("{result}");
    }
}
