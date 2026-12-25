pub fn encode(text: &str, bracketed: bool) -> Result<Vec<u8>, &'static str> {
    if text.is_empty() || text.len() > 16384 {
        return Err("paste.size");
    }
    for c in text.chars() {
        match c {
            '\n' | '\t' if bracketed => {}
            '\n' | '\t' => return Err("paste.mode"),
            '\u{2028}' | '\u{2029}' => return Err("paste.control"),
            c if c.is_control() => return Err("paste.control"),
            _ => {}
        }
    }
    if bracketed {
        Ok(format!("\x1b[200~{text}\x1b[201~").into_bytes())
    } else {
        Ok(text.as_bytes().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ag2_wraps_exact_payload_once_without_submitting() {
        let text = "本地订单🍎\ne\u{301}\n    order := 2";
        assert_eq!(
            encode(text, true).unwrap(),
            format!("\x1b[200~{text}\x1b[201~").as_bytes()
        );
        assert_eq!(
            encode("api/orders/handler.go:42-61", false).unwrap(),
            b"api/orders/handler.go:42-61"
        );
        for bad in [
            "",
            "\r",
            "\x00",
            "a\u{9b}201~",
            "\x1b[201~",
            "\x7f",
            "\u{2028}",
            "\u{2029}",
        ] {
            assert!(encode(bad, true).is_err());
        }
        assert!(encode("a\nb", false).is_err());
        assert!(encode("a\tb", false).is_err());
        assert!(encode(&"a".repeat(16385), true).is_err());
    }
}
