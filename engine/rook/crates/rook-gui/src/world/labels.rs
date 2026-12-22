use std::sync::Arc;

use super::*;
use crate::draw;
use rook_types::WorldCanvas;

impl Gui {
    pub fn label_canvas(
        &mut self,
        text: &str,
        size: f32,
        color: [f32; 3],
        transparency: f32,
    ) -> Arc<WorldCanvas> {
        let mut drawing = draw::Text {
            fonts: &mut self.fonts,
            glyphs: &mut self.glyphs,
            density: self.density.drawn(),
        };
        Arc::new(draw::overlays::adornment::canvas(
            text,
            size,
            color,
            transparency,
            &mut drawing,
        ))
    }

    pub fn world_canvases(&self) -> Vec<Arc<WorldCanvas>> {
        (self.world_drawn.iter())
            .map(|h| self.canvases[&h.gui].clone())
            .chain(self.tags_drawn.iter().cloned())
            .collect()
    }
}
