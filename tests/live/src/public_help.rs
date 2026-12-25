//! Explicit opt-in only. Run the public version/help commands in a real PTY with an empty home.
use crate::{launch::Provider, pty::Pty};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub fn run(shop: &Path) -> Result<(), &'static str> {
    let provider = crate::launch::requested()?;
    let home = shop.parent().ok_or("sample")?.join("empty-home");
    std::fs::create_dir(&home).map_err(|_| "home")?;
    let flags = if provider == Provider::Codex {
        vec![("--version", false), ("--help", false), ("--help", true)]
    } else {
        vec![("--version", false), ("--help", false)]
    };
    for (flag, resume) in flags {
        let mut cmd = provider.command(shop, resume)?;
        cmd.env_clear()
            .env("HOME", &home)
            .env("TMPDIR", &home)
            .env("CLAUDE_CONFIG_DIR", &home)
            .env("CODEX_HOME", &home)
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("DISABLE_AUTOUPDATER", "1")
            .env("DISABLE_TELEMETRY", "1")
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
            .arg(flag);
        let mut p = Pty::spawn(&mut cmd, 120, 30).map_err(|_| "pty")?;
        drop(cmd);
        let until = Instant::now() + Duration::from_secs(12);
        let mut output = Vec::new();
        while Instant::now() < until && output.len() < 128 * 1024 {
            match p.read() {
                Err(_) => break,
                Ok(bytes) if bytes.is_empty() => std::thread::sleep(Duration::from_millis(20)),
                Ok(bytes) => output.extend(bytes),
            }
        }
        let help = String::from_utf8_lossy(&output);
        if flag == "--help" {
            let expected = match provider {
                Provider::Claude => vec!["--permission-mode", "manual"],
                Provider::Codex => {
                    vec!["--sandbox", "read-only", "--ask-for-approval", "on-request"]
                }
            };
            if expected.iter().any(|option| !help.contains(option))
                || (resume && !help.contains("--last"))
            {
                return Err("unsupported CLI options");
            }
            println!(
                "{} PTY help: resume={resume}, options present, --ide={}",
                provider.name(),
                help.contains("--ide")
            );
        } else {
            let version = help
                .split_whitespace()
                .find(|word| {
                    word.chars().all(|c| c.is_ascii_digit() || c == '.') && word.contains('.')
                })
                .ok_or("version")?;
            println!("{} PTY version: {version}", provider.name());
        }
        if !p.succeeded() {
            return Err("CLI exit");
        }
    }
    Ok(())
}
