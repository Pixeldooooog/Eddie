use super::{config, peer::Peer, Command};
use crate::{boundary::real_path, files::operations::Operations};
use eddie_core::{
    commands::{Fault, Result},
    tools::debug::{Frame, State, Step, Variable},
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};
pub(super) struct Client {
    pub peer: Peer,
    conditional: bool,
    files: HashSet<String>,
    verified: Vec<Value>,
    loaded: u32,
    frames: HashSet<i64>,
    references: HashSet<i64>,
}
fn small(v: &Value) -> String {
    v.as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .take(4096)
        .collect()
}
fn id(v: &Value) -> Result<i64> {
    v.as_i64()
        .filter(|n| *n >= 0 && *n < 1 << 53)
        .ok_or(Fault::Invalid)
}
impl Client {
    pub fn connect(
        mut peer: Peer,
        launch: Value,
        points: BTreeMap<String, Vec<Value>>,
    ) -> Result<Self> {
        let until = Instant::now() + Duration::from_secs(20);
        let caps=peer.ask("initialize",json!({"clientID":"eddie","clientName":"Eddie","adapterID":"eddie","pathFormat":"path","linesStartAt1":true,"columnsStartAt1":true,"supportsVariableType":true,"supportsVariablePaging":true,"supportsRunInTerminalRequest":false,"supportsStartDebuggingRequest":false,"supportsProgressReporting":false}))?;
        let launch = peer.send("launch", launch)?;
        peer.initialized(launch, until)?;
        let mut client = Self {
            peer,
            files: HashSet::new(),
            conditional: caps["supportsConditionalBreakpoints"] == true,
            verified: vec![],
            loaded: 0,
            frames: HashSet::new(),
            references: HashSet::new(),
        };
        client.set(points, until)?;
        if caps["supportsConfigurationDoneRequest"] == true {
            let id = client.peer.send("configurationDone", json!({}))?;
            client.peer.wait(id, until)?;
        }
        client.peer.wait(launch, until)?;
        if client.peer.state == State::Starting {
            client.peer.state = State::Running;
        }
        client.peer.children.scan(client.peer.io.pid());
        Ok(client)
    }
    fn set(&mut self, mut files: BTreeMap<String, Vec<Value>>, until: Instant) -> Result<()> {
        if !self.conditional && files.values().flatten().any(|v| v["condition"].is_string()) {
            return Err(Fault::DebugRejected);
        }
        let current = files.keys().cloned().collect();
        for path in &self.files {
            files.entry(path.clone()).or_default();
        }
        let mut verified = vec![];
        for (path, points) in files {
            let absolute = real_path(&self.peer.grant.boundary.file(&path)?)?;
            let request = self.peer.send(
                "setBreakpoints",
                json!({"source":{"path":absolute},"breakpoints":points,"sourceModified":false}),
            )?;
            let result = self.peer.wait(request, until)?;
            for (i, point) in points.iter().enumerate() {
                let resolved = &result["breakpoints"][i];
                verified.push(json!({"path":path,"line":point["line"],"verified":resolved["verified"]==true,"actual":resolved["line"].as_u64().unwrap_or_else(||point["line"].as_u64().unwrap_or(0))}));
            }
        }
        self.verified = verified;
        self.files = current;
        Ok(())
    }
    pub fn status(&mut self) -> Value {
        json!({"state":self.peer.state,"stop":self.peer.stop,"thread":self.peer.thread,"reason":self.peer.reason,
            "output":std::mem::take(&mut self.peer.output),"clipped":std::mem::take(&mut self.peer.clipped),"breakpoints":self.verified})
    }
    fn path(&self, absolute: &str) -> Option<String> {
        let b = &self.peer.grant.boundary;
        let path = Path::new(absolute).strip_prefix(b.path()).ok()?.to_str()?;
        b.file(path).ok()?;
        Some(path.into())
    }
    fn stopped(&self, stop: u32) -> Result<()> {
        if self.peer.state != State::Stopped || stop != self.peer.stop {
            return Err(Fault::Stale);
        }
        Ok(())
    }
    fn threads(&mut self) -> Result<Vec<Value>> {
        let data = self.peer.ask("threads", json!({}))?;
        data["threads"]
            .as_array()
            .ok_or(Fault::Invalid)?
            .iter()
            .take(128)
            .map(|t| Ok(json!({"id":id(&t["id"])?,"name":small(&t["name"])})))
            .collect()
    }
    fn stack(&mut self, thread: Option<i64>) -> Result<Value> {
        let stop = self.peer.stop;
        let threads = self.threads()?;
        let preferred = thread.or(self.peer.thread);
        let selected = threads
            .iter()
            .find(|v| v["id"].as_i64() == preferred)
            .or(threads.first())
            .ok_or(Fault::DebugRejected)?;
        let current = id(&selected["id"])?;
        let data = self.peer.ask(
            "stackTrace",
            json!({"threadId":current,"startFrame":0,"levels":100}),
        )?;
        self.stopped(stop)?;
        self.loaded = stop;
        self.frames.clear();
        self.references.clear();
        let mut frames = vec![];
        for f in data["stackFrames"]
            .as_array()
            .ok_or(Fault::Invalid)?
            .iter()
            .take(100)
        {
            let frame = Frame {
                id: id(&f["id"])?,
                name: small(&f["name"]),
                path: f["source"]["path"].as_str().and_then(|s| self.path(s)),
                line: f["line"].as_u64().unwrap_or(1).clamp(1, u32::MAX as u64) as u32,
                column: f["column"].as_u64().unwrap_or(1).clamp(1, u32::MAX as u64) as u32,
            };
            self.frames.insert(frame.id);
            frames.push(frame);
        }
        self.peer.thread = Some(current);
        Ok(json!({"thread":current,"threads":threads,"frames":frames}))
    }
    fn variables(&mut self, values: &[Value]) -> Result<Value> {
        let mut list = vec![];
        for v in values.iter().take(200) {
            let reference = id(&v["variablesReference"])?;
            if reference > 0 {
                if self.references.len() >= 4096 {
                    return Err(Fault::Limit);
                }
                self.references.insert(reference);
            }
            list.push(Variable {
                name: small(&v["name"]),
                value: small(v.get("result").unwrap_or(&v["value"])),
                kind: small(&v["type"]),
                reference,
            });
        }
        Ok(json!(list))
    }
    fn step(&mut self, step: Step, stop: u32) -> Result<Value> {
        if !step.allowed(self.peer.state) || stop != self.peer.stop {
            return Err(Fault::Stale);
        }
        let thread = if let Some(id) = self.peer.thread {
            id
        } else {
            let threads = self.threads()?;
            id(&threads.first().ok_or(Fault::DebugRejected)?["id"])?
        };
        let method = match step {
            Step::Continue => "continue",
            Step::Pause => "pause",
            Step::Next => "next",
            Step::Into => "stepIn",
            Step::Out => "stepOut",
        };
        self.peer.ask(method, json!({"threadId":thread}))?;
        if step != Step::Pause && self.peer.stop == stop && self.peer.state != State::Exited {
            self.peer.state = State::Running;
            self.peer.reason.clear();
        }
        Ok(self.status())
    }
    pub fn request(&mut self, ops: &Operations, cmd: Command) -> Result<Value> {
        self.peer.drain()?;
        if matches!(cmd, Command::Poll) {
            return Ok(self.status());
        }
        if self.peer.state == State::Exited {
            return Err(Fault::DebugExited);
        }
        match cmd {
            Command::Poll => Ok(self.status()),
            Command::Move { step, stop } => self.step(step, stop),
            Command::Breakpoints { points } => {
                let paths = config::sources(&self.peer.grant, ops, &points)?;
                self.set(paths, Instant::now() + Duration::from_secs(8))?;
                Ok(self.status())
            }
            Command::Inspect { stop, query } => {
                self.stopped(stop)?;
                if !matches!(query, super::Inspect::Stack { .. }) && stop != self.loaded {
                    return Err(Fault::Stale);
                }
                let val = self.inspect(query)?;
                self.stopped(stop)?;
                Ok(val)
            }
        }
    }
    fn inspect(&mut self, query: super::Inspect) -> Result<Value> {
        use super::Inspect;
        match query {
            Inspect::Stack { thread } => self.stack(thread),
            Inspect::Scopes { frame } if self.frames.contains(&frame) => {
                let response = self.peer.ask("scopes", json!({"frameId":frame}))?;
                self.variables(response["scopes"].as_array().ok_or(Fault::Invalid)?)
            }
            Inspect::Variables { reference, start }
                if self.references.contains(&reference) && start <= 100_000 =>
            {
                let response = self.peer.ask(
                    "variables",
                    json!({"variablesReference":reference,"start":start,"count":200}),
                )?;
                self.variables(response["variables"].as_array().ok_or(Fault::Invalid)?)
            }
            Inspect::Evaluate { frame, expression }
                if self.frames.contains(&frame)
                    && !expression.is_empty()
                    && expression.len() <= 1024
                    && !expression.chars().any(char::is_control) =>
            {
                let result = self.peer.ask(
                    "evaluate",
                    json!({"frameId":frame,"context":"watch","expression":expression}),
                )?;
                self.variables(&[result])
            }
            _ => Err(Fault::Invalid),
        }
    }
}
