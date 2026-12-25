use super::children::Children;
use crate::{framing::Channel, lifecycle::Grant};
use eddie_core::{
    commands::{Fault, Result},
    tools::debug::State,
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
const OUTPUT: usize = 64 * 1024;
pub(super) struct Peer {
    pub io: Channel,
    pub grant: Grant,
    pub stop: u32,
    pub thread: Option<i64>,
    pub state: State,
    pub initialized: bool,
    pub reason: String,
    pub output: String,
    pub clipped: bool,
    pub children: Children,
    pub cancel: Arc<AtomicBool>,
    next: u32,
    pending: HashSet<u32>,
    replies: HashMap<u32, Value>,
    _home: tempfile::TempDir,
}

impl Peer {
    pub fn new(io: Channel, g: &Grant, cancel: Arc<AtomicBool>, home: tempfile::TempDir) -> Self {
        Self {
            io,
            grant: g.clone(),
            cancel,
            next: 0,
            thread: None,
            stop: 0,
            state: State::Starting,
            initialized: false,
            reason: String::new(),
            output: String::new(),
            clipped: false,
            pending: HashSet::new(),
            replies: HashMap::new(),
            children: Children::default(),
            _home: home,
        }
    }
    fn seq(&mut self) -> Result<u32> {
        self.next = self.next.checked_add(1).ok_or(Fault::Limit)?;
        Ok(self.next)
    }
    pub fn send(&mut self, command: &str, args: Value) -> Result<u32> {
        self.live()?;
        if self.pending.len() > 8 {
            return Err(Fault::Busy);
        }
        let seq = self.seq()?;
        let message = json!({"seq":seq,"type":"request","command":command,"arguments":args});
        self.io
            .send(&message, Instant::now() + Duration::from_secs(2))?;
        self.pending.insert(seq);
        Ok(seq)
    }
    fn live(&self) -> Result<()> {
        if self.cancel.load(Ordering::Acquire) || self.grant.cancelled() {
            return Err(Fault::Cancelled);
        }
        if matches!(self.state, State::Exited | State::Failed) {
            return Err(Fault::DebugExited);
        }
        Ok(())
    }
    fn event(&mut self, name: &str, body: &Value) -> Result<()> {
        match name {
            "initialized" => self.initialized = true,
            "stopped" => {
                self.children.scan(self.io.pid());
                self.state = State::Stopped;
                self.stop = self.stop.checked_add(1).ok_or(Fault::Limit)?;
                self.thread = body["threadId"].as_i64();
                self.reason = body["reason"]
                    .as_str()
                    .unwrap_or("stopped")
                    .chars()
                    .take(100)
                    .collect();
            }
            "continued" => {
                self.state = State::Running;
                self.reason.clear();
            }
            "terminated" | "exited" => {
                self.state = State::Exited;
                self.reason = body["exitCode"]
                    .as_i64()
                    .map(|v| v.to_string())
                    .unwrap_or_default();
            }
            "output" if body["category"] != "telemetry" => {
                if let Some(text) = body["output"].as_str() {
                    self.output.extend(
                        text.chars()
                            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t')),
                    );
                    if self.output.len() > OUTPUT {
                        let mut start = self.output.len() - OUTPUT;
                        while !self.output.is_char_boundary(start) {
                            start += 1;
                        }
                        self.output.drain(..start);
                        self.clipped = true;
                    }
                }
            }
            "process" => self.children.scan(self.io.pid()),
            _ => (),
        }
        Ok(())
    }
    fn read(&mut self, until: Instant) -> Result<bool> {
        self.live()?;
        let Some(v) = self.io.receive(until)? else {
            return Ok(false);
        };
        match v["type"].as_str() {
            Some("response") => {
                let id = u32::try_from(v["request_seq"].as_u64().ok_or(Fault::Invalid)?)
                    .map_err(|_| Fault::Invalid)?;
                if self.pending.remove(&id) {
                    self.replies.insert(id, v);
                }
            }
            Some("event") => self.event(v["event"].as_str().ok_or(Fault::Invalid)?, &v["body"])?,
            Some("request") => {
                // In particular, runInTerminal and startDebugging never launch another process.
                let seq = self.seq()?;
                let reply = json!({"type":"response","seq":seq,"request_seq":v["seq"],"success":false,"command":v["command"],"message":"Unsupported request"});
                self.io
                    .send(&reply, Instant::now() + Duration::from_millis(500))?;
            }
            _ => return Err(Fault::Invalid),
        }
        Ok(true)
    }
    pub fn drain(&mut self) -> Result<()> {
        for _ in 0..64 {
            if self.state == State::Exited || !self.read(Instant::now())? {
                break;
            }
        }
        Ok(())
    }
    pub fn wait(&mut self, id: u32, until: Instant) -> Result<Value> {
        for _ in 0..8192 {
            if let Some(mut v) = self.replies.remove(&id) {
                if v["success"] != true {
                    return Err(Fault::DebugRejected);
                }
                return Ok(v["body"].take());
            }
            if Instant::now() >= until {
                return Err(Fault::Timeout);
            }
            self.read(until)?;
        }
        Err(Fault::Limit)
    }
    pub fn initialized(&mut self, launch: u32, until: Instant) -> Result<()> {
        while !self.initialized {
            if self
                .replies
                .get(&launch)
                .is_some_and(|v| v["success"] != true)
            {
                return Err(Fault::DebugRejected);
            }
            if Instant::now() >= until {
                return Err(Fault::Timeout);
            }
            self.read(until)?;
        }
        Ok(())
    }
    pub fn ask(&mut self, cmd: &str, args: Value) -> Result<Value> {
        let id = self.send(cmd, args)?;
        self.wait(id, Instant::now() + Duration::from_secs(6))
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        self.children.scan(self.io.pid());
        if self.state == State::Exited {
            return;
        }
        let until = Instant::now() + Duration::from_millis(400);
        let seq = self.next.saturating_add(1);
        let msg = json!({"seq":seq,"type":"request","command":"disconnect","arguments":{"terminateDebuggee":true}});
        if self.io.send(&msg, until).is_err() {
            return;
        }
        while Instant::now() < until {
            match self.io.receive(until) {
                Err(_) => break,
                Ok(Some(v)) if v["request_seq"] == seq || v["event"] == "terminated" => break,
                _ => (),
            }
        }
    }
}
