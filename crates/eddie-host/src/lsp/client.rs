use super::{
    document::Open,
    negotiate::{initialize, Features},
    peer::Peer,
    uri,
};
use crate::lifecycle::Grant;
use eddie_core::{
    commands::{Fault, Result},
    languages::{pack, Document, Encoding, Lease},
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

pub struct Client {
    pub features: Features,
    pub docs: HashMap<String, Open>,
    pub peer: Peer,
    pub grant: Grant,
    pub touched: Instant,
    serial: u32,
    cancel: Arc<AtomicBool>,
}
fn publish(docs: &mut HashMap<String, Open>, encoding: Encoding, body: &Value) {
    if let Some(path) = body["uri"].as_str() {
        if let Some(doc) = docs.values_mut().find(|d| d.uri == path) {
            doc.publish(body, encoding)
        }
    }
}
impl Client {
    pub fn connect(
        g: &Grant,
        server: &str,
        generation: u32,
        mut peer: Peer,
        cancel: Arc<AtomicBool>,
    ) -> Result<Self> {
        let features = initialize(&mut peer, g, server, generation, || {
            g.cancelled() || cancel.load(Ordering::Acquire)
        })?;
        Ok(Self {
            features,
            grant: g.clone(),
            peer,
            docs: HashMap::new(),
            serial: 0,
            touched: Instant::now(),
            cancel,
        })
    }
    pub fn lease(&self) -> &Lease {
        &self.features.lease
    }
    pub fn encoding(&self) -> Encoding {
        self.lease().encoding
    }
    pub fn ask(&mut self, method: &str, params: Value) -> Result<Value> {
        let enc = self.encoding();
        let (docs, cancel, g) = (&mut self.docs, &self.cancel, &self.grant);
        self.peer.ask(
            method,
            params,
            Duration::from_secs(12),
            || g.cancelled() || cancel.load(Ordering::Acquire),
            |_, body| publish(docs, enc, body),
        )
    }
    pub fn drain(&mut self) -> Result<()> {
        let enc = self.encoding();
        let docs = &mut self.docs;
        self.peer.drain(|_, body| publish(docs, enc, body))
    }
    pub fn sync(&mut self, doc: Document, saved: bool) -> Result<()> {
        let language = pack(&doc.language)?;
        if language.server.as_deref() != Some(self.lease().server.as_str())
            || doc.text.contains('\0')
        {
            return Err(Fault::Invalid);
        }
        let uri = uri::file(&self.grant, &doc.path)?;
        let before = self.docs.get(&doc.path);
        let bytes = self
            .docs
            .values()
            .filter(|d| d.doc.path != doc.path)
            .map(|d| d.doc.text.len())
            .sum::<usize>();
        if doc.text.len() > 4 * 1024 * 1024
            || bytes + doc.text.len() > 16 * 1024 * 1024
            || (before.is_none() && self.docs.len() >= 48)
        {
            return Err(Fault::Limit);
        }
        if let Some(old) = before {
            if old.uri != uri
                || old.doc.language != doc.language
                || old.doc.document_version > doc.document_version
                || (old.doc.document_version == doc.document_version && old.doc.text != doc.text)
            {
                return Err(Fault::Stale);
            }
        }
        let path = doc.path.clone();
        if before.is_some_and(|d| d.doc.document_version == doc.document_version) {
            self.docs.get_mut(&path).ok_or(Fault::Stale)?.doc = doc;
        } else {
            self.serial = self
                .serial
                .checked_add(1)
                .filter(|v| *v <= i32::MAX as u32)
                .ok_or(Fault::Limit)?;
            let version = self.serial;
            let open = Open::new(doc, uri.clone(), version)?;
            if let Some(previous) = before {
                let change = if self.features.delta {
                    previous.change(&open.doc.text, self.encoding())?
                } else {
                    json!({"text":open.doc.text})
                };
                self.peer.notify(
                    "textDocument/didChange",
                    json!({"textDocument":{"uri":uri,"version":version},"contentChanges":[change]}),
                )?;
            } else {
                self.peer.notify("textDocument/didOpen",json!({"textDocument":{
                    "uri":uri,"version":version,"languageId":open.doc.language,"text":open.doc.text}}))?;
            }
            self.docs.insert(path.clone(), open);
        }
        if let Some(include) = self.features.save.filter(|_| saved) {
            let mut body = json!({"textDocument":{"uri":uri}});
            if include {
                body["text"] = json!(self.docs[&path].doc.text)
            }
            self.peer.notify("textDocument/didSave", body)?;
        }
        self.drain()
    }
    pub fn close(&mut self, path: &str, version: u32) -> Result<()> {
        let Some(open) = self.docs.get(path) else {
            return Ok(());
        };
        if open.doc.document_version > version {
            return Err(Fault::Stale);
        }
        self.peer.notify(
            "textDocument/didClose",
            json!({"textDocument":{"uri":open.uri}}),
        )?;
        self.docs.remove(path);
        Ok(())
    }
    pub fn current(&self, path: &str, version: u32) -> Result<&Open> {
        self.docs
            .get(path)
            .filter(|d| d.doc.document_version == version)
            .ok_or(Fault::Stale)
    }
    pub fn diagnostics(&mut self, path: &str, version: u32, pull: bool) -> Result<Value> {
        let target = self.current(path, version)?;
        if pull && self.features.pull {
            let query = json!({"textDocument":{"uri":target.uri}});
            let answer = self.ask("textDocument/diagnostic", query)?;
            let enc = self.encoding();
            if answer["kind"] == "full" {
                self.docs
                    .get_mut(path)
                    .ok_or(Fault::Stale)?
                    .accept(&answer["items"], enc);
            }
        } else {
            self.drain()?
        }
        let doc = self.current(path, version)?;
        Ok(
            json!({"generation":self.lease().generation,"version":version,"items":doc.diagnostics,
            "unversioned":doc.unversioned,"pull":self.features.pull}),
        )
    }
    pub fn shutdown(mut self) {
        if self
            .peer
            .ask(
                "shutdown",
                Value::Null,
                Duration::from_millis(450),
                || false,
                |_, _| {},
            )
            .is_ok()
        {
            let _ = self.peer.notify("exit", Value::Null);
        }
    }
}
