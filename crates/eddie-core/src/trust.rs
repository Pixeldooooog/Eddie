use crate::{
    commands::{Fault, Result},
    workspace::{Access, Root, Ticket, Workspace, VERSION},
};

pub fn authorize<'a>(
    state: &'a Workspace,
    caller: &str,
    ticket: &Ticket,
    action: Access,
) -> Result<&'a Root> {
    if state.version != VERSION
        || ticket.version != VERSION
        || state.window != caller
        || ticket.window != caller
        || ticket.workspace != state.id
        || ticket.generation != state.generation
    {
        return Err(Fault::Expired);
    }
    let root = state
        .roots
        .iter()
        .find(|r| r.ticket == *ticket)
        .ok_or(Fault::Expired)?;
    if action != Access::Browse && !root.trusted {
        return Err(Fault::Untrusted);
    }
    if action == Access::Execute && root.single_file {
        return Err(Fault::Forbidden);
    }
    Ok(root)
}

pub fn relative(path: &str, allow_root: bool) -> Result<()> {
    if path.is_empty() && allow_root {
        return Ok(());
    }
    if path.len() > 4096
        || path.starts_with('/')
        || path.contains('\\')
        || path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic()
        || path
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        || path
            .split('/')
            .any(|s| matches!(s, "" | "." | ".." | "~") || s.len() > 1024)
    {
        return Err(Fault::InvalidPath);
    }
    Ok(())
}
