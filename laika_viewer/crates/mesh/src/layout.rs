//! Tightly packed `bytemuck::Pod` GPU layouts mirrored 1-to-1 in WGSL shaders:
//! - `GpuVertex`: `24 B` (`[f32; 3]` position + `oct32` normal + `rgba8` + `object_row`)
//! - `InstanceRow`: `112 B` (`[f32; 16]` rotation/scale + `[f32; 4]` tint + flags/widths)
//! - `StrokeSegment`: `48 B` (screen-space extruded curve/crease ribbon + arrowhead cap)
//! - `MarkerDot`: `32 B` (point/cloud disc or lit splat)

use bytemuck::{Pod, Zeroable};

pub const FLAG_SELECTED: u32 = 1 << 0;
pub const FLAG_HOVERED: u32 = 1 << 1;
pub const FLAG_HIDDEN: u32 = 1 << 2;
pub const FLAG_WIREFRAME_ONLY: u32 = 1 << 3;
pub const FLAG_CONTACT: u32 = 1 << 4;
pub const FLAG_CLIPPING_PLANE: u32 = 1 << 5;
pub const FLAG_CLOSED_SOLID: u32 = 1 << 6;
pub const FLAG_ALPHA_OVERRIDE: u32 = 1 << 7;
pub const FLAG_FACE_OVERRIDE: u32 = 1 << 8;
pub const FLAG_EDGE_OVERRIDE: u32 = 1 << 9;
pub const FLAG_POINT_CLOUD: u32 = 1 << 10;
pub const FLAG_NODE_COLOR: u32 = 1 << 11;

pub const STROKE_ARROWHEAD: u32 = 1 << 0;
pub const STROKE_SURFACE_EDGE: u32 = 1 << 1;

/// Packed 24-byte mesh vertex (`pos: 12B`, `normal: 4B`, `color: 4B`, `row: 4B`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GpuVertex {
    pub position: [f32; 3],
    pub normal: u32,
    pub color_rgba: u32,
    pub object_row: u32,
}

const _: () = assert!(core::mem::size_of::<GpuVertex>() == 24);

/// Packed 112-byte object instance record (`model` holds rotation & scale only; world
/// translation lives in a separate camera-rebased `[f32; 4]` buffer to eliminate jitter).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct InstanceRow {
    pub model: [f32; 16],    // 64 B: upper-left 3x3 rotation/scale, zero translation
    pub tint_rgba: [f32; 4], // 16 B: layer/override RGBA
    pub flags: u32,          //  4 B: FLAG_* bitmask
    pub entity_slot: u32,    //  4 B: 1-based EntityId pick slot
    pub line_width_px: f32,  //  4 B: stroke width multiplier
    pub point_size_px: f32,  //  4 B: point/cloud radius in pixels
    pub reserved: [f32; 4],  // 16 B: opacity/effect parameters
}

const _: () = assert!(core::mem::size_of::<InstanceRow>() == 112);

impl Default for InstanceRow {
    fn default() -> Self {
        Self {
            model: [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
            tint_rgba: [1.0, 1.0, 1.0, 1.0],
            flags: 0,
            entity_slot: 0,
            line_width_px: 1.0,
            point_size_px: 1.0,
            reserved: [-1.0, 0.0, 0.0, 0.0],
        }
    }
}

/// Packed 48-byte curve/crease segment extruded in screen pixels by `ribbon.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct StrokeSegment {
    pub p0: [f32; 3],
    pub width_px: f32,
    pub p1: [f32; 3],
    pub object_row: u32,
    pub color_rgba: u32,
    pub head_kind: u32, // 0 = plain segment, 1 = arrow end-cap
    pub sub_id: u32,
    pub facing_oct: u32, // packed `(oct16(n0), oct16(n1))` or `NO_FACING`
}

const _: () = assert!(core::mem::size_of::<StrokeSegment>() == 48);

/// Packed 32-byte point/cloud splat record rendered by `point.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct MarkerDot {
    pub position: [f32; 3],
    pub radius_px: f32,
    pub color_rgba: u32,
    pub normal_oct: u32,
    pub object_row: u32,
    pub sub_id: u32,
}

const _: () = assert!(core::mem::size_of::<MarkerDot>() == 32);

/// Pack normalized `[f32; 4]` RGBA into little-endian `Unorm8x4` (`u32`).
pub fn pack_rgba8(rgba: [f32; 4]) -> u32 {
    let b = rgba.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    u32::from_le_bytes(b)
}
