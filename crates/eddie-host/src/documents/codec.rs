use eddie_core::{
    commands::{Fault, Result},
    documents::{Encoding, Ending, Format},
};

pub fn ending(s: &str) -> Ending {
    let (mut lf, mut cr, mut crlf) = (false, false, false);
    let mut iter = s.bytes().peekable();
    while let Some(c) = iter.next() {
        match c {
            b'\r' if iter.peek() == Some(&b'\n') => {
                crlf = true;
                iter.next();
            }
            b'\r' => cr = true,
            b'\n' => lf = true,
            _ => {}
        }
    }
    match (lf, cr, crlf) {
        (false, false, true) => Ending::CrLf,
        (false, true, false) => Ending::Cr,
        (_, false, false) => Ending::Lf,
        _ => Ending::Mixed,
    }
}

pub fn decode(raw: &[u8]) -> Result<(String, Format)> {
    let bom = raw.starts_with(&[0xef, 0xbb, 0xbf]);
    let text =
        std::str::from_utf8(if bom { &raw[3..] } else { raw }).map_err(|_| Fault::Invalid)?;
    Ok((
        text.to_string(),
        Format {
            encoding: Encoding::Utf8,
            bom,
            ending: ending(text),
        },
    ))
}
