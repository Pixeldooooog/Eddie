use super::Suggestion;
use crate::commands::{Fault, Result};
use serde::Deserialize;
use std::time::Instant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    version: u8,
    request: String,
    suggestion: Suggestion,
}
pub struct Gate {
    request: Option<String>,
    until: Instant,
    cancelled: bool,
    document: bool,
    project: bool,
    preview: bool,
}
impl Gate {
    pub fn new(
        request: String,
        until: Instant,
        document: bool,
        project: bool,
        preview: bool,
    ) -> Self {
        Self {
            request: Some(request),
            until,
            cancelled: false,
            document,
            project,
            preview,
        }
    }
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
    pub fn accept(&mut self, bytes: &[u8], now: Instant) -> Result<Suggestion> {
        let request = self.request.take().ok_or(Fault::Stale)?;
        if self.cancelled {
            return Err(Fault::Cancelled);
        }
        if now >= self.until {
            return Err(Fault::Timeout);
        }
        if bytes.len() > 16384 {
            return Err(Fault::Limit);
        }
        let reply: Reply = serde_json::from_slice(bytes).map_err(|_| Fault::Invalid)?;
        if reply.version != 1 || reply.request != request {
            return Err(Fault::Stale);
        }
        let item = reply.suggestion;
        item.validate(self.document, self.project)?;
        match &item {
            Suggestion::Preview { .. } | Suggestion::Layout { .. } if !self.preview => {
                return Err(Fault::Forbidden)
            }
            Suggestion::Commands { query }
            | Suggestion::Search { query }
            | Suggestion::Recent { query }
                if ["://", "../", "&&", "||", "$(", "`", ";"]
                    .iter()
                    .any(|s| query.contains(s)) =>
            {
                return Err(Fault::Invalid)
            }
            _ => (),
        }
        Ok(item)
    }
}
