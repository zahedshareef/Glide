//! The scroll engine: wheel impulses in, integer wheel deltas per frame out.
//!
//! It holds no clocks and no OS state. The platform layer feeds it timestamps and frame
//! intervals, which makes every behaviour reproducible in tests and in the UI preview
//! (the settings screen plots curves with this exact code via [`simulate`]).

pub mod accel;
pub mod physics;
pub mod quantize;

use std::sync::Arc;

use serde::{Deserialize, Serialize};

pub use accel::{AccelCurve, Accelerator};
pub use physics::{Axis, Model};
pub use quantize::{Granularity, Quantizer};

use crate::WHEEL_DELTA;

/// Fraction of one step per settle time used as the minimum tail speed.
const TAIL_FLOOR: f64 = 0.5;

/// A fully resolved scroll profile — everything the engine needs, no optionals.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    /// Wheel units scrolled per physical notch. 120 = the system's normal distance.
    pub step: f64,
    /// Time for a single notch to (95 %) finish, in milliseconds.
    pub duration_ms: f64,
    pub model: Model,
    /// Peak acceleration multiplier for fast spins (1 = off).
    pub accel_max: f64,
    /// Wheel speed, notches/s, where acceleration starts.
    pub accel_start: f64,
    /// Wheel speed, notches/s, where the peak is reached.
    pub accel_full: f64,
    pub granularity: Granularity,
    pub reverse: bool,
    pub smooth_horizontal: bool,
    pub shift_horizontal: bool,
    pub click_to_stop: bool,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            step: 120.0,
            duration_ms: 320.0,
            model: Model::Inertia,
            accel_max: 3.0,
            accel_start: 8.0,
            accel_full: 40.0,
            granularity: Granularity::Precise,
            reverse: false,
            smooth_horizontal: true,
            shift_horizontal: true,
            click_to_stop: true,
        }
    }
}

impl Params {
    /// Clamp every field into a range the engine is designed for.
    pub fn sanitized(mut self) -> Self {
        let fix = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        let d = Self::default();
        self.step = fix(self.step, 10.0, 1200.0, d.step);
        self.duration_ms = fix(self.duration_ms, 40.0, 1500.0, d.duration_ms);
        self.accel_max = fix(self.accel_max, 1.0, 10.0, d.accel_max);
        self.accel_start = fix(self.accel_start, 1.0, 200.0, d.accel_start);
        self.accel_full = fix(self.accel_full, self.accel_start + 1.0, 400.0, d.accel_full.max(self.accel_start + 1.0));
        self
    }

    pub fn curve(&self) -> AccelCurve {
        AccelCurve { max: self.accel_max, start: self.accel_start, full: self.accel_full }
    }

    fn settle_secs(&self) -> f64 {
        self.duration_ms / 1000.0
    }

    fn floor_speed(&self) -> f64 {
        TAIL_FLOOR * self.step / self.settle_secs()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Vertical,
    Horizontal,
}

/// Wheel deltas to inject this frame. Positive = up / right, as in Win32.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub vertical: i32,
    pub horizontal: i32,
}

