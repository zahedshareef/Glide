//! Turns fractional per-frame motion into integer wheel deltas without losing a single unit.

use serde::{Deserialize, Serialize};

/// How finely motion is sliced into wheel messages.
///
/// Modern apps (browsers, Office, VS Code, anything on WPF/WinUI/Qt) honour any delta.
/// Some legacy Win32 apps compute `delta / 120` with integer division and silently drop
/// smaller messages — for those, a per-app `Notch` override keeps them scrolling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Granularity {
    /// 1 unit. Smoothest possible output.
    #[default]
    Precise,
    /// 30 units (quarter notch). For apps that round small deltas away.
    Coarse,
    /// 120 units. Full native notches, only the timing is smoothed.
    Notch,
}

impl Granularity {
    pub fn units(self) -> f64 {
        match self {
            Granularity::Precise => 1.0,
            Granularity::Coarse => 30.0,
            Granularity::Notch => 120.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Quantizer {
    carry: f64,
}

impl Quantizer {
    pub fn carry(&self) -> f64 {
        self.carry
    }

    /// Add `x` units of motion; return the whole multiple of `g` that is ready to emit.
    pub fn push(&mut self, x: f64, g: Granularity) -> i32 {
        let g = g.units();
        self.carry += x;
        let q = (self.carry / g).trunc() * g;
        self.carry -= q;
        q as i32
    }

    /// The axis has settled: emit whatever rounds to a step and clear the carry.
    pub fn flush(&mut self, g: Granularity) -> i32 {
        let g = g.units();
        let q = (self.carry / g).round() * g;
        self.carry = 0.0;
        q as i32
    }

    pub fn reset(&mut self) {
        self.carry = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precise_loses_nothing() {
        let mut q = Quantizer::default();
        let mut sum = 0;
        for _ in 0..1000 {
            sum += q.push(0.37, Granularity::Precise);
        }
        sum += q.flush(Granularity::Precise);
        assert_eq!(sum, 370);
    }

    #[test]
    fn notch_only_emits_multiples_of_120() {
        let mut q = Quantizer::default();
        for _ in 0..100 {
            let out = q.push(7.3, Granularity::Notch);
            assert_eq!(out % 120, 0);
        }
    }

    #[test]
    fn negative_motion_is_symmetric() {
        let mut q = Quantizer::default();
        let mut sum = 0;
        for _ in 0..240 {
            sum += q.push(-0.5, Granularity::Precise);
        }
        assert_eq!(sum + q.flush(Granularity::Precise), -120);
    }
}
