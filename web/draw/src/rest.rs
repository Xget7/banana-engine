//! Require a stable view before asking for native resolution. Compare to
//! the start of the interval so a slow pan cannot accumulate unnoticed.
#[derive(Default)]
pub(crate) struct Rest {
    anchor: Option<Pose>,
    since: f32,
}

struct Pose {
    position: [f32; 3],
    rotation: [f32; 9],
    fov: f32,
}

impl Rest {
    pub(crate) fn settled(
        &mut self,
        time: f32,
        position: [f32; 3],
        rotation: [f32; 9],
        fov: f32,
    ) -> bool {
        let stable = self.anchor.as_ref().is_some_and(|a| {
            time >= self.since
                && (fov - a.fov).abs() < 0.04
                && a.position
                    .iter()
                    .zip(position)
                    .all(|(x, y)| (x - y).abs() < 0.03)
                && a.rotation
                    .iter()
                    .zip(rotation)
                    .all(|(x, y)| (x - y).abs() < 0.0007)
        });
        if !stable {
            self.anchor = Some(Pose {
                position,
                rotation,
                fov,
            });
            self.since = time;
        }
        stable && time - self.since >= 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_turn_zoom_and_clock_reset() {
        let mut state = Rest::default();
        let mut sample = |time, angle, fov| state.settled(time, [0.; 3], [angle; 9], fov);
        assert!(!sample(0., 0., 70.));
        assert!(!sample(0.49, 0., 70.));
        assert!(sample(0.5, 0.0001, 70.));
        assert!(!sample(0.51, 0.01, 70.));
        assert!(sample(1.1, 0.01, 70.));
        assert!(!sample(1.2, 0.01, 69.));
        assert!(sample(1.8, 0.01, 69.));
        assert!(!sample(0., 0.01, 69.));
    }

    #[test]
    fn slow_motion_resets_the_anchor() {
        let mut state = Rest::default();
        for i in 0..100 {
            assert!(!state.settled(i as f32 / 60., [i as f32 * 0.004, 0., 0.], [0.; 9], 70.));
        }
        assert!(state.settled(2.5, [0.396, 0., 0.], [0.; 9], 70.));
        assert!(!state.settled(2.51, [1., 0., 0.], [0.; 9], 70.));
    }
}
