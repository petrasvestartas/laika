//! L0 `laika-viewer-model`: structured error values, SI/millimetre unit conversions,
//! validated identifiers, and serializable design-system theme tokens.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `laika_rs`, `wgpu`, `egui`,
//! `eframe`, `winit`, or `rfd`.
//!
//! ```rust
//! use laika_viewer_model::{CommandId, Metres, VolumeM3};
//! assert_eq!(Metres(2.5).to_mm().0, 2_500.0);
//! assert!((VolumeM3::from_mm3(1_000_000_000.0)?.0 - 1.0).abs() < 1.0e-12);
//! assert!(CommandId::parse("solid.block_with_hole").is_ok());
//! # Ok::<(), laika_viewer_model::Error>(())
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod array_rows;
pub mod error;
pub mod id;
pub mod instance_array;
pub mod theme;
pub mod units;

pub use array_rows::{ArrayRows, ArraySpan, COPY_SLOT_TAG, CopyRef, PickTarget, copy_slot};
pub use error::{Error, ErrorKind, Result};
pub use id::{CommandId, EntityId, LayerId};
pub use instance_array::{InstanceArray, MAX_COPIES};
pub use theme::{Rgba8, ThemeTokens};
pub use units::{
    MAX_COORD_MM, MAX_ITERATIONS, MM_PER_METRE, Metres, Millimetres, VolumeM3, ensure_bounded_mm,
    ensure_finite, ensure_finite3,
};
