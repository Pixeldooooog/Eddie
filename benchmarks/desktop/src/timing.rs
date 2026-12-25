use serde::{Deserialize, Serialize};
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Metric {
    Ready,
    Key,
    Lost,
    Blur,
    Selection,
    Change,
    Cursor,
    Clock,
    Timeout,
    Order,
    Overlap,
    KeyDown,
    CommitAt,
    NextFrame,
    FirstInput,
    Refresh,
    Cancel,
    LoadFailure,
    Split,
    Zoom,
    Width,
    Height,
    Scale,
    ScreenWidth,
    ScreenHeight,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Observation {
    kind: Metric,
    value: f64,
    seq: u32,
}

static COUNT: AtomicU32 = AtomicU32::new(0);

// macOS supplies process start in the mach_absolute_time domain, including time before main.
// libc deprecates its Mach bindings in favor of a separate crate, the OS functions remain public.
#[allow(deprecated)]
fn elapsed_ms() -> Option<f64> {
    let mut usage = MaybeUninit::<libc::rusage_info_v0>::uninit();
    let mut scale = MaybeUninit::<libc::mach_timebase_info>::uninit();
    // SAFETY: buffers have the exact types required by RUSAGE_INFO_V0 and mach_timebase_info.
    // Both are read only after the corresponding calls have succeeded.
    unsafe {
        if libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V0,
            usage.as_mut_ptr().cast(),
        ) != 0
            || libc::mach_timebase_info(scale.as_mut_ptr()) != 0
        {
            return None;
        }
        let start = usage.assume_init().ri_proc_start_abstime;
        let scale = scale.assume_init();
        if start == 0 || scale.denom == 0 {
            return None;
        }
        let ticks = libc::mach_absolute_time().checked_sub(start)?;
        Some(ticks as f64 * f64::from(scale.numer) / f64::from(scale.denom) / 1_000_000.)
    }
}

pub fn observe(event: Observation) -> Result<(), &'static str> {
    if !event.value.is_finite() || event.value < 0. || event.value > 86_400_000. {
        return Err("invalid timing");
    }
    if COUNT.fetch_add(1, Ordering::Relaxed) >= 4096 {
        return Err("observation limit reached");
    }
    let report = serde_json::json!({"observation":event,"processMs":elapsed_ms()});
    println!("EDDIE_PROBE {report}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r28_telemetry_rejects_text() {
        let bad = r#"{"kind":"key","value":12,"seq":1,"body":"must not be logged"}"#;
        assert!(serde_json::from_str::<Observation>(bad).is_err());
        let ok = r#"{"kind":"key","value":2,"seq":2}"#;
        assert!(serde_json::from_str::<Observation>(ok).is_ok());
    }
}
