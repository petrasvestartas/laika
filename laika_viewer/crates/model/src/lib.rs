//! L0 `laika-viewer-model`: structured error values, SI/millimetre unit conversions,
//! validated identifiers, and serializable design-system theme tokens.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `laika_rs`, `wgpu`, `egui`,
//! `eframe`, `winit`, or `rfd`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod error;
pub mod id;
pub mod theme;
pub mod units;

pub use error::{Error, ErrorKind, Result};
pub use id::{CommandId, EntityId, LayerId};
pub use theme::{Rgba8, ThemeTokens};
pub use units::{
    MAX_COORD_MM, MAX_ITERATIONS, MM_PER_METRE, Metres, Millimetres, VolumeM3, ensure_bounded_mm,
    ensure_finite, ensure_finite3,
};