impl Output {
    pub fn is_empty(&self) -> bool {
        self.vertical == 0 && self.horizontal == 0
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Lane {
    axis: Axis,
    quantizer: Quantizer,
    accel: Accelerator,
}

impl Lane {
    fn tick(&mut self, dt: f64, p: &Params) -> (f64, i32) {
        if self.axis.is_idle() {
            return (0.0, 0);
        }
        let x = self.axis.step(dt, p.model, p.settle_secs(), p.floor_speed());
        let mut out = self.quantizer.push(x, p.granularity);
        if self.axis.is_idle() {
            out += self.quantizer.flush(p.granularity);
        }
        (x, out)
    }

    fn stop(&mut self) {
        self.axis.stop();
        self.quantizer.reset();
        self.accel.reset();
    }
}

#[derive(Debug)]
pub struct Engine {
    params: Arc<Params>,
    lanes: [Lane; 2],
}

impl Default for Engine {
    fn default() -> Self {
        Self::new(Arc::new(Params::default()))
    }
}

impl Engine {
    pub fn new(params: Arc<Params>) -> Self {
        Self { params, lanes: [Lane::default(); 2] }
    }

    pub fn params(&self) -> &Arc<Params> {
        &self.params
    }

    /// Swap the active profile. Motion already in flight keeps going under the new rules.
    pub fn set_params(&mut self, params: Arc<Params>) {
        self.params = params;
    }

    fn lane(&mut self, d: Direction) -> &mut Lane {
        &mut self.lanes[d as usize]
    }

    /// Feed one physical wheel event. `delta` is in wheel units (±120 per notch on a normal
    /// wheel), `t` is a monotonic timestamp in seconds. Returns the distance queued.
    pub fn impulse(&mut self, dir: Direction, delta: f64, t: f64) -> f64 {
        let p = self.params.clone();
        let notches = delta / WHEEL_DELTA;
        let lane = self.lane(dir);
        let mult = lane.accel.on_event(t, notches, &p.curve());
        let mut distance = notches * p.step * mult;
        if p.reverse {
            distance = -distance;
        }
        let rem = lane.axis.remaining();
        if rem != 0.0 && rem.signum() != distance.signum() {
            lane.quantizer.reset();
        }
        lane.axis.push(distance);
        distance
    }

    /// Advance all axes by `dt` seconds.
    pub fn tick(&mut self, dt: f64) -> Output {
        let p = self.params.clone();
        Output {
            vertical: self.lanes[0].tick(dt, &p).1,
            horizontal: self.lanes[1].tick(dt, &p).1,
        }
    }

    pub fn is_idle(&self) -> bool {
        self.lanes.iter().all(|l| l.axis.is_idle())
    }

    pub fn remaining(&self, dir: Direction) -> f64 {
        self.lanes[dir as usize].axis.remaining()
    }

    pub fn wheel_rate(&self, dir: Direction) -> f64 {
        self.lanes[dir as usize].accel.rate()
    }

    /// Halt all motion immediately (click-to-stop, window change, Ctrl+wheel zoom).
    pub fn stop(&mut self) {
        self.lanes.iter_mut().for_each(Lane::stop);
    }
}

/// One point of a simulated scroll, for the settings preview.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Sample {
    /// Seconds since the first impulse.
    pub t: f64,
    /// Scroll speed in notches per second.
    pub speed: f64,
    /// Distance travelled so far, in notches.
    pub distance: f64,
}

/// Run the real engine offline: `impulses` are `(time_secs, wheel_delta)` pairs.
pub fn simulate(params: &Params, impulses: &[(f64, f64)], hz: f64, until: f64) -> Vec<Sample> {
    let p = params.clone().sanitized();
    let mut lane = Lane::default();
    let dt = 1.0 / hz.clamp(30.0, 1000.0);
    let mut pending = impulses.iter().copied().peekable();
    let mut out = Vec::with_capacity((until / dt) as usize + 1);
    let (mut t, mut dist) = (0.0, 0.0);
    out.push(Sample { t, speed: 0.0, distance: 0.0 });
    while t < until {
        while let Some(&(ti, d)) = pending.peek() {
            if ti > t {
                break;
            }
            let notches = d / WHEEL_DELTA;
            let mult = lane.accel.on_event(ti, notches, &p.curve());
            let sign = if p.reverse { -1.0 } else { 1.0 };
            lane.axis.push(sign * notches * p.step * mult);
            pending.next();
        }
        t += dt;
        let (x, _) = lane.tick(dt, &p);
        dist += x / WHEEL_DELTA;
        out.push(Sample { t, speed: x / WHEEL_DELTA / dt, distance: dist });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(e: &mut Engine, hz: f64) -> (i32, i32, usize) {
        let (mut v, mut h, mut frames) = (0, 0, 0);
        while !e.is_idle() {
            let o = e.tick(1.0 / hz);
            v += o.vertical;
            h += o.horizontal;
            frames += 1;
            assert!(frames < 10_000);
        }
        (v, h, frames)
    }

    #[test]
    fn one_notch_scrolls_exactly_one_step() {
        for model in [Model::Inertia, Model::Fluid] {
            for g in [Granularity::Precise, Granularity::Coarse, Granularity::Notch] {
                let mut e = Engine::new(Arc::new(Params { model, granularity: g, ..Params::default() }));
                e.impulse(Direction::Vertical, -120.0, 0.0);
                assert_eq!(drain(&mut e, 144.0).0, -120, "{model:?} {g:?}");
            }
        }
    }

    #[test]
    fn axes_are_independent() {
        let mut e = Engine::default();
        e.impulse(Direction::Vertical, 120.0, 0.0);
        e.impulse(Direction::Horizontal, -240.0, 0.0);
        let (v, h, _) = drain(&mut e, 60.0);
        assert_eq!((v, h), (120, -240));
    }

    #[test]
    fn reverse_flips_direction() {
        let mut e = Engine::new(Arc::new(Params { reverse: true, ..Params::default() }));
        e.impulse(Direction::Vertical, 120.0, 0.0);
        assert_eq!(drain(&mut e, 60.0).0, -120);
    }

    #[test]
    fn custom_step_scales_distance() {
        let mut e = Engine::new(Arc::new(Params { step: 300.0, ..Params::default() }));
        e.impulse(Direction::Vertical, 120.0, 0.0);
        assert_eq!(drain(&mut e, 60.0).0, 300);
    }

    #[test]
    fn stop_halts_everything() {
        let mut e = Engine::default();
        e.impulse(Direction::Vertical, 1200.0, 0.0);
        e.tick(1.0 / 60.0);
        e.stop();
        assert!(e.is_idle());
        assert!(e.tick(1.0 / 60.0).is_empty());
    }

    #[test]
    fn first_frame_responds_immediately() {
        // Latency matters more than anything: the very first frame must already move.
        for model in [Model::Inertia, Model::Fluid] {
            let mut e = Engine::new(Arc::new(Params { model, ..Params::default() }));
            e.impulse(Direction::Vertical, 120.0, 0.0);
            assert!(e.tick(1.0 / 144.0).vertical > 0, "{model:?}");
        }
    }

    #[test]
    fn simulate_matches_engine_distance() {
        let flat = Params { accel_max: 1.0, ..Params::default() };
        let s = simulate(&flat, &[(0.0, 120.0), (0.05, 120.0)], 240.0, 1.5);
        let last = s.last().unwrap();
        assert!((last.distance - 2.0).abs() < 1e-6, "{}", last.distance);
        assert!(s.iter().all(|x| x.speed >= 0.0));
    }

    #[test]
    fn sanitize_repairs_garbage() {
        let p = Params { step: f64::NAN, duration_ms: -5.0, accel_start: 50.0, accel_full: 10.0, ..Params::default() }
            .sanitized();
        assert_eq!(p.step, 120.0);
        assert_eq!(p.duration_ms, 40.0);
        assert!(p.accel_full > p.accel_start);
    }
}
