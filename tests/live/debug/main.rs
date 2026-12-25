//! Opt-in DAP exercise. Only compile and launch files written below in private temporary roots.
use eddie_core::{
    commands::{Fault, Result},
    tools::debug::Session,
    workspace::Access,
};
use eddie_host::{debug, files::operations::Operations, lifecycle::Sessions};
use serde_json::{json, Value};
use std::{
    fs,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const C:&str="int main(void) {\n  int counter = 7;\n  counter += 2;\n  counter += 3;\n  return counter == 12 ? 0 : 1;\n}\n";
const GO:&str="package main\nfunc main() {\n  counter := 7\n  counter += 2\n  counter += 3\n  println(counter)\n}\n";
const PY: &str = "counter = 7\ncounter += 2\ncounter += 3\nprint(counter)\n";
fn check(adapter: &str, r: &mut Value) -> Result<()> {
    let dir = tempfile::tempdir().map_err(eddie_host::io)?;
    let root = dir.path().join("src");
    fs::create_dir(&root).map_err(eddie_host::io)?;
    let (source, body, line) = match adapter {
        "lldb" => ("main.c", C, 3),
        "delve" => ("main.go", GO, 4),
        "python" => ("main.py", PY, 2),
        _ => return Err(Fault::Invalid),
    };
    fs::write(root.join(source), body).map_err(eddie_host::io)?;
    let s = Sessions::new(dir.path().join("state"));
    let ws = s.open("check", 0, vec![root.clone()], false)?;
    let ticket = ws.roots[0].ticket.clone();
    s.trust("check", &ticket, true)?;
    let g = s.grant("check", &ticket, Access::Execute)?;
    let svc = debug::Service::default();
    let ops = Operations::new(dir.path().join("trash"));
    let call = |query: Value| -> Result<Value> {
        let req = json!({"ticket":ticket,"query":query});
        for _ in 0..5 {
            match svc.run(
                &s,
                "check",
                &ops,
                serde_json::from_value(req.clone()).map_err(|_| Fault::Invalid)?,
            ) {
                Err(Fault::Busy) => thread::sleep(Duration::from_millis(30)),
                other => return other,
            }
        }
        Err(Fault::Busy)
    };
    let found = call(json!({"action":"discover"}))?;
    if !found
        .as_array()
        .ok_or(Fault::Invalid)?
        .iter()
        .any(|v| v["adapter"] == adapter && v["path"].is_string())
    {
        return Err(Fault::Missing);
    }
    r["found"] = json!(true);
    r["at"] = json!("compile");
    let program = if adapter == "python" {
        source
    } else {
        "sample"
    };
    if adapter != "python" {
        let mut c = if adapter == "lldb" {
            let mut cmd = Command::new("/usr/bin/clang");
            cmd.args(["-O0", "-g", "main.c", "-o", program]);
            cmd
        } else {
            let mut cmd = Command::new("go");
            cmd.args(["build", "-gcflags=all=-N -l", "-o", program, "main.go"]);
            cmd
        };
        let result = c
            .current_dir(&root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", dir.path())
            .env("TMPDIR", dir.path())
            .env("GOPROXY", "off")
            .env("GOTOOLCHAIN", "local")
            .env("GOTELEMETRY", "off")
            .env("GOCACHE", dir.path().join("cache"))
            .output()
            .map_err(eddie_host::io)?;
        if !result.status.success() {
            return Err(Fault::Unavailable);
        }
    }
    r["at"] = json!("preview");
    let cfg = json!({"adapter":adapter,"program":program,"cwd":"","args":[],"env":{"EDDIE_TEST":"synthetic_not_exported"},"stopOnEntry":false,"breakpoints":[{"path":source,"line":line,"condition":"counter == 7"}]});
    let plan = call(json!({"action":"preview","config":cfg}))?;
    if plan.to_string().contains("synthetic_not_exported") {
        return Err(Fault::Forbidden);
    }
    let session: Session =
        serde_json::from_value(plan["session"].clone()).map_err(|_| Fault::Invalid)?;
    let run = |command: Value| call(json!({"action":"run","session":session,"command":command}));
    let stopped = |mut val: Value| -> Result<Value> {
        let until = Instant::now() + Duration::from_secs(8);
        while Instant::now() < until {
            match val["state"].as_str() {
                Some("stopped") => return Ok(val),
                Some("exited" | "failed") => return Err(Fault::DebugExited),
                _ => (),
            }
            thread::sleep(Duration::from_millis(80));
            val = run(json!({"kind":"poll"}))?;
        }
        Err(Fault::Timeout)
    };
    r["at"] = json!("launch");
    let start = call(json!({"action":"start","session":session,"config":cfg}))?;
    let pid = svc.instance(&g, &session)?;
    let inspect = || -> Result<()> {
        r["at"] = json!("breakpoint");
        let first = stopped(start)?;
        r["verified"] = first["breakpoints"][0]["verified"].clone();
        let stop = first["stop"].clone();
        let query = |q: Value| run(json!({"kind":"inspect","stop":stop,"query":q}));
        let stack = query(json!({"kind":"stack","thread":null}))?;
        let f = &stack["frames"][0];
        if f["path"] != source || f["line"] != line {
            return Err(Fault::Changed);
        }
        r["hit"] = json!(true);
        r["at"] = json!("variable");
        let scopes = query(json!({"kind":"scopes","frame":f["id"]}))?;
        let mut seen = false;
        for scope in scopes.as_array().ok_or(Fault::Invalid)?.iter().take(3) {
            if scope["reference"] == 0 {
                continue;
            }
            let vars = query(json!({"kind":"variables","reference":scope["reference"],"start":0}))?;
            if vars
                .as_array()
                .ok_or(Fault::Invalid)?
                .iter()
                .any(|v| v["name"] == "counter" && v["value"] == "7")
            {
                seen = true;
                break;
            }
        }
        r["variable"] = json!(seen);
        if !seen {
            return Err(Fault::Invalid);
        }
        r["at"] = json!("step");
        let next = stopped(run(json!({"kind":"move","stop":stop,"step":"next"}))?)?;
        let stack = run(
            json!({"kind":"inspect","stop":next["stop"],"query":{"kind":"stack","thread":null}}),
        )?;
        if stack["frames"][0]["line"] != line + 1 {
            return Err(Fault::Changed);
        }
        r["step"] = json!(true);
        r["at"] = json!("continue");
        run(json!({"kind":"move","stop":next["stop"],"step":"continue"}))?;
        Ok(())
    }();
    let _ = call(json!({"action":"stop","session":session}));
    r["reaped"] = json!(unsafe { libc::kill(pid as i32, 0) } != 0);
    inspect?;
    r["at"] = json!("complete");
    Ok(())
}
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert_eq!(args.first().map(String::as_str), Some("--synthetic"));
    for adapter in ["lldb", "delve", "python"] {
        if args.len() > 1 && !args.iter().any(|v| v == adapter) {
            continue;
        }
        let mut r = json!({"adapter":adapter,"at":"discover"});
        if let Err(e) = check(adapter, &mut r) {
            r["failure"] = json!(e);
        }
        println!("{r}");
    }
}
