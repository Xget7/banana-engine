//! The render scale that keeps the GPU's frames within the frame's time
//! ([`Renderer::adapt_render_scale`]): the scene drawn smaller while the
//! GPU takes too long over each frame, and back up once a larger scene
//! would fit with room to spare. The scale moves in quarter-octave steps
//! of the scene's pixels' width, so each step changes the pixels drawn by
//! about a third, and quickly down but slowly up, so a scale isn't left
//! for one that would have to be left again.

use std::f32::consts::FRAC_1_SQRT_2;

use super::*;

/// The scales stepped between, largest first: 2^(-k/4) of the target's
/// width and height, down to half (a quarter of its pixels).
const STEPS: [f32; 5] = [1.0, 0.840_896_4, FRAC_1_SQRT_2, 0.594_603_6, 0.5];

/// Frames judged together: about half a second.
const WINDOW: usize = 30;

/// A step down when the GPU's median frame in a window takes more than
/// this share of the frame's time (the rest is the browser's, and
/// headroom).
const OVER: f32 = 0.85;

/// A step up when the median frame scaled to the next step's pixels
/// would take less than this share, in each of `CALM_WINDOWS` windows in
/// a row.
const ROOM: f32 = 0.65;
const CALM_WINDOWS: u8 = 4;

// A large scene has fixed geometry and shadow costs. After two seconds
// below 80% of budget, try the next scale directly. Rate-limit retries
// at each boundary to avoid cycling when the larger image is too slow.
const PROBE_ROOM: f32 = 0.80;
const PROBE_OVER: f32 = 0.92;
const RETRY_WINDOWS: u8 = 60;

/// A frame longer than this isn't the GPU's pace (a tab in the
/// background, a stall) and is left out.
const LONGEST_MS: f32 = 250.0;

#[derive(Debug)]
pub(crate) struct Governor {
    step: usize,
    /// The frame's time, in milliseconds.
    budget: f32,
    window: Vec<f32>,
    /// Windows in a row with room for the next step up.
    calm: u8,
    probe: bool,
    retry: [u8; STEPS.len()],
    /// The last window's median GPU frame.
    median: Option<f32>,
}

impl Governor {
    /// A governor keeping frames within `budget` milliseconds of the
    /// GPU's time, starting at a whole scale.
    pub(crate) fn new(budget: f32) -> Self {
        Self {
            step: 0,
            budget,
            window: Vec::with_capacity(WINDOW),
            calm: 0,
            probe: false,
            retry: [0; STEPS.len()],
            median: None,
        }
    }

    /// A frame that took the GPU `ms` milliseconds.
    pub(crate) fn sample(&mut self, ms: f32) {
        if !(ms > 0.0 && ms < LONGEST_MS) {
            return;
        }
        self.window.push(ms);
        if self.window.len() < WINDOW {
            return;
        }
        self.window.sort_by(f32::total_cmp);
        let median = self.window[WINDOW / 2];
        self.window.clear();
        let previous = self.median.replace(median);
        if self.probe {
            for remaining in &mut self.retry {
                *remaining = remaining.saturating_sub(1);
            }
        }
        // Fixed costs can take most of a frame even at half resolution.
        // Drop immediately on a missed budget, but require two consecutive
        // busy windows for a preemptive reduction in interactive worlds.
        let overloaded = if self.probe {
            median > self.budget
                || (median > PROBE_OVER * self.budget
                    && previous.is_some_and(|ms| ms > PROBE_OVER * self.budget))
        } else {
            median > OVER * self.budget
        };
        if overloaded {
            self.step = (self.step + 1).min(STEPS.len() - 1);
            self.calm = 0;
            return;
        }
        let Some(up) = self.step.checked_sub(1) else {
            return;
        };
        let pixels = (STEPS[up] / STEPS[self.step]).powi(2);
        let fits = median * pixels < ROOM * self.budget;
        let try_larger = self.probe && self.retry[up] == 0 && median < PROBE_ROOM * self.budget;
        if fits || try_larger {
            self.calm += 1;
            if self.calm == CALM_WINDOWS {
                if !fits {
                    self.retry[up] = RETRY_WINDOWS;
                }
                self.step = up;
                self.calm = 0;
            }
        } else {
            self.calm = 0;
        }
    }

    pub(crate) fn scale(&self) -> f32 {
        STEPS[self.step]
    }

    /// The last half second's median GPU frame, in milliseconds.
    pub(crate) fn median(&self) -> Option<f32> {
        self.median
    }
}

