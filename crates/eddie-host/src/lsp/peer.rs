//! LSP JSON-RPC client. Only this layer sees the server's envelopes and errors.
use crate::framing::Channel;
use eddie_core::commands::{Fault, Result};
use serde_json::{json, Value};
use std::{
    process::Command,
    time::{Duration, Instant},
};

pub struct Peer {
    io: Channel,
    next: u64,
}
pub fn diagnostics_current(body: &Value, version: u32) -> bool {
    body["version"].as_u64() == Some(version.into())
}
impl Peer {
    pub fn spawn(command: &mut Command) -> Result<Self> {
        Ok(Self {
            io: Channel::spawn(command)?,
            next: 0,
        })
    }
    pub fn pid(&self) -> u32 {
        self.io.pid()
    }
    pub fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        self.io.send(
            &json!({"jsonrpc":"2.0","method":method,"params":params}),
            Instant::now() + Duration::from_secs(2),
        )
    }
    fn response(&mut self, method: &str, id: &Value, params: &Value) -> Result<()> {
        let mut body = json!({"jsonrpc":"2.0","id":id});
        match method {
            "workspace/configuration" => {
                let items = params["items"].as_array().ok_or(Fault::Invalid)?;
                if items.len() > 256 {
                    return Err(Fault::Limit);
                }
                body["result"] = Value::Array(vec![Value::Null; items.len()]);
            }
            "workspace/applyEdit" => {
                body["result"] = json!({"applied":false,"failureReason":"User review required"})
            }
            "window/workDoneProgress/create" => body["result"] = Value::Null,
            _ => body["error"] = json!({"code":-32601,"message":"Not supported"}),
        }
        self.io.send(&body, Instant::now() + Duration::from_secs(1))
    }
    fn message(
        &mut self,
        message: Value,
        emit: &mut impl FnMut(&str, &Value),
    ) -> Result<Option<Value>> {
        if message["jsonrpc"] != "2.0" {
            return Err(Fault::Invalid);
        }
        if let Some(method) = message["method"].as_str() {
            if let Some(id) = message.get("id") {
                self.response(method, id, &message["params"])?
            } else if method == "textDocument/publishDiagnostics" {
                emit(method, &message["params"])
            }
            return Ok(None);
        }
        Ok(Some(message))
    }
    pub fn drain(&mut self, mut emit: impl FnMut(&str, &Value)) -> Result<()> {
        for _ in 0..64 {
            let Some(data) = self.io.receive(Instant::now())? else {
                break;
            };
            self.message(data, &mut emit)?;
        }
        Ok(())
    }
    pub fn ask(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
        cancel: impl Fn() -> bool,
        mut emit: impl FnMut(&str, &Value),
    ) -> Result<Value> {
        if cancel() {
            return Err(Fault::Cancelled);
        }
        self.next = self.next.checked_add(1).ok_or(Fault::Limit)?;
        let id = self.next;
        let deadline = Instant::now() + timeout;
        self.io.send(
            &json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
            deadline,
        )?;
        let mut seen = 0;
        loop {
            let cancelled = cancel();
            if cancelled || Instant::now() >= deadline {
                let _ = self.notify("$/cancelRequest", json!({"id":id}));
                return Err(if cancelled {
                    Fault::Cancelled
                } else {
                    Fault::Timeout
                });
            }
            let Some(data) = self.io.receive(deadline)? else {
                continue;
            };
            seen += 1;
            if seen > 8192 {
                return Err(Fault::Limit);
            }
            let Some(mut reply) = self.message(data, &mut emit)? else {
                continue;
            };
            if reply["id"].as_u64() != Some(id) {
                continue;
            }
            if let Some(error) = reply.get("error") {
                return Err(match error["code"].as_i64() {
                    Some(-32801) => Fault::Stale,
                    Some(-32800) => Fault::Cancelled,
                    Some(-32601) => Fault::Unsupported,
                    _ => Fault::Invalid,
                });
            }
            return reply
                .get_mut("result")
                .map(Value::take)
                .ok_or(Fault::Invalid);
        }
    }
}
