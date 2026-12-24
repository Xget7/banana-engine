#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub start: f64,
    pub end: f64,
    pub loop_start: f64,
    pub loop_end: f64,
}

impl Region {
    pub fn whole(length: f64) -> Self {
        Self {
            start: 0.0,
            end: length,
            loop_start: 0.0,
            loop_end: length,
        }
    }

    pub fn new(length: f64, playback: (f64, f64), looped: (f64, f64)) -> Self {
        let mut region = Self::whole(length);
        if playback.0 != playback.1 {
            region.start = playback.0.max(0.0).min(length);
            region.end = playback.1.min(length).max(region.start);
        }
        region.loop_start = region.start;
        region.loop_end = region.end;
        if looped.0 != looped.1 {
            let start = looped.0.max(region.start);
            let end = looped.1.min(region.end);
            if start < end {
                region.loop_start = start;
                region.loop_end = end;
            }
        }
        region
    }

    pub fn scaled(self, factor: f64) -> Self {
        Self {
            start: self.start * factor,
            end: self.end * factor,
            loop_start: self.loop_start * factor,
            loop_end: self.loop_end * factor,
        }
    }

    pub fn boundary(&self, position: f64, looped: bool) -> f64 {
        if looped && position < self.loop_end {
            self.loop_end
        } else {
            self.end
        }
    }

    pub fn wrap(&self, position: f64, boundary: f64) -> Option<f64> {
        let length = self.loop_end - self.loop_start;
        (length > 0.0).then(|| self.loop_start + (position - boundary) % length)
    }
}

#[cfg(test)]
mod tests {
    use super::Region;

    fn parts(r: Region) -> [f64; 4] {
        [r.start, r.end, r.loop_start, r.loop_end]
    }

    #[test]
    fn ranges_clamp_to_the_sound_and_the_loop_to_the_playback() {
        let cases = [
            ((0.0, 0.0), (0.0, 0.0), [0.0, 10.0, 0.0, 10.0]),
            ((2.0, 8.0), (0.0, 0.0), [2.0, 8.0, 2.0, 8.0]),
            ((-1.0, 60.0), (3.0, 4.0), [0.0, 10.0, 3.0, 4.0]),
            ((2.0, 8.0), (1.0, 9.0), [2.0, 8.0, 2.0, 8.0]),
            ((2.0, 8.0), (5.0, 5.0), [2.0, 8.0, 2.0, 8.0]),
            ((2.0, 8.0), (9.0, 9.5), [2.0, 8.0, 2.0, 8.0]),
            ((5.0, 5.0), (3.0, 4.0), [0.0, 10.0, 3.0, 4.0]),
            ((20.0, 30.0), (0.0, 1.0), [10.0, 10.0, 10.0, 10.0]),
        ];
        for (playback, looped, expected) in cases {
            assert_eq!(parts(Region::new(10.0, playback, looped)), expected);
        }
    }

    #[test]
    fn a_position_past_the_loop_runs_to_the_end_before_wrapping() {
        let region = Region::new(10.0, (2.0, 8.0), (3.0, 5.0));
        assert_eq!(region.boundary(4.0, true), 5.0);
        assert_eq!(region.boundary(4.0, false), 8.0);
        assert_eq!(region.boundary(6.0, true), 8.0);
        assert_eq!(region.wrap(5.5, 5.0), Some(3.5));
        assert_eq!(region.wrap(10.5, 8.0), Some(3.5));
        assert_eq!(Region::whole(0.0).wrap(1.0, 0.0), None);
    }
}
