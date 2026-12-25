use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Codex,
}

pub fn requested() -> Result<Provider, &'static str> {
    match std::env::var("EDDIE_PROVIDER").as_deref() {
        Ok("claude") => Ok(Provider::Claude),
        Ok("codex") => Ok(Provider::Codex),
        _ => Err("cli.unknown"),
    }
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    pub fn args(self, resume: bool) -> Vec<&'static str> {
        match self {
            Self::Claude => {
                let mut args = vec!["--permission-mode", "manual"];
                if resume {
                    args.push("--continue");
                }
                args
            }
            Self::Codex => {
                let mut args = if resume {
                    vec!["resume", "--last"]
                } else {
                    vec![]
                };
                args.extend(["--sandbox", "read-only", "--ask-for-approval", "on-request"]);
                args
            }
        }
    }

    pub fn command(self, root: &Path, resume: bool) -> Result<Command, &'static str> {
        let executable = std::env::var_os(format!("EDDIE_{}_BIN", self.name().to_uppercase()))
            .map(PathBuf::from)
            .ok_or("cli.missing")?;
        let mut command = Command::new(checked_executable(&executable, root)?);
        command.args(self.args(resume)).current_dir(root);
        Ok(command)
    }
}

fn checked_executable(executable: &Path, root: &Path) -> Result<PathBuf, &'static str> {
    if !executable.is_absolute() {
        return Err("cli.path");
    }
    let path = executable.canonicalize().map_err(|_| "cli.missing")?;
    if !path.is_file() || path.starts_with(root) || executable.starts_with(root) {
        return Err("cli.path");
    }
    Ok(path)
}

pub fn sample() -> Result<PathBuf, &'static str> {
    let path = std::env::var_os("EDDIE_SYNTHETIC_SHOP").ok_or("sample.missing")?;
    let root = Path::new(&path)
        .canonicalize()
        .map_err(|_| "sample.missing")?;
    let parent = root.parent().ok_or("sample.missing")?;
    if !root.ends_with("S7/shop")
        || !parent.join("../manifest.json").is_file()
        || !root.join(".git").is_dir()
        || !root.join("api/orders/handler.go").is_file()
    {
        return Err("sample.invalid");
    }
    Ok(root)
}

#[cfg(test)]
#[path = "../codex/launch.rs"]
mod codex_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ag4_claude_manual_no_ide_or_unattended_flags() {
        assert_eq!(
            Provider::Claude.args(false),
            ["--permission-mode", "manual"]
        );
        assert_eq!(
            Provider::Claude.args(true),
            ["--permission-mode", "manual", "--continue"]
        );
    }
    #[test]
    fn ag5_no_executable_from_workspace_or_relative_search() {
        assert!(checked_executable(Path::new("claude"), Path::new("/tmp")).is_err());
        let exe = std::env::current_exe().unwrap();
        assert!(checked_executable(&exe, exe.parent().unwrap()).is_err());
    }
}
