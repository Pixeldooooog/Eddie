use super::Panels;
use crate::{executable::Environment, lifecycle::Sessions};
use eddie_core::{
    commands::{Fault, Result},
    panels::{Capabilities, Launch, Panel, Provider},
    workspace::Access,
};
use std::path::Path;

fn executable(p: Provider) -> &'static str {
    match p {
        Provider::Claude => "claude",
        Provider::Codex => "codex",
        Provider::Custom | Provider::Shell => "",
    }
}
fn arguments(p: Provider, resume: bool) -> Result<Vec<&'static str>> {
    match p {
        Provider::Claude => {
            let mut args = vec!["--permission-mode", "manual"];
            if resume {
                args.push("--continue");
            }
            Ok(args)
        }
        Provider::Codex => {
            let mut args = if resume {
                vec!["resume", "--last"]
            } else {
                vec![]
            };
            args.extend(["--sandbox", "read-only", "--ask-for-approval", "on-request"]);
            Ok(args)
        }
        Provider::Custom if !resume => Ok(vec![]),
        _ => Err(Fault::Forbidden),
    }
}
fn environment(s: &Sessions, window: &str) -> Result<Environment> {
    let mut roots = vec![];
    for root in s.current(window)?.roots {
        roots.push(
            s.grant(window, &root.ticket, Access::Browse)?
                .boundary
                .path(),
        );
    }
    Ok(Environment::new(roots))
}
pub fn discover(s: &Sessions, window: &str) -> Result<Vec<Capabilities>> {
    let env = environment(s, window)?;
    Ok([Provider::Claude, Provider::Codex, Provider::Custom]
        .into_iter()
        .map(|p| Capabilities {
            provider: p,
            available: env.resolve(executable(p), None).is_ok(),
            resume: p != Provider::Custom,
            selection: false,
            mode: match p {
                Provider::Claude => "--permission-mode manual",
                Provider::Codex => "--sandbox read-only --ask-for-approval on-request",
                _ => "由你选择可执行文件，权限由该程序控制",
            }
            .into(),
        })
        .collect())
}
impl Panels {
    pub fn launch(
        &self,
        s: &Sessions,
        window: &str,
        config: Launch,
        picked: Option<&Path>,
    ) -> Result<Panel> {
        let grant = s.grant(window, &config.ticket, Access::Execute)?;
        if config.custom.is_some() || config.provider == Provider::Custom && picked.is_none() {
            return Err(Fault::Forbidden);
        }
        let args = arguments(config.provider, config.resume)?;
        let env = environment(s, window)?;
        let path = env.resolve(executable(config.provider), picked)?;
        let mut command = env.command(&path)?;
        command.args(args);
        self.spawn(&grant, config, &mut command)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ag4_checked_argv_and_no_unattended_fallback() {
        assert_eq!(
            arguments(Provider::Claude, false).unwrap(),
            ["--permission-mode", "manual"]
        );
        assert_eq!(
            arguments(Provider::Claude, true).unwrap(),
            ["--permission-mode", "manual", "--continue"]
        );
        assert_eq!(
            arguments(Provider::Codex, false).unwrap(),
            ["--sandbox", "read-only", "--ask-for-approval", "on-request"]
        );
        assert_eq!(
            arguments(Provider::Codex, true).unwrap(),
            [
                "resume",
                "--last",
                "--sandbox",
                "read-only",
                "--ask-for-approval",
                "on-request"
            ]
        );
        assert!(arguments(Provider::Custom, true).is_err());
        assert!(arguments(Provider::Shell, false).is_err());
    }
}
