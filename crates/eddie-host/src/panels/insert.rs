use super::Panels;
use crate::sensitivity::SENSITIVE;
use crate::{documents::disk, lifecycle::Grant};
use eddie_core::{
    commands::{Fault, Result},
    panels::{Insert, Provider, Reference, Source},
    trust::relative,
};

fn format(cwd: &str, r: &Reference) -> Result<String> {
    relative(&r.path, r.directory)?;
    relative(cwd, true)?;
    let mut prefix = cwd.split('/').filter(|s| !s.is_empty()).peekable();
    let mut path = r.path.split('/').filter(|s| !s.is_empty()).peekable();
    while prefix.peek().is_some() && prefix.peek() == path.peek() {
        prefix.next();
        path.next();
    }
    let mut name = prefix
        .map(|_| "..")
        .chain(path)
        .collect::<Vec<_>>()
        .join("/");
    if name.is_empty() {
        name.push('.');
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '\'' | '"'))
    {
        name = serde_json::to_string(&name).map_err(|_| Fault::Invalid)?;
    }
    match (r.directory, r.start, r.end) {
        (true, None, None) => name.push('/'),
        (false, None, None) => {}
        (false, Some(a), Some(b)) if a > 0 && b >= a => {
            name.push_str(&format!(":{a}"));
            if a != b {
                name.push_str(&format!("-{b}"));
            }
        }
        _ => return Err(Fault::Invalid),
    }
    Ok(name)
}
impl Panels {
    pub fn insert(&self, g: &Grant, request: &Insert) -> Result<()> {
        self.attached(g, &request.panel)?;
        let refs = &request.references;
        if request.panel.provider == Provider::Shell
            && (request.source != Source::Clipboard || !refs.is_empty() || request.text.is_none())
        {
            return Err(Fault::Forbidden);
        }
        if matches!(
            request.source,
            Source::Diff | Source::Commit | Source::Terminal | Source::Diagnostic
        ) && (!refs.is_empty() || request.text.is_none())
        {
            return Err(Fault::Invalid);
        }
        if refs.len() > 64 || request.text.as_ref().is_some_and(|t| t.len() > 16384) {
            return Err(Fault::Limit);
        }
        if matches!(request.source, Source::Tree | Source::File) && request.text.is_some() {
            return Err(Fault::Invalid);
        }
        let mut names = Vec::new();
        for r in refs {
            let name = format(&request.panel.cwd, r)?;
            if !request.sensitive && SENSITIVE.is_match(&r.path) {
                return Err(Fault::Forbidden);
            }
            if r.directory {
                g.boundary.dir(&r.path)?;
            } else {
                let file = g.boundary.file(&r.path)?;
                if let Some(expected) = &r.disk {
                    if disk::stamp(&file)? != expected.stamp {
                        return Err(Fault::Changed);
                    }
                }
            }
            names.push(name);
        }
        let paths = names.join(" ");
        let text = request.text.as_deref().unwrap_or(&paths);
        if request.source == Source::Clipboard && text.contains(['\n', '\t']) && !request.multiline
        {
            return Err(Fault::Forbidden);
        }
        if text.is_empty() || text.len() > 16384 || text.len() > 4096 && !request.large {
            return Err(Fault::Limit);
        }
        if !request.sensitive && SENSITIVE.is_match(text) {
            return Err(Fault::Forbidden);
        }
        if text.contains([
            '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}',
            '\u{2068}', '\u{2069}',
        ]) {
            return Err(Fault::Invalid);
        }
        self.with(g, &request.panel, |pty| {
            pty.paste(text, request.bracketed).map_err(|e| match e {
                "paste.mode" => Fault::TerminalPaste,
                "terminal.write" => Fault::TerminalWrite,
                _ => Fault::Invalid,
            })
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aw2_addresses_are_relative_to_the_panel_cwd() {
        let mut item = Reference {
            path: "api/order details/handler.go".into(),
            directory: false,
            start: Some(42),
            end: Some(61),
            disk: None,
        };
        assert_eq!(
            format("api/cmd", &item).unwrap(),
            r#""../order details/handler.go":42-61"#
        );
        item.path = "../root".into();
        assert!(format("", &item).is_err());
        assert!(SENSITIVE.is_match("repo/.env.prod"));
        assert!(SENSITIVE.is_match("Authorization: Synthetic"));
    }
}
