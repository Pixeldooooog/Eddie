use core_foundation_sys::string::{
    kCFStringEncodingGB_18030_2000 as GB, kCFStringEncodingUTF8 as UTF8,
};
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

fn marker(encoding: Encoding) -> &'static [u8] {
    match encoding {
        Encoding::Utf8 => &[0xef, 0xbb, 0xbf],
        Encoding::Utf16Le => &[0xff, 0xfe],
        Encoding::Utf16Be => &[0xfe, 0xff],
        _ => &[],
    }
}
pub fn detect(raw: &[u8]) -> Encoding {
    [Encoding::Utf16Le, Encoding::Utf16Be]
        .into_iter()
        .find(|&e| raw.starts_with(marker(e)))
        .unwrap_or(Encoding::Utf8)
}

pub fn decode(raw: &[u8], explicit: Option<Encoding>) -> Result<(String, Format)> {
    use Encoding::*;
    let encoding = explicit.unwrap_or_else(|| detect(raw));
    let prefix = marker(encoding);
    let bom = !prefix.is_empty() && raw.starts_with(prefix);
    let data = if bom { &raw[prefix.len()..] } else { raw };
    let text = match encoding {
        Utf8 => std::str::from_utf8(data)
            .map_err(|_| Fault::Invalid)?
            .to_string(),
        Utf16Le | Utf16Be => {
            if !data.len().is_multiple_of(2) {
                return Err(Fault::Invalid);
            }
            char::decode_utf16(data.as_chunks::<2>().0.iter().map(|s| {
                if encoding == Utf16Le {
                    u16::from_le_bytes([s[0], s[1]])
                } else {
                    u16::from_be_bytes([s[0], s[1]])
                }
            }))
            .collect::<std::result::Result<String, _>>()
            .map_err(|_| Fault::Invalid)?
        }
        Latin1 => data.iter().copied().map(char::from).collect(),
        Gb18030 => String::from_utf8(convert(data, GB, UTF8)?).map_err(|_| Fault::Invalid)?,
    };
    if text.contains('\0') {
        return Err(Fault::Invalid);
    }
    let format = Format {
        encoding,
        bom,
        ending: ending(&text),
    };
    if encoding == Gb18030 && encode(&text, format)? != raw {
        return Err(Fault::Invalid);
    }
    Ok((text, format))
}

pub fn encode(text: &str, format: Format) -> Result<Vec<u8>> {
    use Encoding::*;
    if text.contains('\0') {
        return Err(Fault::Invalid);
    }
    let mut bytes = vec![];
    if format.bom {
        let prefix = marker(format.encoding);
        if prefix.is_empty() {
            return Err(Fault::Invalid);
        }
        bytes.extend_from_slice(prefix);
    }
    match format.encoding {
        Utf8 => bytes.extend_from_slice(text.as_bytes()),
        Utf16Le => bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes)),
        Utf16Be => bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
        Latin1 => {
            for c in text.chars() {
                bytes.push(u8::try_from(c as u32).map_err(|_| Fault::Invalid)?);
            }
        }
        Gb18030 => {
            let data = convert(text.as_bytes(), UTF8, GB)?;
            if convert(&data, GB, UTF8)? != text.as_bytes() {
                return Err(Fault::Invalid);
            }
            bytes = data;
        }
    }
    Ok(bytes)
}

fn convert(input: &[u8], source: u32, target: u32) -> Result<Vec<u8>> {
    use core_foundation_sys::{
        base::{CFRange, CFRelease},
        string::{CFStringCreateWithBytes, CFStringGetBytes, CFStringGetLength},
    };
    if input.len() > super::disk::FULL as usize {
        return Err(Fault::Limit);
    }
    if input.is_empty() {
        return Ok(vec![]);
    }
    let mut data = vec![0u8; (input.len() * 4).min(super::disk::FULL as usize)];
    let mut used = 0;
    // The source is copied, the destination is bounded and a zero loss byte forbids
    // replacement. The Create rule gives us one reference, released after conversion.
    unsafe {
        let s = CFStringCreateWithBytes(
            std::ptr::null(),
            input.as_ptr(),
            input.len() as isize,
            source,
            0,
        );
        if s.is_null() {
            return Err(Fault::Invalid);
        }
        let length = CFStringGetLength(s);
        let read = CFStringGetBytes(
            s,
            CFRange {
                location: 0,
                length,
            },
            target,
            0,
            0,
            data.as_mut_ptr(),
            data.len() as isize,
            &mut used,
        );
        CFRelease(s.cast());
        if read != length || used < 0 {
            return Err(Fault::Invalid);
        }
    }
    data.truncate(used as usize);
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ws5_gb18030_four_byte_scalars() {
        let raw = b"\xd6\xd0\xce\xc4\x94\x39\xb7\x36\xa2\xe3\x95\x32\x82\x36";
        let (text, fmt) = decode(raw, Some(Encoding::Gb18030)).unwrap();
        assert_eq!(text, "中文🍎€𠀀");
        assert_eq!(encode(&text, fmt).unwrap(), raw);
        assert!(decode(&raw[..raw.len() - 1], Some(Encoding::Gb18030)).is_err());
    }
    #[test]
    fn ws5_roundtrip_chinese_mixed_endings_and_bom() {
        for enc in [
            Encoding::Utf8,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Gb18030,
        ] {
            let text = "中文订单\r\n返回\n🍎";
            let format = Format {
                encoding: enc,
                bom: enc != Encoding::Gb18030,
                ending: Ending::Mixed,
            };
            let raw = encode(text, format).unwrap();
            let hint = if format.bom { None } else { Some(enc) };
            assert_eq!(decode(&raw, hint).unwrap(), (text.into(), format));
        }
        let latin = decode(b"caf\xe9", Some(Encoding::Latin1)).unwrap();
        assert_eq!(latin.0, "café");
        assert!(encode("订单", latin.1).is_err());
        assert!(decode(&[0xff, 0xfe, 0x61], None).is_err());
    }
}
