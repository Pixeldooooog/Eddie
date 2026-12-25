//! Exact line differences. Bound the LCS table and split large ranges on
//! increasing unique anchors. Ambiguous large runs stay a single selectable edit.
use crate::{
    changes::Hunk,
    commands::{Fault, Result},
};
use std::collections::{HashMap, HashSet};
const CELLS: usize = 2_000_000;
const LINES: usize = 240_000;
const BLOCKS: usize = 4096;

fn lines(text: &str) -> Result<Vec<&str>> {
    let mut result = vec![];
    let bytes = text.as_bytes();
    let mut start = 0;
    for (i, c) in bytes.iter().enumerate() {
        if *c == b'\n' || (*c == b'\r' && bytes.get(i + 1) != Some(&b'\n')) {
            result.push(&text[start..=i]);
            if result.len() > LINES {
                return Err(Fault::Limit);
            }
            start = i + 1;
        }
    }
    if start < text.len() {
        result.push(&text[start..])
    }
    Ok(result)
}

fn anchors(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    fn unique<'a>(lines: &[&'a str]) -> HashMap<&'a str, Option<usize>> {
        let mut map = HashMap::new();
        for (i, line) in lines.iter().enumerate() {
            map.entry(*line)
                .and_modify(|index| *index = None)
                .or_insert(Some(i));
        }
        map
    }
    let (left, right) = (unique(a), unique(b));
    let mut matches = vec![];
    let mut next = 0;
    for (i, line) in a.iter().enumerate() {
        if left.get(line) == Some(&Some(i)) {
            if let Some(&Some(j)) = right.get(line) {
                if j >= next {
                    matches.push((i, j));
                    next = j + 1
                }
            }
        }
    }
    matches
}

struct Diff<'a> {
    a: Vec<&'a str>,
    b: Vec<&'a str>,
    blocks: Vec<Hunk>,
    remaining: usize,
}
impl Diff<'_> {
    fn push(&mut self, i: usize, j: usize, x: usize, y: usize) -> Result<()> {
        if (i, j) == (x, y) {
            return Ok(());
        }
        if self.blocks.len() >= BLOCKS {
            return Err(Fault::Limit);
        }
        self.blocks.push(Hunk {
            old: i as u32,
            new: j as u32,
            removed: self.a[i..x].concat(),
            added: self.b[j..y].concat(),
        });
        Ok(())
    }
    fn segment(
        &mut self,
        mut i: usize,
        mut j: usize,
        mut x: usize,
        mut y: usize,
        split: bool,
    ) -> Result<()> {
        while i < x && j < y && self.a[i] == self.b[j] {
            i += 1;
            j += 1
        }
        while i < x && j < y && self.a[x - 1] == self.b[y - 1] {
            x -= 1;
            y -= 1
        }
        if x == i || y == j {
            return self.push(i, j, x, y);
        }
        let (n, m) = (x - i, y - j);
        let cells = (n + 1).saturating_mul(m + 1);
        if cells > self.remaining {
            if split {
                let matches = anchors(&self.a[i..x], &self.b[j..y]);
                let (left, right) = (i, j);
                for (p, q) in matches {
                    self.segment(i, j, left + p, right + q, false)?;
                    i = left + p + 1;
                    j = right + q + 1;
                }
                return self.segment(i, j, x, y, false);
            }
            return self.push(i, j, x, y);
        }
        self.remaining -= cells;
        let mut lengths = vec![0u32; cells];
        let at = |p: usize, q: usize| p * (m + 1) + q;
        for p in (0..n).rev() {
            for q in (0..m).rev() {
                lengths[at(p, q)] = if self.a[i + p] == self.b[j + q] {
                    1 + lengths[at(p + 1, q + 1)]
                } else {
                    lengths[at(p + 1, q)].max(lengths[at(p, q + 1)])
                }
            }
        }
        let (mut p, mut q, mut l, mut r) = (0, 0, i, j);
        while p < n && q < m {
            if self.a[i + p] == self.b[j + q] {
                self.push(l, r, i + p, j + q)?;
                p += 1;
                q += 1;
                l = i + p;
                r = j + q;
            } else if lengths[at(p + 1, q)] >= lengths[at(p, q + 1)] {
                p += 1
            } else {
                q += 1
            }
        }
        self.push(l, r, x, y)
    }
}
pub fn hunks(before: &str, after: &str) -> Result<Vec<Hunk>> {
    let mut d = Diff {
        a: lines(before)?,
        b: lines(after)?,
        blocks: vec![],
        remaining: CELLS,
    };
    d.segment(0, 0, d.a.len(), d.b.len(), true)?;
    Ok(d.blocks)
}
/// Apply only chosen blocks to the exact source side. Both indices and old
/// bytes are checked, even when a preceding selection changes the line count.
pub fn select(source: &str, hunks: &[Hunk], chosen: &[usize], reverse: bool) -> Result<String> {
    if chosen.is_empty() || chosen.len() > hunks.len() {
        return Err(Fault::Invalid);
    }
    let set = chosen.iter().copied().collect::<HashSet<_>>();
    if set.len() != chosen.len() || chosen.iter().any(|&i| i >= hunks.len()) {
        return Err(Fault::Invalid);
    }
    let mut offsets = vec![0usize];
    for l in lines(source)? {
        offsets.push(offsets.last().unwrap() + l.len())
    }
    let mut out = String::new();
    let mut pos = 0;
    for (idx, h) in hunks.iter().enumerate() {
        if !set.contains(&idx) {
            continue;
        }
        let (row, old, new) = if reverse {
            (h.new, &h.added, &h.removed)
        } else {
            (h.old, &h.removed, &h.added)
        };
        let offset = *offsets.get(row as usize).ok_or(Fault::Conflict)?;
        out.push_str(source.get(pos..offset).ok_or(Fault::Conflict)?);
        if !source[offset..].starts_with(old) {
            return Err(Fault::Conflict);
        }
        pos = offset + old.len();
        out.push_str(new);
    }
    out.push_str(&source[pos..]);
    Ok(out)
}
