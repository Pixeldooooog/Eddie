//! T105. Inspect PIDs and memory only. Never record paths, argv or process environments.
use serde::Serialize;
use std::collections::BTreeMap;
use std::mem::{size_of, size_of_val, MaybeUninit};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    pid: i32,
    parent: i32,
    role: &'static str,
    start_ticks: String,
    footprint_bytes: u64,
    rss_bytes: u64,
}

fn usage(pid: i32, parent: i32, role: &'static str) -> Option<Usage> {
    let mut info = MaybeUninit::<libc::rusage_info_v0>::uninit();
    // SAFETY: the buffer matches the supplied flavor. The kernel initializes it on success.
    let stats = unsafe {
        if libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V0, info.as_mut_ptr().cast()) != 0 {
            return None;
        }
        info.assume_init()
    };
    if stats.ri_proc_start_abstime == 0 {
        return None;
    }
    Some(Usage {
        pid,
        parent,
        role,
        start_ticks: stats.ri_proc_start_abstime.to_string(),
        footprint_bytes: stats.ri_phys_footprint,
        rss_bytes: stats.ri_resident_size,
    })
}

fn metadata(pid: i32) -> Option<(i32, bool)> {
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: only a complete response to the matching ABI is assumed initialized.
    let info = unsafe {
        if libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        ) != size
        {
            return None;
        }
        info.assume_init()
    };
    // SAFETY: getuid() takes no arguments and has no preconditions.
    if info.pbi_uid != unsafe { libc::getuid() } || info.pbi_pid != pid as u32 {
        return None;
    }
    let name = info.pbi_name.map(|x| x as u8);
    Some((info.pbi_ppid as i32, name.starts_with(b"com.apple.WebKit.")))
}

fn is_owned(root: i32, mut pid: i32, processes: &BTreeMap<i32, (i32, bool)>) -> bool {
    for _ in 0..64 {
        if pid == root {
            return true;
        }
        let Some(&(parent, _)) = processes.get(&pid) else {
            break;
        };
        if pid == parent {
            break;
        }
        pid = parent;
    }
    false
}

fn sample(root: i32) -> Result<(), &'static str> {
    let mut pids = vec![0_i32; 32768];
    // SAFETY: the exact writable byte length of this pid_t array is passed.
    let count = unsafe {
        libc::proc_listallpids(
            pids.as_mut_ptr().cast(),
            size_of_val(pids.as_slice()) as i32,
        )
    };
    if count <= 0 || count as usize >= pids.len() {
        return Err("inventory unavailable or truncated");
    }
    let processes: BTreeMap<_, _> = pids[..count as usize]
        .iter()
        .filter_map(|&pid| metadata(pid).map(|info| (pid, info)))
        .collect();
    if !processes.contains_key(&root) {
        return Err("host missing");
    }
    let mut rows = Vec::new();
    let mut missing = 0;
    for (&pid, &(parent, webkit)) in &processes {
        let role = if pid == root {
            "host"
        } else if is_owned(root, pid, &processes) {
            "child"
        } else if webkit {
            "unattributed-webkit"
        } else {
            continue;
        };
        if let Some(row) = usage(pid, parent, role) {
            rows.push(row);
        } else {
            missing += 1;
        }
    }
    if !rows.iter().any(|r| r.pid == root) {
        return Err("host footprint unavailable");
    }
    println!("{}", serde_json::json!({"rows":rows,"missing":missing}));
    Ok(())
}

fn main() {
    let Some(pid) = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<i32>().ok())
        .filter(|p| *p > 1)
    else {
        eprintln!("usage <test instance PID>");
        std::process::exit(2);
    };
    if let Err(error) = sample(pid) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pf2_unrelated_webkit_and_orphaned_processes_do_not_count_as_children() {
        let tree = BTreeMap::from([
            (2, (1, false)),
            (3, (2, false)),
            (4, (3, true)),
            (5, (1, true)),
            (6, (6, false)),
        ]);
        assert!(is_owned(2, 4, &tree));
        assert!(!is_owned(2, 5, &tree));
        assert!(!is_owned(2, 6, &tree));
        assert!(!is_owned(2, 7, &tree));
    }
}
