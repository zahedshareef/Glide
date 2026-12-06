//! Velocity-based wheel acceleration.
//!
//! The old engine multiplied each notch by a running *count* of fast notches (1×, 2×, … 7×),
//! which made the page lurch. Here the wheel's speed (notches per second) is tracked with an
//! exponential moving average and mapped through a smoothstep, so acceleration ramps in
//! gradually, never steps, and resets the instant you pause or change direction.

/// A pause longer than this ends a "spin" and resets acceleration.
const RESET_GAP_SECS: f64 = 0.35;
/// Smoothing for the speed estimate (0 = frozen, 1 = no smoothing).
const EWMA_ALPHA: f64 = 0.5;

#[derive(Clone, Copy, Debug)]
pub struct AccelCurve {
    /// Peak multiplier. 1.0 disables acceleration.
    pub max: f64,
    /// Wheel speed (notches/s) where acceleration begins.
    pub start: f64,
    /// Wheel speed (notches/s) where the peak multiplier is reached.
    pub full: f64,
}

impl AccelCurve {
    pub fn multiplier(&self, rate: f64) -> f64 {
        if self.max <= 1.0 {
            return 1.0;
        }
        let span = (self.full - self.start).max(1e-6);
        let x = ((rate - self.start) / span).clamp(0.0, 1.0);
        let s = x * x * (3.0 - 2.0 * x);
        1.0 + (self.max - 1.0) * s
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Accelerator {
    last_time: Option<f64>,
    last_dir: f64,
    rate: f64,
}

impl Accelerator {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Current smoothed wheel speed, in notches per second.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Record one wheel event of `notches` (may be fractional for hi-res wheels) at time `t`
    /// seconds and return the multiplier to apply to it.
    pub fn on_event(&mut self, t: f64, notches: f64, curve: &AccelCurve) -> f64 {
        let dir = notches.signum();
        match self.last_time {
            Some(last) if t - last <= RESET_GAP_SECS && dir == self.last_dir => {
                let dt = (t - last).max(0.004);
                let inst = notches.abs() / dt;
                self.rate = if self.rate == 0.0 {
                    inst
                } else {
                    self.rate + EWMA_ALPHA * (inst - self.rate)
                };
            }
            _ => self.rate = 0.0,
        }
        self.last_time = Some(t);
        self.last_dir = dir;
        curve.multiplier(self.rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURVE: AccelCurve = AccelCurve { max: 4.0, start: 8.0, full: 40.0 };

    #[test]
    fn slow_scrolling_is_never_accelerated() {
        let mut a = Accelerator::default();
        for i in 0..20 {
            assert_eq!(a.on_event(i as f64 * 0.2, 1.0, &CURVE), 1.0);
        }
    }

    #[test]
    fn fast_spin_ramps_up_monotonically_and_caps() {
        let mut a = Accelerator::default();
        let mut prev = 0.0;
        for i in 0..40 {
            let m = a.on_event(i as f64 * 0.01, 1.0, &CURVE);
            assert!(m >= prev - 1e-9 && m <= CURVE.max + 1e-9);
            prev = m;
        }
        assert!((prev - CURVE.max).abs() < 1e-6);
    }

    #[test]
    fn pause_or_reversal_resets() {
        let mut a = Accelerator::default();
        for i in 0..20 {
            a.on_event(i as f64 * 0.01, 1.0, &CURVE);
        }
        assert_eq!(a.on_event(0.19 + 0.5, 1.0, &CURVE), 1.0);
        for i in 0..20 {
            a.on_event(1.0 + i as f64 * 0.01, 1.0, &CURVE);
        }
        assert_eq!(a.on_event(1.2, -1.0, &CURVE), 1.0);
    }

    #[test]
    fn hi_res_wheels_are_measured_in_notches_not_events() {
        // 8 events of 1/8 notch every 10 ms = 12.5 notches/s, same as a normal wheel at 80 ms.
        let mut hires = Accelerator::default();
        let mut normal = Accelerator::default();
        let (mut mh, mut mn) = (1.0, 1.0);
        for i in 0..64 {
            mh = hires.on_event(i as f64 * 0.01, 0.125, &CURVE);
        }
        for i in 0..8 {
            mn = normal.on_event(i as f64 * 0.08, 1.0, &CURVE);
        }
        assert!((mh - mn).abs() < 0.05, "{mh} vs {mn}");
    }

    #[test]
    fn disabled_curve_is_identity() {
        let off = AccelCurve { max: 1.0, ..CURVE };
        assert_eq!(off.multiplier(1000.0), 1.0);
    }
}
