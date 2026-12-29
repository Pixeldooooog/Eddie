mod local;
use crate::{
    executable::Environment, io, lifecycle::Sessions, lock, opaque, process::capture_until,
};
use eddie_core::{
    catalog,
    commands::{Fault, Result},
    otto::{visible, Focus, Gate, Origin, Response, REGISTRY},
    workspace::Ticket,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const ADAPTER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/adapter.mjs"));
pub fn bundled() -> bool {
    !ADAPTER.is_empty()
}
const TIMEOUT: Duration = Duration::from_secs(15);
#[derive(Default)]
pub struct Service {
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "action")]
pub enum Request {
    Cancel,
    Ask {
        generation: u32,
        ticket: Option<Ticket>,
        question: String,
        focus: Focus,
        document: bool,
        preview: bool,
        online: bool,
    },
}
impl Service {
    pub fn cancel(&self, window: &str) -> Result<()> {
        if let Some(token) = lock(&self.running)?.get(window) {
            token.store(true, Ordering::Release);
        }
        Ok(())
    }
    pub fn run(&self, s: &Sessions, window: &str, action: Request) -> Result<Response> {
        let Request::Ask {
            generation,
            ticket,
            question,
            focus,
            document,
            preview,
            online,
        } = action
        else {
            self.cancel(window)?;
            return Ok(Response {
                version: 1,
                origin: Origin::Local,
                suggestions: vec![],
            });
        };
        let state = s.current(window)?;
        if state.generation != generation {
            return Err(Fault::Stale);
        }
        let project = match ticket {
            Some(ref t) => {
                let root = eddie_core::trust::authorize(
                    &state,
                    window,
                    t,
                    eddie_core::workspace::Access::Browse,
                )?;
                root.trusted && !root.single_file
            }
            None => false,
        };
        if question.trim().is_empty()
            || question.len() > 1024
            || question.chars().any(char::is_control)
        {
            return Err(Fault::Invalid);
        }
        if !online {
            let suggestions = local::suggestions(&question, focus, preview);
            for item in &suggestions {
                item.validate(document, project)?;
            }
            return Ok(Response {
                version: 1,
                origin: Origin::Local,
                suggestions,
            });
        }
        let flag = Arc::new(AtomicBool::new(false));
        {
            let mut jobs = lock(&self.running)?;
            if jobs.len() >= 3 || jobs.contains_key(window) {
                return Err(Fault::Busy);
            }
            jobs.insert(window.into(), flag.clone());
        }
        let result = (|| {
            let env = Environment::for_window(s, window)?;
            let id = opaque();
            let until = Instant::now() + TIMEOUT;
            let commands = REGISTRY
                .iter()
                .filter(|c| {
                    visible(&c.id, document).is_ok() && (preview || !c.id.ends_with(".preview"))
                })
                .map(|c| json!({"id":c.id,"title":c.title,"input":c.input}))
                .collect::<Vec<_>>();
            let keys = catalog::catalog()
                .into_iter()
                .map(|d| d.key)
                .collect::<Vec<_>>();
            let input = json!({"request":id,"question":question,"commands":commands,"keys":keys,"focus":focus});
            let bytes = execute(&env, input.to_string().as_bytes(), &flag)?;
            let proposal =
                Gate::new(id, until, document, project, preview).accept(&bytes, Instant::now())?;
            Ok(Response {
                version: 1,
                origin: Origin::Otto,
                suggestions: vec![proposal],
            })
        })();
        lock(&self.running)?.remove(window);
        if flag.load(Ordering::Acquire) {
            return Err(Fault::Cancelled);
        }
        if s.current(window)?.generation != generation {
            return Err(Fault::Stale);
        }
        result
    }
}
fn execute(env: &Environment, input: &[u8], flag: &AtomicBool) -> Result<Vec<u8>> {
    if ADAPTER.is_empty() {
        return Err(Fault::Unavailable);
    }
    let mut cmd = env.command(&env.resolve("bun", None)?)?;
    let dir = tempfile::tempdir().map_err(io)?;
    let entry = dir.path().join("host.mjs");
    std::fs::write(&entry, ADAPTER).map_err(io)?;
    cmd.current_dir(dir.path())
        .env_clear()
        .env("HOME", dir.path())
        .args(["--no-install", "--no-env-file"])
        .arg(entry);
    for key in [
        "EDDIE_OTTO_PROTOCOL",
        "EDDIE_OTTO_MODEL",
        "EDDIE_OTTO_URL",
        "EDDIE_OTTO_KEY",
    ] {
        let value = std::env::var_os(key)
            .filter(|v| !v.is_empty())
            .ok_or(Fault::Unavailable)?;
        cmd.env(key, value);
    }
    let report = capture_until(&mut cmd, Some(input), 16384, TIMEOUT, || {
        flag.load(Ordering::Acquire)
    })?;
    if !report.status.success() {
        return Err(Fault::Unavailable);
    }
    Ok(report.bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_an_inflight_request_stops_the_process() {
        let now = Instant::now();
        let result = capture_until(
            std::process::Command::new("/bin/sleep").arg("10"),
            None,
            128,
            TIMEOUT,
            || now.elapsed() > Duration::from_millis(60),
        );
        assert!(matches!(result, Err(Fault::Cancelled)));
        assert!(now.elapsed() < Duration::from_secs(3));
    }
}
