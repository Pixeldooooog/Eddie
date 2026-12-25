use super::{object_id, Repo, MAX};
use eddie_core::{
    commands::{Fault, Result},
    tools::git::{Blame, Branch, Commit},
};

fn text(bytes: Vec<u8>) -> Result<String> {
    String::from_utf8(bytes).map_err(|_| Fault::Invalid)
}
impl Repo {
    pub fn history(&self, path: Option<&str>, skip: u32) -> Result<Vec<Commit>> {
        if skip > 100_000 {
            return Err(Fault::Limit);
        }
        let offset = format!("--skip={skip}");
        let mut args = vec![
            "log",
            "--no-show-signature",
            "--no-decorate",
            "--no-notes",
            "-100",
            &offset,
            "--format=%H%x00%an%x00%at%x00%s",
            "-z",
            "--",
        ];
        if let Some(name) = path {
            self.at(name)?;
            args.push(name);
        }
        let raw = text(self.bytes(&args, MAX)?)?;
        let mut records = raw.split_terminator('\0');
        let mut out = Vec::new();
        while let Some(hash) = records.next() {
            if !object_id(hash) {
                return Err(Fault::Invalid);
            }
            let author = records.next().ok_or(Fault::Invalid)?.into();
            let at = records
                .next()
                .ok_or(Fault::Invalid)?
                .parse()
                .map_err(|_| Fault::Invalid)?;
            let subject = records.next().ok_or(Fault::Invalid)?.into();
            out.push(Commit {
                hash: hash.into(),
                author,
                at,
                subject,
            });
        }
        Ok(out)
    }
    pub fn detail(&self, hash: &str) -> Result<String> {
        if !object_id(hash) {
            return Err(Fault::Invalid);
        }
        text(self.bytes(
            &[
                "show",
                "--no-show-signature",
                "--no-notes",
                "--format=fuller",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--no-decorate",
                "--stat",
                "--patch",
                hash,
                "--",
            ],
            MAX,
        )?)
    }
    pub fn blame(&self, path: &str, line: u32) -> Result<Blame> {
        self.at(path)?;
        if line == 0 {
            return Err(Fault::Invalid);
        }
        let raw = text(self.bytes(
            &[
                "blame",
                "--no-textconv",
                "--line-porcelain",
                "-L",
                &format!("{line},{line}"),
                "--",
                path,
            ],
            MAX,
        )?)?;
        let hash = raw
            .split(' ')
            .next()
            .filter(|h| object_id(h))
            .ok_or(Fault::Invalid)?;
        let get = |field: &str| {
            raw.lines()
                .find_map(|s| s.strip_prefix(field))
                .ok_or(Fault::Invalid)
        };
        let commit = Commit {
            hash: hash.into(),
            author: get("author ")?.into(),
            at: get("author-time ")?.parse().map_err(|_| Fault::Invalid)?,
            subject: get("summary ")?.into(),
        };
        let path = get("filename ")?;
        self.at(path)?;
        Ok(Blame {
            commit,
            path: path.into(),
            line,
        })
    }
    pub fn branches(&self) -> Result<Vec<Branch>> {
        let raw = text(self.bytes(
            &[
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(refname:strip=2)%00%(objectname)%00%(HEAD)%00%(worktreepath)",
                "refs/heads/",
            ],
            MAX,
        )?)?;
        let mut out = Vec::new();
        for row in raw.lines() {
            let [name, hash, current, occupied]: [&str; 4] = row
                .split('\0')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| Fault::Invalid)?;
            if out.len() >= 10000 {
                return Err(Fault::Limit);
            }
            if !object_id(hash) || name.is_empty() {
                return Err(Fault::Invalid);
            }
            out.push(Branch {
                name: name.into(),
                hash: hash.into(),
                current: current == "*",
                occupied: !occupied.is_empty() && current != "*",
            });
        }
        Ok(out)
    }
    pub fn conflict(&self, path: &str) -> Result<serde_json::Value> {
        self.at(path)?;
        if !self
            .status()?
            .entries
            .iter()
            .any(|e| e.path == path && e.conflict)
        {
            return Err(Fault::Stale);
        }
        let mut result = serde_json::json!({});
        for (stage, label) in [(1, "base"), (2, "ours"), (3, "theirs")] {
            let out = self.execute(
                &["cat-file", "blob", &format!(":{stage}:{path}")],
                None,
                MAX,
            )?;
            result[label] = if out.status.success() {
                serde_json::Value::String(text(out.bytes)?)
            } else {
                serde_json::Value::Null
            };
        }
        Ok(result)
    }
}
