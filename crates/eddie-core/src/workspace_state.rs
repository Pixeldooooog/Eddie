use crate::commands::{Fault, Result};
use crate::workspace::{Root, Workspace, VERSION};

pub fn empty(window: &str, id: String) -> Workspace {
    Workspace {
        window: window.into(),
        version: VERSION,
        id,
        generation: 0,
        roots: Vec::new(),
    }
}

pub fn replace(
    state: &Workspace,
    expected: u32,
    id: String,
    mut roots: Vec<Root>,
    mut nonce: impl FnMut() -> String,
) -> Result<Workspace> {
    if state.generation != expected {
        return Err(Fault::Expired);
    }
    if roots.len() > 32 {
        return Err(Fault::Limit);
    }
    let generation = expected.checked_add(1).ok_or(Fault::Expired)?;
    for root in &mut roots {
        let ticket = &mut root.ticket;
        ticket.workspace = id.clone();
        ticket.window = state.window.clone();
        ticket.generation = generation;
        ticket.token = nonce();
    }
    Ok(Workspace {
        version: VERSION,
        id,
        window: state.window.clone(),
        generation,
        roots,
    })
}
