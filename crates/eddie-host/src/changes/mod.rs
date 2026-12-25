mod transaction;
use eddie_core::commands::{Fault, Result};
use std::time::{SystemTime, UNIX_EPOCH};
pub use transaction::Batch;
pub(crate) use transaction::Target;

fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Fault::Unavailable)?
        .as_millis() as u64)
}
