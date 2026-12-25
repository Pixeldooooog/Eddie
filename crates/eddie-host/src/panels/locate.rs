//! Resolve visible source locations. The text never becomes a shell command or an URL.
use crate::{
    boundary::Boundary,
    documents::{codec, disk},
    lifecycle::Grant,
    search::{scan, Mode, Query},
};
use eddie_core::{
    commands::{Fault, Result},
    panels::{Link, Located},
    trust::relative,
};
use std::{
    collections::HashMap,
    path::{Component, Path},
    sync::atomic::AtomicBool,
};

pub fn resolve(g: &Grant, q: &Link) -> Result<Located> {
    if q.panel.ticket != g.ticket || q.panel.version != 1 {
        return Err(Fault::Expired);
    }
    g.check()?;
    let name = &q.path;
    if name.is_empty()
        || name.len() > 1024
        || name.contains("://")
        || name.chars().any(char::is_control)
        || name.contains('\\')
    {
        return Err(Fault::InvalidPath);
    }
    relative(&q.panel.cwd, true)?;
    let mut out = Located {
        paths: vec![],
        outside: false,
        line: q.line,
        column: q.column,
    };
    let raw = Path::new(name);
    let base = g.boundary.path();
    let relative_path = if raw.is_absolute() {
        if raw.components().any(|p| p == Component::ParentDir) {
            return Err(Fault::InvalidPath);
        }
        let Ok(inside) = raw.strip_prefix(&base) else {
            out.outside = true;
            return Ok(out);
        };
        inside.to_str().ok_or(Fault::InvalidPath)?.to_owned()
    } else {
        let mut result = std::path::PathBuf::from(&q.panel.cwd);
        for part in raw.components() {
            match part {
                Component::Normal(name) => result.push(name),
                Component::ParentDir if result.pop() => (),
                Component::CurDir => (),
                _ => return Err(Fault::InvalidPath),
            }
        }
        result.to_str().ok_or(Fault::InvalidPath)?.to_owned()
    };
    relative(&relative_path, false)?;
    if g.boundary.file(&relative_path).is_ok() {
        out.paths.push(relative_path);
    } else if !name.contains('/') {
        let query = Query {
            id: "terminal-location".into(),
            mode: Mode::Files,
            term: format!("(?:^|/){}$", regex::escape(name)),
            case_sensitive: true,
            pattern: true,
            path: String::new(),
            visibility: Default::default(),
            limit: 32,
            buffers: HashMap::new(),
        };
        scan(g, &query, &AtomicBool::new(false), |hit| {
            if g.boundary.file(&hit.path).is_ok() {
                out.paths.push(hit.path);
            }
            Ok(())
        })?;
    }
    g.check()?;
    Ok(out)
}
/// Called only after picking this precise file in NSOpenPanel. This grants no write access.
pub fn external(g: &Grant, q: &Link, chosen: &Path) -> Result<String> {
    if !resolve(g, q)?.outside || chosen != Path::new(&q.path) {
        return Err(Fault::Forbidden);
    }
    let selected = Boundary::select(chosen)?;
    let name = selected.single().ok_or(Fault::Denied)?;
    let (raw, _) = disk::read(selected.file(name)?, disk::LIMIT)?;
    let (text, _) = codec::decode(&raw, None)?;
    g.check()?;
    Ok(text)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::Sessions;
    use eddie_core::{
        panels::{Panel, Provider},
        workspace::Access,
    };
    use std::fs;
    #[test]
    fn aw3_relative_unicode_duplicate_missing_and_external() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("src");
        for folder in ["api", "ui"] {
            let dir = root.join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("orders.ts"), "test").unwrap();
        }
        fs::write(root.join("api/带 空格.go"), "中文").unwrap();
        let extra = d.path().join("external.go");
        fs::write(&extra, "text").unwrap();
        let s = Sessions::new(d.path().join("state"));
        let ws = s.open("a", 0, vec![root.clone()], false).unwrap();
        let ticket = ws.roots[0].ticket.clone();
        let g = s.grant("a", &ticket, Access::Browse).unwrap();
        let mut link = Link {
            panel: Panel {
                version: 1,
                provider: Provider::Claude,
                ticket,
                id: "t".into(),
                serial: 1,
                cwd: "".into(),
            },
            path: "orders.ts".into(),
            line: 12,
            column: 4,
        };
        assert_eq!(resolve(&g, &link).unwrap().paths.len(), 2);
        link.panel.cwd = "ui".into();
        link.path = "../api/带 空格.go".into();
        assert_eq!(resolve(&g, &link).unwrap().paths, ["api/带 空格.go"]);
        link.path = root
            .canonicalize()
            .unwrap()
            .join("api/orders.ts")
            .to_string_lossy()
            .into_owned();
        assert_eq!(resolve(&g, &link).unwrap().paths, ["api/orders.ts"]);
        link.path = "missing.ts".into();
        assert!(resolve(&g, &link).unwrap().paths.is_empty());
        link.path = "../../escape".into();
        assert!(resolve(&g, &link).is_err());
        link.path = extra.to_string_lossy().to_string();
        assert!(resolve(&g, &link).unwrap().outside);
        assert!(external(&g, &link, &root).is_err());
        assert_eq!(external(&g, &link, &extra).unwrap(), "text");
    }
}
