//! Hostile-input byte, object-count, and coordinate finiteness gates (`AGENTS.md`).

use laika_rs::Session;
use laika_viewer_model::{Error, MAX_COORD_MM, Result};

/// Maximum input payload accepted by `laika-viewer-io` (`128 MiB`).
pub const MAX_FILE_BYTES: usize = 128 * 1024 * 1024;

/// Maximum live object count accepted in a single decoded `Session`.
pub const MAX_SCENE_OBJECTS: usize = 500_000;

/// Reject payloads larger than `MAX_FILE_BYTES` before allocating decode structures.
pub fn validate_bytes_len(len: usize, label: &str) -> Result<()> {
    if len > MAX_FILE_BYTES {
        return Err(Error::out_of_bounds(format!(
            "{label} ({len} bytes) exceeds MAX_FILE_BYTES ({MAX_FILE_BYTES})"
        )));
    }
    Ok(())
}

/// Validate object count and world-transform finiteness on a freshly decoded `Session`.
pub fn validate_session(session: &Session) -> Result<()> {
    let guids = session.order();
    if guids.len() > MAX_SCENE_OBJECTS {
        return Err(Error::out_of_bounds(format!(
            "session object count ({}) exceeds cap ({MAX_SCENE_OBJECTS})",
            guids.len()
        )));
    }
    for (_, xf) in session.world_xforms() {
        for v in xf.m {
            if !v.is_finite() || v.abs() > MAX_COORD_MM * 10.0 {
                return Err(Error::non_finite("Session world transform entry"));
            }
        }
    }
    Ok(())
}
