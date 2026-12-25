//! Local project tools. Repository and process ownership is checked again for every action.
pub mod debug;
pub mod git;
use crate::{
    commands::{Fault, Result},
    panels::{Panel, Provider},
    trust::relative,
    workspace::{Ticket, VERSION},
};

pub fn shell(panel: &Panel, ticket: &Ticket) -> Result<()> {
    if panel.version != VERSION
        || panel.provider != Provider::Shell
        || panel.id.is_empty()
        || panel.serial == 0
        || panel.ticket != *ticket
    {
        return Err(Fault::Stale);
    }
    relative(&panel.cwd, true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ws7_shell_is_not_an_assistant_and_old_generation_cannot_control_a_debugger() {
        let mut panel: Panel =
            serde_json::from_str(include_str!("../panels/example.json")).unwrap();
        let mut ticket = panel.ticket.clone();
        assert_eq!(shell(&panel, &ticket), Err(Fault::Stale));
        panel.provider = Provider::Shell;
        assert!(shell(&panel, &ticket).is_ok());
        ticket.generation += 1;
        assert_eq!(shell(&panel, &ticket), Err(Fault::Stale));
        let data = include_str!("example.json");
        let s: debug::Session = serde_json::from_str(data).unwrap();
        assert!(s.owns(&panel.ticket));
        assert!(!s.owns(&ticket));
        assert!(
            serde_json::from_str::<debug::Session>(&data.replace("lldb", "arbitrary")).is_err()
        );
    }
}
