use super::{object_id, Repo, MAX};
use eddie_core::{
    commands::{Fault, Result},
    trust::relative,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub path: String,
    pub old: Option<String>,
    pub index: String,
    pub stage: Option<String>,
    pub work: String,
    pub conflict: bool,
    pub submodule: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Status {
    pub head: Option<String>,
    pub branch: String,
    pub entries: Vec<Entry>,
    pub skipped: usize,
}
impl Repo {
    pub fn status(&self) -> Result<Status> {
        parse(&self.bytes(
            &[
                "status",
                "--porcelain=v2",
                "--branch",
                "-z",
                "--untracked-files=all",
                "--renames",
                "--ignore-submodules=dirty",
            ],
            MAX,
        )?)
    }
    pub fn diff(&self, path: &str, staged: bool) -> Result<String> {
        self.at(path)?;
        let mut args = vec![
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--no-renames",
        ];
        if staged {
            args.push("--cached");
        }
        args.extend(["--", path]);
        Ok(String::from_utf8_lossy(&self.bytes(&args, MAX)?).into_owned())
    }
}
fn name(data: &[u8]) -> Option<String> {
    let path = std::str::from_utf8(data).ok()?;
    relative(path, false).ok()?;
    Some(path.into())
}
fn parse(buf: &[u8]) -> Result<Status> {
    let mut out = Status {
        head: None,
        branch: String::new(),
        entries: vec![],
        skipped: 0,
    };
    let mut records = buf.split(|&b| b == 0);
    while let Some(line) = records.next() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with(b"# ") {
            let header = std::str::from_utf8(line).map_err(|_| Fault::Invalid)?;
            if let Some(oid) = header.strip_prefix("# branch.oid ") {
                if object_id(oid) {
                    out.head = Some(oid.into());
                } else if oid != "(initial)" {
                    return Err(Fault::Invalid);
                }
            }
            if let Some(branch) = header.strip_prefix("# branch.head ") {
                out.branch = branch.into();
            }
            continue;
        }
        let fields = match line[0] {
            b'1' => 9,
            b'2' => 10,
            b'u' => 11,
            b'?' => 2,
            _ => {
                out.skipped += 1;
                continue;
            }
        };
        let parts = line.splitn(fields, |&b| b == b' ').collect::<Vec<_>>();
        let old = if line[0] == b'2' {
            let from = records.next().ok_or(Fault::Invalid)?;
            let Some(path) = name(from) else {
                out.skipped += 1;
                continue;
            };
            Some(path)
        } else {
            None
        };
        if parts.len() != fields {
            return Err(Fault::Invalid);
        }
        let Some(path) = name(parts[fields - 1]) else {
            out.skipped += 1;
            continue;
        };
        let (index, work) = if fields == 2 {
            (b'.', b'?')
        } else {
            let [a, b] = parts[1] else {
                return Err(Fault::Invalid);
            };
            (*a, *b)
        };
        if out.entries.len() >= 100000 {
            return Err(Fault::Limit);
        }
        out.entries.push(Entry {
            path,
            old,
            index: char::from(index).to_string(),
            stage: if matches!(line[0], b'1' | b'2') {
                Some(
                    std::str::from_utf8(parts[7])
                        .map_err(|_| Fault::Invalid)?
                        .to_string(),
                )
            } else {
                None
            },
            work: char::from(work).to_string(),
            conflict: line[0] == b'u',
            submodule: fields > 2 && parts[2].starts_with(b"S"),
        });
    }
    Ok(out)
}
