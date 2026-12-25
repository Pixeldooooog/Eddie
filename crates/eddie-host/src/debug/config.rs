use crate::{
    boundary::{real_path, Identity},
    documents::disk,
    executable::Environment,
    files::operations::Operations,
    framing::Channel,
    io,
    lifecycle::Grant,
};
use eddie_core::{
    commands::{Fault, Result},
    tools::debug::{Adapter, Breakpoint, Config},
    workspace::Access,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    os::{
        fd::AsRawFd,
        unix::{fs::PermissionsExt, net::UnixListener, process::CommandExt},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(super) fn discover(env: &Environment, adapter: Adapter) -> Result<PathBuf> {
    match adapter {
        Adapter::Lldb => env.resolve("lldb-dap", None).or_else(|_| {
            env.resolve(
                "",
                Some(Path::new(
                    "/Applications/Xcode.app/Contents/Developer/usr/bin/lldb-dap",
                )),
            )
        }),
        Adapter::Delve => env.resolve("dlv", None),
        Adapter::Python => env.resolve("debugpy-adapter", None),
    }
}
pub(super) fn sources(
    g: &Grant,
    ops: &Operations,
    bps: &[Breakpoint],
) -> Result<BTreeMap<String, Vec<Value>>> {
    if bps.len() > 256 {
        return Err(Fault::Limit);
    }
    let mut lines = HashSet::new();
    let mut result = BTreeMap::<String, Vec<Value>>::new();
    for b in bps {
        if b.line == 0
            || !lines.insert((&b.path, b.line))
            || b.condition
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.len() > 1024 || s.chars().any(char::is_control))
        {
            return Err(Fault::Invalid);
        }
        let f = g.boundary.file(&b.path)?;
        let path = real_path(&f)?;
        if ops.protected(&path)? {
            return Err(Fault::Conflict);
        }
        let mut entry = json!({"line":b.line});
        if let Some(cond) = &b.condition {
            entry["condition"] = json!(cond);
        }
        result.entry(b.path.clone()).or_default().push(entry);
    }
    if result.len() > 32 {
        return Err(Fault::Limit);
    }
    Ok(result)
}
pub(super) struct Prepared {
    pub view: Value,
    pub fingerprint: String,
    pub launch: Value,
    pub sources: BTreeMap<String, Vec<Value>>,
    pub adapter: Adapter,
    path: PathBuf,
    cwd: File,
    args: Vec<&'static str>,
}
fn env_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && !key.as_bytes()[0].is_ascii_digit()
        && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
impl Prepared {
    pub fn new(g: &Grant, ops: &Operations, env: &Environment, config: &Config) -> Result<Self> {
        drop(g.guard(Access::Execute)?);
        let path = discover(env, config.adapter)?;
        let program = g.boundary.file(&config.program)?;
        let target = real_path(&program)?;
        if ops.protected(&target)? {
            return Err(Fault::Conflict);
        }
        if config.adapter != Adapter::Python
            && program.metadata().map_err(io)?.permissions().mode() & 0o111 == 0
        {
            return Err(Fault::Denied);
        }
        if config.args.len() > 128
            || config.env.len() > 64
            || config
                .args
                .iter()
                .any(|a| a.len() > 4096 || a.chars().any(char::is_control))
            || config
                .env
                .iter()
                .any(|(key, val)| !env_key(key) || val.len() > 4096 || val.contains('\0'))
        {
            return Err(Fault::Invalid);
        }
        let cwd = g.boundary.dir(&config.cwd)?;
        let base = real_path(&cwd)?;
        let args = match config.adapter {
            Adapter::Lldb => vec!["--repl-mode", "variable"],
            Adapter::Delve => vec!["dap"],
            Adapter::Python => vec![],
        };
        let sources = sources(g, ops, &config.breakpoints)?;
        let mut stamps = vec![
            disk::stamp(&program)?,
            disk::stamp(&File::open(&path).map_err(io)?)?,
            Identity::from(&cwd.metadata().map_err(io)?).key(),
        ];
        for source in sources.keys() {
            stamps.push(disk::stamp(&g.boundary.file(source)?)?);
        }
        let view = json!({"adapter":config.adapter,"tool":path,"flags":args,"program":target,"cwd":base,"args":config.args,"environment":config.env.keys().collect::<Vec<_>>(),"breakpoints":config.breakpoints,"stopOnEntry":config.stop_on_entry});
        let fingerprint = disk::digest(
            &serde_json::to_vec(&(&view, config, stamps)).map_err(|_| Fault::Invalid)?,
        );
        let mut launch = json!({"request":"launch","name":"Eddie","program":target,"cwd":base,"env":config.env,"args":config.args,"stopOnEntry":config.stop_on_entry});
        match config.adapter {
            Adapter::Lldb => {
                launch["disableASLR"] = json!(false);
                launch["runInTerminal"] = json!(false);
                launch["console"] = json!("internalConsole");
            }
            Adapter::Delve => {
                launch["mode"] = json!("exec");
                launch["outputMode"] = json!("remote");
            }
            Adapter::Python => {
                launch["type"] = json!("python");
                launch["console"] = json!("internalConsole");
                launch["subProcess"] = json!(false);
                launch["redirectOutput"] = json!(true);
            }
        }
        Ok(Self {
            view,
            fingerprint,
            launch,
            sources,
            adapter: config.adapter,
            path,
            cwd,
            args,
        })
    }
    pub fn spawn(
        &self,
        g: &Grant,
        env: &Environment,
        home: &Path,
        cancel: impl Fn() -> bool,
    ) -> Result<Channel> {
        let mut cmd = env.command(&self.path)?;
        cmd.env_clear()
            .env("HOME", home)
            .env("TMPDIR", home)
            .env("PATH", env.path()?)
            .env("LANG", "en_US.UTF-8")
            .env("GOPROXY", "off")
            .env("GOTOOLCHAIN", "local")
            .env("GOTELEMETRY", "off")
            .env("PYTHONNOUSERSITE", "1")
            .args(&self.args);
        let dir = self.cwd.try_clone().map_err(io)?;
        // Use the exact directory approved by the user, independent of later path lookups.
        unsafe {
            cmd.pre_exec(move || {
                if libc::fchdir(dir.as_raw_fd()) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        if cancel() {
            return Err(Fault::Cancelled);
        }
        let _live = g.guard(Access::Execute)?;
        if self.adapter == Adapter::Delve {
            let path = home.join("dap");
            let listener = UnixListener::bind(&path).map_err(io)?;
            cmd.arg(format!(
                "--client-addr=unix:{}",
                path.to_str().ok_or(Fault::InvalidPath)?
            ));
            Channel::local(
                &mut cmd,
                listener,
                Instant::now() + Duration::from_secs(3),
                cancel,
            )
        } else {
            Channel::spawn(&mut cmd)
        }
    }
}
