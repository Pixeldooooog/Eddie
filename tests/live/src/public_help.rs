//! Explicit opt-in only. Run the public version/help commands in a real PTY with an empty home.
use crate::{launch::Provider, pty::Pty};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub fn run(shop: &Path) -> Result<(), &'static str> {
    let provider = Provider::Claude;
    let home = shop.parent().ok_or("sample")?.join("empty-home");
    std::fs::create_dir(&home).map_err(|_| "home")?;
    for flag in ["--version", "--help"] {
        let mut cmd = provider.command(shop, false)?;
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
            println!(
                "{} PTY help: manual={}, --ide={}",
                provider.name(),
                help.contains("manual"),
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
