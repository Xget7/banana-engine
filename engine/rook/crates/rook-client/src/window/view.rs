use winit::dpi::PhysicalPosition;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct View {
    pub(crate) pixels: (u32, u32),
    pub(crate) scale: f64,
}

impl View {
    pub(crate) fn gui(self) -> (u32, u32) {
        let across = |pixels: u32| (f64::from(pixels) / self.scale).round().max(1.0) as u32;
        (across(self.pixels.0), across(self.pixels.1))
    }

    pub(crate) fn mouse(self, at: PhysicalPosition<f64>) -> (f32, f32) {
        ((at.x / self.scale) as f32, (at.y / self.scale) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dense_display_keeps_the_gui_and_the_pointer_in_logical_pixels() {
        for (scale, pixels, gui, at, mouse) in [
            (1.0, (1280, 720), (1280, 720), (640.0, 90.0), (640.0, 90.0)),
            (
                1.5,
                (1920, 1080),
                (1280, 720),
                (960.0, 135.0),
                (640.0, 90.0),
            ),
            (1.5, (1921, 1), (1281, 1), (3.0, 0.0), (2.0, 0.0)),
            (
                2.0,
                (2560, 1440),
                (1280, 720),
                (1281.0, 180.0),
                (640.5, 90.0),
            ),
        ] {
            let view = View { pixels, scale };
            assert_eq!(view.gui(), gui, "{scale}");
            let at = PhysicalPosition::new(at.0, at.1);
            assert_eq!(view.mouse(at), mouse, "{scale}");
        }
    }
}
