//! Per-axis motion models.
//!
//! Every model is integrated analytically from `dt`, so the result is identical whether the
//! render loop runs at 60, 144 or 360 Hz, and a late frame never causes a visible jump.
//! New impulses are *added* to the remaining distance instead of restarting a curve, which is
//! what makes rapid wheel spins feel continuous rather than stepping.

use serde::{Deserialize, Serialize};

/// How the remaining distance is played out over time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    /// Exponential decay. Full speed on the first frame, then a long soft tail.
    /// Feels immediate; the closest to a "native but smooth" wheel.
    #[default]
    Inertia,
    /// Critically damped spring. Velocity is continuous even when a notch arrives,
    /// so the onset eases in as well as out. Softer, more "fluid".
    Fluid,
}

/// Ratio of the 95 %-settle time that defines each model's rate constant.
/// Exponential: e^-3 ≈ 0.05.  Critically damped: (1 + x)e^-x = 0.05 at x ≈ 4.744.
const INERTIA_SETTLE: f64 = 3.0;
const FLUID_SETTLE: f64 = 4.743_864_9;

/// Below this many units left, the rest is emitted at once and the axis settles.
pub const SETTLE_EPSILON: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Axis {
    /// Distance still to emit (target − position), in wheel units.
    remaining: f64,
    /// Current emission velocity, in wheel units per second.
    velocity: f64,
}

impl Axis {
    pub fn remaining(&self) -> f64 {
        self.remaining
    }

    pub fn velocity(&self) -> f64 {
        self.velocity
    }

    pub fn is_idle(&self) -> bool {
        self.remaining == 0.0
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Queue more distance. A change of direction cancels whatever was still in flight,
    /// so flicking the wheel back stops the page instantly instead of fighting the tail.
    pub fn push(&mut self, distance: f64) {
        if distance == 0.0 {
            return;
        }
        if self.remaining != 0.0 && distance.signum() != self.remaining.signum() {
            self.stop();
        }
        self.remaining += distance;
    }

    /// Advance by `dt` seconds and return the distance to emit for this frame.
    ///
    /// `floor_speed` (units/s) bounds the tail: the axis always moves at least this fast,
    /// which turns an asymptotic exponential creep into a crisp, finite ending and also
    /// guarantees a visible response on the very first frame.
    pub fn step(&mut self, dt: f64, model: Model, settle_secs: f64, floor_speed: f64) -> f64 {
        if self.remaining == 0.0 || dt <= 0.0 {
            return 0.0;
        }
        let settle = settle_secs.max(1e-3);
        let dir = self.remaining.signum();

        let mut out = match model {
            Model::Inertia => {
                let tau = settle / INERTIA_SETTLE;
                self.remaining * (1.0 - (-dt / tau).exp())
            }
            Model::Fluid => {
                // Spring position measured as error x = pos − target = −remaining.
                let w = FLUID_SETTLE / settle;
                let x0 = -self.remaining;
                let v0 = self.velocity;
                let c = v0 + w * x0;
                let decay = (-w * dt).exp();
                let x1 = (x0 + c * dt) * decay;
                let v1 = (v0 - w * c * dt) * decay;
                self.velocity = v1;
                x1 - x0
            }
        };

        // Never run backwards (a spring arriving with momentum may want to) ...
        if out.signum() != dir {
            out = 0.0;
        }
        // ... never move slower than the floor ...
        let floor = (floor_speed * dt).min(self.remaining.abs());
        if out.abs() < floor {
            out = floor * dir;
        }
        // ... and never pass the target.
        if out.abs() >= self.remaining.abs() {
            out = self.remaining;
        }

        self.remaining -= out;
        if self.remaining.abs() <= SETTLE_EPSILON {
            out += self.remaining;
            self.stop();
            return out;
        }

        match model {
            Model::Inertia => self.velocity = out / dt,
            Model::Fluid => {
                // Keep the spring's velocity consistent with what was actually emitted.
                if self.velocity.signum() != dir {
                    self.velocity = 0.0;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(model: Model, hz: f64, distance: f64, settle: f64) -> (f64, f64) {
        let mut a = Axis::default();
        a.push(distance);
        let dt = 1.0 / hz;
        let (mut total, mut t) = (0.0, 0.0);
        while !a.is_idle() {
            total += a.step(dt, model, settle, 60.0);
            t += dt;
            assert!(t < 5.0, "never settled");
        }
        (total, t)
    }

    #[test]
    fn emits_exactly_the_requested_distance() {
        for model in [Model::Inertia, Model::Fluid] {
            for hz in [30.0, 60.0, 144.0, 360.0] {
                let (total, _) = run(model, hz, 360.0, 0.3);
                assert!((total - 360.0).abs() < 1e-9, "{model:?}@{hz}: {total}");
            }
        }
    }

    #[test]
    fn settle_time_is_frame_rate_independent() {
        for model in [Model::Inertia, Model::Fluid] {
            let (_, t60) = run(model, 60.0, 240.0, 0.3);
            let (_, t240) = run(model, 240.0, 240.0, 0.3);
            assert!((t60 - t240).abs() < 0.03, "{model:?}: {t60} vs {t240}");
        }
    }

    #[test]
    fn tail_is_bounded() {
        for model in [Model::Inertia, Model::Fluid] {
            let (_, t) = run(model, 120.0, 120.0, 0.36);
            assert!(t < 0.36 * 1.6, "{model:?} took {t}s");
        }
    }

    #[test]
    fn reversal_cancels_in_flight_distance() {
        let mut a = Axis::default();
        a.push(600.0);
        a.step(1.0 / 60.0, Model::Inertia, 0.3, 0.0);
        a.push(-120.0);
        assert_eq!(a.remaining(), -120.0);
    }

    #[test]
    fn fluid_never_overshoots_or_reverses() {
        let mut a = Axis::default();
        let dt = 1.0 / 144.0;
        for i in 0..400 {
            if i % 6 == 0 && i < 120 {
                a.push(120.0);
            }
            let out = a.step(dt, Model::Fluid, 0.4, 30.0);
            assert!(out >= 0.0, "frame {i} emitted {out}");
            assert!(a.remaining() >= 0.0);
        }
    }

    #[test]
    fn fluid_velocity_is_continuous_across_impulses() {
        let mut a = Axis::default();
        let dt = 1.0 / 240.0;
        a.push(120.0);
        for _ in 0..10 {
            a.step(dt, Model::Fluid, 0.4, 0.0);
        }
        let before = a.velocity();
        a.push(120.0);
        a.step(dt, Model::Fluid, 0.4, 0.0);
        let after = a.velocity();
        // Velocity changes by a bounded amount per frame instead of jumping by Δ/τ.
        assert!((after - before).abs() < 0.15 * 120.0 / 0.4 * 4.744, "{before} -> {after}");
    }

    #[test]
    fn huge_frame_gap_does_not_explode() {
        for model in [Model::Inertia, Model::Fluid] {
            let mut a = Axis::default();
            a.push(120.0);
            let out = a.step(2.0, model, 0.3, 0.0);
            assert_eq!(out, 120.0);
            assert!(a.is_idle());
        }
    }
}
