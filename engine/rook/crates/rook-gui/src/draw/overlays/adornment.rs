use glam::Vec2;
use rook_types::{GuiQuad, WorldCanvas, font_from_enum};

use crate::draw::Text;
use crate::layout::Placed;
use crate::text::{self, Carets, Case, Source, Style};

fn box_size(size: f32) -> Vec2 {
    Vec2::new(4096.0, (size * 1.25).ceil())
}

pub(crate) fn canvas(
    content: &str,
    size: f32,
    color: [f32; 3],
    transparency: f32,
    text: &mut Text<'_>,
) -> WorldCanvas {
    let source = Source {
        text: content.to_string(),
        rich: false,
        style: Style {
            font: font_from_enum("SourceSans").unwrap_or_default(),
            size,
            color,
            transparency,
            underline: false,
            strike: false,
            stroke: None,
            mark: None,
            case: Case::AsWritten,
        },
        wrapped: false,
        scaled: false,
        size_limits: None,
        align: Vec2::new(0.0, 0.5),
        line_height: 1.0,
        visible: None,
        carets: Carets::None,
    };
    let local = box_size(size);
    let block = text::lay_out(text.fonts, &source, local, None);
    let placed = Placed {
        center: local * 0.5,
        local,
        scale: 1.0,
        rotation: 0.0,
    };
    let mut quads = Vec::new();
    crate::draw::objects::text::emit(
        &block,
        (placed, GuiQuad::NO_CLIP),
        true,
        None,
        text,
        &mut quads,
    );
    WorldCanvas {
        quads,
        size: Vec2::new(block.bounds.x.max(1.0).ceil(), local.y),
        light_influence: 0.0,
        brightness: 1.0,
        always_on_top: false,
        max_distance: f32::INFINITY,
        untoned: false,
    }
}
