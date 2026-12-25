//! Track only descendants of our adapter. Never signal a PID supplied by DAP.
use std::collections::{HashMap, HashSet};
fn identity(pid: i32) -> Option<(i32, u64, u64)> {
    let mut data = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = std::mem::size_of_val(&data) as i32;
    // A complete PROC_PIDTBSDINFO record contains the parent and birth time.
    if unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            data.as_mut_ptr().cast(),
            size,
        )
    } != size
    {
        return None;
    }
    let data = unsafe { data.assume_init() };
    Some((
        data.pbi_ppid as i32,
        data.pbi_start_tvsec,
        data.pbi_start_tvusec,
    ))
}
#[derive(Default)]
pub(super) struct Children(HashMap<i32, (u64, u64)>);
impl Children {
    pub fn scan(&mut self, leader: u32) {
        self.0
            .retain(|&pid, birth| identity(pid).is_some_and(|(_, s, u)| *birth == (s, u)));
        let mut stack = vec![leader as i32];
        let mut seen = HashSet::new();
        while let Some(parent) = stack.pop() {
            if !seen.insert(parent) || seen.len() > 256 || self.0.len() >= 256 {
                break;
            }
            let mut pids = [0i32; 256];
            // Never enumerate unrelated processes or request command lines.
            let n = unsafe {
                libc::proc_listchildpids(
                    parent,
                    pids.as_mut_ptr().cast(),
                    std::mem::size_of_val(&pids) as i32,
                )
            };
            for pid in pids.into_iter().take(n.max(0) as usize).filter(|v| *v > 1) {
                if let Some((ppid, s, u)) = identity(pid) {
                    if ppid == parent && self.0.len() < 256 {
                        self.0.insert(pid, (s, u));
                        stack.push(pid);
                    }
                }
            }
        }
    }
}
impl Drop for Children {
    fn drop(&mut self) {
        for (&pid, &birth) in &self.0 {
            if identity(pid).is_some_and(|(_, s, u)| birth == (s, u)) {
                // The process still has the birth time recorded under this adapter.
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
        }
    }
}
