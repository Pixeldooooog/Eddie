//! Memory pressure is a hint. Never evict a leased document or interrupt a request.
pub fn pressure() -> Option<bool> {
    let mut level = 0i32;
    let mut size = std::mem::size_of_val(&level);
    // macOS returns a single integer with normal/warning/critical flags.
    let rc = unsafe {
        libc::sysctlbyname(
            c"kern.memorystatus_vm_pressure_level".as_ptr(),
            std::ptr::addr_of_mut!(level).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (rc == 0 && size == std::mem::size_of_val(&level)).then_some(level & 6 != 0)
}
pub fn sleep_due(documents: usize, seconds: u64, pressure: bool) -> bool {
    documents == 0 && (seconds >= 240 || (pressure && seconds >= 5))
}
pub fn service_limit(active: usize, window: usize, pressure: bool) -> bool {
    active >= 6 || window >= 4 || pressure && active >= 2
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leases_and_inflight_grace_survive_pressure() {
        assert!(!sleep_due(1, 7200, true));
        assert!(!sleep_due(0, 4, true));
        assert!(sleep_due(0, 5, true));
        assert!(!sleep_due(0, 239, false));
        assert!(sleep_due(0, 240, false));
        assert!(service_limit(2, 1, true));
        assert!(!service_limit(2, 1, false));
        assert!(service_limit(4, 4, false));
        assert!(service_limit(6, 2, false));
    }
}
