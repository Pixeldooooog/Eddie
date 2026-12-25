//! Each request reads at most one page or one scan segment. No worker remains after cancellation.
use crate::{documents::disk, io, lifecycle::Grant};
use eddie_core::{
    commands::{Fault, Result},
    workspace::Location,
};
use serde::{Deserialize, Serialize};
use std::{
    fmt::Write,
    fs::File,
    io::{Read, Seek, SeekFrom},
};

pub const PAGE: u64 = 64 * 1024;
pub const SEGMENT: u64 = 1024 * 1024;
const HEX: u64 = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slice {
    pub location: Location,
    pub stamp: String,
    pub start: u64,
    pub hex: bool,
    /// Number of line terminators left before the requested position, no scan if absent.
    pub seek: Option<u64>,
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Answer {
    Page {
        start: u64,
        end: u64,
        hex: bool,
        text: String,
    },
    Cursor {
        start: u64,
        remaining: u64,
    },
}
pub fn read(g: &Grant, q: &Slice) -> Result<Answer> {
    if g.ticket != q.location.ticket {
        return Err(Fault::Expired);
    }
    g.check()?;
    let mut f = g.boundary.file(&q.location.path)?;
    if disk::stamp(&f)? != q.stamp {
        return Err(Fault::Changed);
    }
    let size = f.metadata().map_err(io)?.len();
    if q.start > size || size > 9_007_199_254_740_991 {
        return Err(Fault::Invalid);
    }
    let result = if let Some(n) = q.seek {
        if n == 0 || n > size {
            return Err(Fault::Invalid);
        }
        scan(&mut f, q.start, n)?
    } else if q.hex {
        hex(&mut f, q.start)?
    } else {
        page(&mut f, q.start, size)?
    };
    if disk::stamp(&f)? != q.stamp || disk::stamp(&g.boundary.file(&q.location.path)?)? != q.stamp {
        return Err(Fault::Changed);
    }
    g.check()?;
    Ok(result)
}
fn block(f: &mut File, start: u64, count: u64) -> Result<Vec<u8>> {
    f.seek(SeekFrom::Start(start)).map_err(io)?;
    let mut buf = Vec::with_capacity(count as usize);
    f.take(count).read_to_end(&mut buf).map_err(io)?;
    Ok(buf)
}
fn scan(f: &mut File, start: u64, mut remaining: u64) -> Result<Answer> {
    let buf = block(f, start, SEGMENT + 1)?;
    let mut pos = 0;
    while pos < buf.len().min(SEGMENT as usize) {
        let ch = buf[pos];
        pos += 1;
        if ch == b'\r' && buf.get(pos) == Some(&b'\n') {
            pos += 1;
        }
        if ch == b'\r' || ch == b'\n' {
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
    }
    Ok(Answer::Cursor {
        start: start + pos as u64,
        remaining,
    })
}
fn page(f: &mut File, offset: u64, size: u64) -> Result<Answer> {
    // Allow arbitrary byte jumps, including inside a four-byte scalar.
    let origin = offset.saturating_sub(3);
    let bytes = block(f, origin, PAGE + 4)?;
    let mut at = (offset - origin) as usize;
    while at > 0 && bytes.get(at).is_some_and(|b| b & 0xc0 == 0x80) {
        at -= 1;
    }
    let mut text = &bytes[at..bytes.len().min(at + PAGE as usize)];
    let start = origin + at as u64;
    if text.contains(&0) {
        return hex(f, offset);
    }
    if let Err(err) = std::str::from_utf8(text) {
        if err.error_len().is_some() || start + text.len() as u64 == size {
            return hex(f, offset);
        }
        text = &text[..err.valid_up_to()];
    }
    if text.ends_with(b"\r") && bytes.get(at + text.len()) == Some(&b'\n') {
        text = &text[..text.len() - 1];
    }
    Ok(Answer::Page {
        start,
        end: start + text.len() as u64,
        hex: false,
        text: std::str::from_utf8(text)
            .map_err(|_| Fault::Invalid)?
            .to_owned(),
    })
}
fn hex(f: &mut File, start: u64) -> Result<Answer> {
    let bytes = block(f, start, HEX)?;
    let end = start + bytes.len() as u64;
    let mut text = String::new();
    for (i, row) in bytes.chunks(16).enumerate() {
        let _ = write!(text, "{:010x}  ", start + i as u64 * 16);
        for byte in row {
            let _ = write!(text, "{byte:02x} ");
        }
        text.push_str(&"   ".repeat(16 - row.len()));
        text.push_str("  ");
        for &b in row {
            text.push(if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            });
        }
        text.push('\n');
    }
    Ok(Answer::Page {
        start,
        end,
        hex: true,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    #[test]
    fn ws4_non_bmp_and_crlf_at_boundaries() {
        let mut f = tempfile::tempfile().unwrap();
        let a = "x".repeat(PAGE as usize - 1) + "🍎\r\n订单";
        f.write_all(a.as_bytes()).unwrap();
        let Answer::Page {
            end,
            text,
            hex: false,
            ..
        } = page(&mut f, 0, a.len() as u64).unwrap()
        else {
            panic!()
        };
        let Answer::Page {
            text: tail,
            hex: false,
            ..
        } = page(&mut f, end + 1, a.len() as u64).unwrap()
        else {
            panic!()
        };
        assert_eq!(text + &tail, a);
        let Answer::Cursor { start, remaining } = scan(&mut f, 0, 1).unwrap() else {
            panic!()
        };
        assert_eq!(remaining, 0);
        assert_eq!(&a[start as usize..], "订单");
        assert!(matches!(
            hex(&mut f, 0),
            Ok(Answer::Page {
                end: HEX,
                hex: true,
                ..
            })
        ));
    }
}