impl Renderer {
    /// Measure how long the GPU takes over each frame from now on, and
    /// set the render scale ([`Renderer::set_render_scale`]) from the
    /// frames measured since the last call so the GPU's frames fit within
    /// `budget` (the frame's time): call it once a frame, before
    /// [`Renderer::render`]. Frames are measured without waiting for the
    /// GPU, so they count some frames late. Where the adapter has no
    /// timestamps nothing is measured, and the scale stays whole.
    pub fn adapt_render_scale(&mut self, budget: std::time::Duration) {
        let budget = budget.as_secs_f32() * 1000.0;
        if self.scale_governor.is_none() {
            self.frame_clock = FrameClock::new(&self.device, &self.queue);
        }
        #[cfg(feature = "web-detail")]
        let probe = self.distance_detail();
        let governor = self
            .scale_governor
            .get_or_insert_with(|| Governor::new(budget));
        governor.budget = budget;
        #[cfg(feature = "web-detail")]
        if governor.probe != probe {
            governor.probe = probe;
            governor.calm = 0;
            governor.retry.fill(0);
        }
        if let Some(clock) = &mut self.frame_clock {
            for ms in clock.finished(&self.device, &self.queue) {
                governor.sample(ms);
            }
        }
        let scale = governor.scale();
        self.set_render_scale(scale);
    }

    /// The GPU's median frame over the last half second measured, in
    /// milliseconds ([`Renderer::adapt_render_scale`]).
    pub fn gpu_frame_ms(&self) -> Option<f32> {
        self.scale_governor.as_ref()?.median()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUDGET: f32 = 1000.0 / 60.0;

    fn run(g: &mut Governor, ms: f32, windows: usize) {
        for _ in 0..windows * WINDOW {
            g.sample(ms);
        }
    }

    #[test]
    fn steps_down_a_window_after_frames_run_long() {
        let mut g = Governor::new(BUDGET);
        run(&mut g, 12.0, 4);
        assert_eq!(g.scale(), 1.0);
        for _ in 0..WINDOW - 1 {
            g.sample(20.0);
        }
        assert_eq!(g.scale(), 1.0);
        g.sample(20.0);
        assert_eq!(g.scale(), STEPS[1]);
        run(&mut g, 20.0, 10);
        assert_eq!(g.scale(), 0.5, "never below half");
        assert_eq!(g.median(), Some(20.0));
    }

    #[test]
    fn steps_up_only_after_two_seconds_with_room() {
        let mut g = Governor::new(BUDGET);
        run(&mut g, 20.0, 2);
        assert_eq!(g.scale(), STEPS[2]);
        // 7 ms at STEPS[2] is 9.9 at STEPS[1], within 65% of the frame.
        run(&mut g, 7.0, CALM_WINDOWS as usize - 1);
        assert_eq!(g.scale(), STEPS[2]);
        run(&mut g, 7.0, 1);
        assert_eq!(g.scale(), STEPS[1]);
        // 9 ms at STEPS[1] would be 12.7 at a whole scale: no room.
        run(&mut g, 9.0, 20);
        assert_eq!(g.scale(), STEPS[1]);
    }

    #[test]
    fn a_window_without_room_starts_the_wait_again() {
        let mut g = Governor::new(BUDGET);
        run(&mut g, 20.0, 1);
        run(&mut g, 6.0, CALM_WINDOWS as usize - 1);
        run(&mut g, 12.0, 1);
        run(&mut g, 6.0, CALM_WINDOWS as usize - 1);
        assert_eq!(g.scale(), STEPS[1]);
        run(&mut g, 6.0, 1);
        assert_eq!(g.scale(), 1.0);
    }

    #[test]
    fn probes_recover_fixed_cost_views_without_oscillating() {
        let mut g = Governor::new(BUDGET);
        g.probe = true;
        run(&mut g, 20., 3);
        run(&mut g, 12., CALM_WINDOWS as usize - 1);
        assert_eq!(g.scale(), STEPS[3]);
        run(&mut g, 12., 1);
        assert_eq!(g.scale(), STEPS[2]);
        run(&mut g, 14., 10);
        assert_eq!(g.scale(), STEPS[2]);
        run(&mut g, 16., 1);
        assert_eq!(g.scale(), STEPS[2]);
        run(&mut g, 16., 1);
        assert_eq!(g.scale(), STEPS[3]);
        run(&mut g, 12., 20);
        assert_eq!(
            g.scale(),
            STEPS[3],
            "do not immediately retry the failed step"
        );
        run(&mut g, 5., CALM_WINDOWS as usize);
        assert_eq!(
            g.scale(),
            STEPS[2],
            "a cheaper view can still recover immediately"
        );
    }

    #[test]
    fn spikes_and_stalls_move_nothing() {
        let mut g = Governor::new(BUDGET);
        for i in 0..WINDOW * 8 {
            // One frame in five far over, the rest well within.
            g.sample(if i % 5 == 0 { 40.0 } else { 9.0 });
            g.sample(f32::NAN);
            g.sample(0.0);
            g.sample(5000.0);
        }
        assert_eq!(g.scale(), 1.0);
    }
}
