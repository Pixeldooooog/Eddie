//! Compare evidence of a change, without assigning it to an author.
use crate::changes::{Kind, Origin};

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum State<'a> {
    Text(&'a str), // content identity, not a path or modification timestamp
    Absent,
    Binary,
    Unknown,
}
#[derive(Default, Copy, Clone)]
pub struct Observation {
    pub earlier: bool,
    pub index_change: bool,
    pub renamed: bool,
    pub conflict: bool,
    pub ambiguous: bool,
}
pub struct Change {
    pub origin: Origin,
    pub kind: Kind,
    content_changed: bool,
}
impl Change {
    pub fn reversible(&self) -> bool {
        self.content_changed
            && self.origin == Origin::During
            && matches!(self.kind, Kind::Modified | Kind::Deleted)
    }
}
pub fn classify(first: State<'_>, now: State<'_>, flags: Observation) -> Option<Change> {
    use State::*;
    let kind = match (first, now) {
        _ if flags.conflict => Kind::Conflict,
        (Binary, _) | (_, Binary) => Kind::Binary,
        (Unknown, _) | (_, Unknown) => Kind::Missing,
        _ if flags.renamed => Kind::Renamed,
        (_, Absent) => Kind::Deleted,
        (Absent, _) => Kind::Added,
        _ => Kind::Modified,
    };
    let origin = if matches!(kind, Kind::Binary | Kind::Missing) {
        Origin::Unknown
    } else if first == now && !flags.index_change && !flags.renamed && !flags.conflict {
        if !flags.earlier {
            return None;
        }
        Origin::Earlier
    } else if flags.ambiguous || flags.conflict {
        Origin::Unknown
    } else {
        Origin::During
    };
    Some(Change {
        origin,
        kind,
        content_changed: first != now,
    })
}
pub mod diff;
