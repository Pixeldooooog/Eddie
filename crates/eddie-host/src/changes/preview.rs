use super::{compare::Detail, transaction::allowed, Batch, Target};
use crate::{
    boundary::Identity, documents::codec, io, lifecycle::Grant, opaque, sensitivity::SENSITIVE,
};
use eddie_core::{
    changes::{Before, Comparison, Intent, Preview},
    commands::{Fault, Result},
    review::diff::{hunks, select},
    workspace::VERSION,
};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    pub path: String,
    pub hunks: Vec<usize>,
}

pub(super) fn revert(
    g: &Grant,
    detail: Detail,
    sample: Comparison,
    blocks: &[usize],
) -> Result<Batch> {
    if !sample.reversible || detail.compare(g)? != sample {
        return Err(Fault::Conflict);
    }
    let Before::Text {
        content, format, ..
    } = detail.before
    else {
        return Err(Fault::NoPreimage);
    };
    let path = sample.path;
    match detail.current {
        Before::Text {
            content: current,
            disk,
            format,
            ..
        } => {
            let text = select(&current, &sample.hunks, blocks, true)?;
            Batch::prepare(
                g,
                vec![Intent {
                    path,
                    text,
                    disk,
                    format,
                }],
            )
        }
        Before::Absent => {
            allowed(&path)?;
            if blocks != (0..sample.hunks.len()).collect::<Vec<_>>() || SENSITIVE.is_match(&content)
            {
                return Err(Fault::Invalid);
            }
            let (dir, _) = g.boundary.parent(&path)?;
            let parent = Identity::from(&dir.metadata().map_err(io)?);
            if parent.key() != sample.parent {
                return Err(Fault::Conflict);
            }
            let target = Target {
                path,
                parent,
                bytes: codec::encode(&content, format)?,
                before: Before::Absent,
            };
            Ok(Batch {
                targets: vec![target],
                ticket: g.ticket.clone(),
                undo: None,
            })
        }
        _ => Err(Fault::NoPreimage),
    }
}
impl Target {
    fn difference(&self) -> Result<Comparison> {
        let (a, format, disk) = match &self.before {
            Before::Text {
                content,
                format,
                disk,
            } => (content.as_str(), Some(format.encoding), Some(disk.clone())),
            Before::Absent => ("", None, None),
            _ => return Err(Fault::NoPreimage),
        };
        let (b, _) = codec::decode(&self.bytes, format)?;
        Ok(Comparison {
            path: self.path.clone(),
            disk,
            parent: self.parent.key(),
            hunks: hunks(a, &b)?,
            reversible: false,
            reason: None,
        })
    }
}
impl Batch {
    pub(super) fn preview(&self) -> Result<Preview> {
        let items = self
            .targets
            .iter()
            .map(Target::difference)
            .collect::<Result<Vec<_>>>()?;
        if items.iter().map(|i| i.hunks.len()).sum::<usize>() > 8192 {
            return Err(Fault::Limit);
        }
        Ok(Preview {
            version: VERSION,
            id: opaque(),
            items,
        })
    }
    pub(super) fn choose(&mut self, picks: &[Pick]) -> Result<()> {
        if picks.is_empty()
            || picks.len() > self.targets.len()
            || picks.iter().map(|p| &p.path).collect::<HashSet<_>>().len() != picks.len()
        {
            return Err(Fault::Invalid);
        }
        self.targets
            .retain(|t| picks.iter().any(|p| p.path == t.path));
        if self.targets.len() != picks.len() {
            return Err(Fault::Invalid);
        }
        for t in &mut self.targets {
            let p = picks
                .iter()
                .find(|p| p.path == t.path)
                .ok_or(Fault::Invalid)?;
            let sample = t.difference()?;
            match &t.before {
                Before::Text {
                    content, format, ..
                } => {
                    let text = select(content, &sample.hunks, &p.hunks, false)?;
                    if SENSITIVE.is_match(&text) {
                        return Err(Fault::Denied);
                    }
                    t.bytes = codec::encode(&text, *format)?;
                }
                Before::Absent if p.hunks == (0..sample.hunks.len()).collect::<Vec<_>>() => (),
                _ => return Err(Fault::Invalid),
            }
        }
        Ok(())
    }
}
