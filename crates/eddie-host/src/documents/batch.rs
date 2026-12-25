use super::{disk, save::persist_in, Documents};
use crate::{
    atomic,
    boundary::{real_path, Identity},
    changes::Target,
    files::operations::Operations,
    io,
    lifecycle::Grant,
    lock,
};
use eddie_core::{
    changes::{Before, Binding},
    commands::{Fault, Result},
    documents::Revision,
    workspace::Access,
};

impl Documents {
    /// Lock ownership as well as checking the file. Never hold it across a journal write.
    pub(crate) fn visit(
        &self,
        g: &Grant,
        ops: &Operations,
        target: &Target,
        binding: Option<&Binding>,
        commit: bool,
    ) -> Result<Option<Revision>> {
        let _live = g.guard(Access::Edit)?;
        let mut writers = lock(&self.writers)?;
        let path = &target.path;
        let (parent, leaf) = g.boundary.parent(path)?;
        if Identity::from(&parent.metadata().map_err(io)?) != target.parent {
            return Err(Fault::Conflict);
        }
        let (expected, actual) = match &target.before {
            Before::Text { disk: expected, .. } => {
                let f = g.boundary.file(path)?;
                let actual = real_path(&f)?;
                if f.metadata().map_err(io)?.permissions().readonly()
                    || disk::stamp(&f)? != expected.stamp
                {
                    return Err(Fault::Conflict);
                }
                if !commit && disk::read(f, disk::LIMIT)?.1 != *expected {
                    return Err(Fault::Conflict);
                }
                (Some(expected), actual)
            }
            Before::Absent => {
                if !matches!(g.boundary.file(path), Err(Fault::Missing)) {
                    return Err(Fault::Conflict);
                }
                (None, real_path(&parent)?.join(leaf))
            }
            _ => return Err(Fault::NoPreimage),
        };
        if ops.protected(&actual)? {
            return Err(Fault::Conflict);
        }
        let writer = writers
            .iter_mut()
            .find(|(_, w)| w.actual == actual || expected.is_some_and(|d| d.id == w.disk.id));
        let owner = match (writer, binding) {
            (None, None) => None,
            (Some((id, w)), Some(b))
                if *id == b.lease
                    && w.token == g.ticket.token
                    && w.path == *path
                    && w.version == b.version
                    && expected == Some(&w.disk)
                    && actual == w.actual =>
            {
                Some(w)
            }
            _ => return Err(Fault::Conflict),
        };
        if !commit {
            return Ok(None);
        }
        let saved = if let Some(disk) = expected {
            persist_in(g, path, disk, &target.bytes, Some(target.parent))?
        } else {
            let id = atomic::replace(&parent, leaf, None, &target.bytes, || {
                let (check, _) = g.boundary.parent(path)?;
                if Identity::from(&check.metadata().map_err(io)?) != target.parent {
                    return Err(Fault::Changed);
                }
                g.boundary.contains(&parent)
            })?;
            let (bytes, saved) = disk::read(g.boundary.file(path)?, disk::LIMIT)?;
            if saved.id != id.key() || bytes != target.bytes {
                return Err(Fault::Incomplete);
            }
            saved
        };
        if let Some(w) = owner {
            w.disk = saved.clone()
        }
        Ok(Some(saved))
    }
}
