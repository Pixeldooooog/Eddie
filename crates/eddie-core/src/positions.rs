//! Per-snapshot line starts. Never round a server offset into a different character.
use crate::{
    commands::{Fault, Result},
    documents::Position,
    languages::Encoding,
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Point {
    pub line: u32,
    pub character: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Range {
    pub start: Point,
    pub end: Point,
}

#[derive(Clone)]
pub struct Lines {
    starts: Vec<u32>,
    len: usize,
}
impl Lines {
    pub fn new(text: &str) -> Result<Self> {
        if text.len() > 16 * 1024 * 1024 {
            return Err(Fault::Limit);
        }
        let bytes = text.as_bytes();
        let mut starts = vec![0];
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' || (b == b'\r' && bytes.get(i + 1) != Some(&b'\n')) {
                if starts.len() >= 500_000 {
                    return Err(Fault::Limit);
                }
                starts.push((i + 1) as u32);
            }
        }
        Ok(Self {
            starts,
            len: text.len(),
        })
    }
    fn row<'a>(&self, text: &'a str, line: usize) -> Result<(usize, &'a str)> {
        if self.len != text.len() {
            return Err(Fault::Stale);
        }
        let start = *self.starts.get(line).ok_or(Fault::Invalid)? as usize;
        let end = self.starts.get(line + 1).map_or(self.len, |i| *i as usize);
        let content = text.get(start..end).ok_or(Fault::Invalid)?;
        Ok((start, content.trim_end_matches(['\n', '\r'])))
    }
    pub fn content<'a>(&self, text: &'a str, line: u32) -> Result<&'a str> {
        self.row(text, line as usize).map(|(_, row)| row)
    }
    pub fn offset(&self, text: &str, pos: Point, encoding: Encoding) -> Result<usize> {
        let (start, row) = self.row(text, pos.line as usize)?;
        let mut n = pos.character as usize;
        if n > row.len() {
            return Err(Fault::Invalid);
        }
        if encoding == Encoding::Utf8 || row.is_ascii() {
            return row
                .is_char_boundary(n)
                .then_some(start + n)
                .ok_or(Fault::Invalid);
        }
        for (i, ch) in row.char_indices() {
            if n == 0 {
                return Ok(start + i);
            }
            let length = match encoding {
                Encoding::Utf16 => ch.len_utf16(),
                _ => 1,
            };
            n = n.checked_sub(length).ok_or(Fault::Invalid)?;
        }
        if n == 0 {
            Ok(start + row.len())
        } else {
            Err(Fault::Invalid)
        }
    }
    pub fn point(&self, text: &str, offset: usize, encoding: Encoding) -> Result<Point> {
        if offset > self.len {
            return Err(Fault::Invalid);
        }
        let line = self.starts.partition_point(|&x| x as usize <= offset) - 1;
        let (start, row) = self.row(text, line)?;
        let prefix = row.get(..offset - start).ok_or(Fault::Invalid)?;
        let character = match encoding {
            Encoding::Utf8 => prefix.len(),
            Encoding::Utf16 => prefix.encode_utf16().count(),
            Encoding::Utf32 => prefix.chars().count(),
        } as u32;
        Ok(Point {
            line: line as u32,
            character,
        })
    }
    pub fn editor(&self, text: &str, point: Point, encoding: Encoding) -> Result<Position> {
        let offset = self.offset(text, point, encoding)?;
        let point = self.point(text, offset, Encoding::Utf16)?;
        Ok(Position {
            line: point.line,
            utf16: point.character,
        })
    }
    pub fn server(&self, text: &str, position: &Position, encoding: Encoding) -> Result<Point> {
        let offset = self.offset(
            text,
            Point {
                line: position.line,
                character: position.utf16,
            },
            Encoding::Utf16,
        )?;
        self.point(text, offset, encoding)
    }
    pub fn span(
        &self,
        text: &str,
        range: Range,
        encoding: Encoding,
    ) -> Result<std::ops::Range<usize>> {
        let start = self.offset(text, range.start, encoding)?;
        let end = self.offset(text, range.end, encoding)?;
        if start > end {
            return Err(Fault::Invalid);
        }
        Ok(start..end)
    }
}
