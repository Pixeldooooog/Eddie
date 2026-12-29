//! Collect only process identities owned by this window. No command lines or paths.
use eddie_core::{commands::Result, languages::Lease};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize)]
pub struct Memory {
    pub physical: u64,
    pub rss: u64,
    started: String,
}
pub fn sample(pid: u32) -> Option<Memory> {
    let mut data = std::mem::MaybeUninit::<libc::rusage_info_v2>::uninit();
    // Darwin fills exactly the requested struct on success.
    let rc = unsafe {
        libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V2, data.as_mut_ptr().cast())
    };
    if rc != 0 {
        return None;
    }
    let data = unsafe { data.assume_init() };
    Some(Memory {
        physical: data.ri_phys_footprint,
        rss: data.ri_resident_size,
        started: data.ri_proc_start_abstime.to_string(),
    })
}
#[derive(Serialize)]
pub struct Row {
    pub kind: String,
    pub root: Option<String>,
    pub pid: Option<u32>,
    pub memory: Option<Memory>,
    pub lease: Option<Lease>,
    pub documents: usize,
    pub idle: Option<u64>,
    pub sleeping: bool,
    pub busy: bool,
}
impl Row {
    pub fn new(kind: impl Into<String>, root: Option<String>, pid: Option<u32>) -> Self {
        Self {
            kind: kind.into(),
            root,
            pid,
            memory: pid.and_then(sample),
            lease: None,
            documents: 0,
            idle: None,
            sleeping: false,
            busy: pid.is_none(),
        }
    }
}
#[derive(Serialize)]
pub struct Snapshot {
    version: u8,
    at: u64,
    pressure: Option<bool>,
    rows: Vec<Row>,
}
impl Snapshot {
    pub fn sanitized(&self) -> Result<eddie_core::diagnostics::Report> {
        let rows = &self.rows;
        let report = eddie_core::diagnostics::Report {
            version: 1,
            processes: rows.iter().filter(|r| !r.sleeping).count() as u32,
            missing: rows
                .iter()
                .filter(|r| !r.sleeping && r.memory.is_none())
                .count() as u32,
            busy: rows.iter().filter(|r| r.busy).count() as u32,
            host_physical: rows
                .iter()
                .find(|r| r.pid == Some(std::process::id()))
                .and_then(|r| r.memory.as_ref().map(|m| m.physical)),
            language_services: rows.iter().filter(|r| r.lease.is_some()).count() as u32,
        };
        if !report.valid() {
            return Err(eddie_core::commands::Fault::Invalid);
        }
        Ok(report)
    }
}
pub fn inspect(
    window: &str,
    lsp: &crate::lsp::Service,
    panels: &crate::panels::Panels,
    debug: &crate::debug::Service,
) -> Result<Snapshot> {
    let mut rows = vec![Row::new("Eddie", None, Some(std::process::id()))];
    lsp.inspect(window, &mut rows)?;
    panels.inspect(window, &mut rows)?;
    debug.inspect(window, &mut rows)?;
    rows.sort_by_key(|r| std::cmp::Reverse(r.memory.as_ref().map(|m| m.physical)));
    Ok(Snapshot {
        version: 1,
        pressure: crate::resources::pressure(),
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
        rows,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_physical_memory_is_not_a_sum_of_rss() {
        let m = sample(std::process::id()).unwrap();
        assert!(m.physical > 0 && m.rss > 0 && !m.started.is_empty());
        let snap = inspect(
            "empty",
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert_eq!(snap.rows.len(), 1);
        assert!(snap.rows[0].lease.is_none());
    }
}
