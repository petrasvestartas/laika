//! Perlin quintic `smootherstep` easing (`6t^5 - 15t^4 + 10t^3`) and generic `Tween<T>`.

use crate::tex::Rgba;

/// Quintic smootherstep easing over `t` clamped to `[0, 1]`.
pub fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let s = 1.0 - t;
    t * t * t * (10.0 * s * s + 5.0 * s * t + t * t)
}

/// Pulse from `0 -> 1 -> 0` over `t in [0, 1]`.
pub(crate) fn there_and_back(t: f64) -> f64 {
    smooth(if t < 0.5 { 2.0 * t } else { 2.0 * (1.0 - t) })
}

pub(crate) fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(crate) fn with_alpha(mut c: Rgba, a: f32) -> Rgba {
    c[3] *= a;
    c
}

/// Time-interpolated value transitioning from `from` to `to` over `dur` milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Tween<T: Copy> {
    from: T,
    pub(crate) to: T,
    t0: f64,
    dur: f64,
}

/// Linearly interpolable value domain.
pub trait Lerp: Copy {
    fn lerp(a: Self, b: Self, t: f64) -> Self;
}

impl Lerp for f32 {
    fn lerp(a: f32, b: f32, t: f64) -> f32 {
        a + (b - a) * t as f32
    }
}

impl Lerp for [f32; 2] {
    fn lerp(a: Self, b: Self, t: f64) -> Self {
        [f32::lerp(a[0], b[0], t), f32::lerp(a[1], b[1], t)]
    }
}

impl Lerp for [f64; 3] {
    fn lerp(a: Self, b: Self, t: f64) -> Self {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    }
}

impl Lerp for Rgba {
    fn lerp(a: Self, b: Self, t: f64) -> Self {
        mix(a, b, t as f32)
    }
}

impl<T: Lerp> Tween<T> {
    pub(crate) fn fixed(v: T) -> Self {
        Tween {
            from: v,
            to: v,
            t0: 0.0,
            dur: 0.0,
        }
    }

    pub(crate) fn at(&self, now: f64) -> T {
        if self.dur <= 0.0 || now >= self.t0 + self.dur {
            return self.to;
        }
        if now <= self.t0 {
            return self.from;
        }
        T::lerp(self.from, self.to, smooth((now - self.t0) / self.dur))
    }

    pub(crate) fn set(&mut self, to: T, now: f64, dur: f64) {
        self.from = self.at(now);
        self.to = to;
        self.t0 = now;
        self.dur = dur;
    }

    pub(crate) fn retarget(&mut self, to: T, now: f64, dur: f64, animate: bool) {
        if animate {
            self.set(to, now, dur);
        } else {
            *self = Tween::fixed(to);
        }
    }

    pub(crate) fn snap(&mut self) {
        self.from = self.to;
        self.dur = 0.0;
    }

    pub(crate) fn busy(&self, now: f64) -> bool {
        self.dur > 0.0 && now < self.t0 + self.dur
    }
}
