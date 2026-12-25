/// Easing curves supported by the allocation-free transition type.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Easing {
    #[default]
    Linear,
    EaseOutCubic,
    EaseInOutCubic,
    EaseOutBack,
}

/// A time-based scalar transition. It stores no clock or task; the UI context supplies time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    from: f32,
    to: f32,
    started_at: f32,
    duration: f32,
    easing: Easing,
}

impl Transition {
    pub const fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            started_at: 0.0,
            duration: 0.0,
            easing: Easing::Linear,
        }
    }
    pub fn set_target(&mut self, target: f32, now: f32, duration: f32, easing: Easing) {
        let current = self.value(now);
        self.from = current;
        self.to = target;
        self.started_at = now;
        self.duration = if duration.is_finite() {
            duration.max(0.0)
        } else {
            0.0
        };
        self.easing = easing;
    }
    pub fn value(self, now: f32) -> f32 {
        if self.duration <= 0.0 {
            return self.to;
        }
        let t = ((now - self.started_at) / self.duration).clamp(0.0, 1.0);
        let t = match self.easing {
            Easing::Linear => t,
            Easing::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            Easing::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t.powi(3)
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Easing::EaseOutBack => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
        };
        self.from + (self.to - self.from) * t
    }
    pub fn target(self) -> f32 {
        self.to
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transition_is_deterministic_and_can_retarget_without_jumping() {
        let mut transition = Transition::new(0.0);
        transition.set_target(1.0, 0.0, 0.2, Easing::EaseOutCubic);
        let mid = transition.value(0.1);
        assert!(mid > 0.8 && mid < 1.0);
        transition.set_target(0.0, 0.1, 0.1, Easing::Linear);
        assert!((transition.value(0.1) - mid).abs() < f32::EPSILON);
        assert_eq!(transition.value(0.2), 0.0);
    }
}
