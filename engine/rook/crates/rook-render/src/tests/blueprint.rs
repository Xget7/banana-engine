use super::*;
use crate::blueprint::{BlueprintLook, Budget, Edge, Geometry};

const SIZE: u32 = 128;
const WHOLE: BlueprintLook = BlueprintLook {
    lines: 1.0,
    faces: 1.0,
    opacity: 1.0,
};

fn solid(shape: PartShape) -> PartInstance {
    let mut solid = part(shape, 0.0, [0.5; 3], 0.0);
    solid.size = Vec3::splat(4.0);
    solid.rotation = Mat3::from_rotation_y(0.4) * Mat3::from_rotation_x(0.3);
    solid
}

fn edges(parts: &[PartInstance]) -> Vec<Edge> {
    Geometry::of(parts, &FxHashMap::default()).edges
}

fn creases(shape: PartShape) -> usize {
    edges(&[solid(shape)])
        .iter()
        .filter(|edge| edge.crease > 0.0)
        .count()
}

#[test]
fn flat_shapes_keep_only_their_true_edges() {
    assert_eq!(edges(&[solid(PartShape::Block)]).len(), 12);
    assert_eq!(edges(&[solid(PartShape::Wedge)]).len(), 9);
    assert_eq!(edges(&[solid(PartShape::CornerWedge)]).len(), 8);
}

#[test]
fn round_shapes_have_rings_and_no_facets() {
    assert_eq!(creases(PartShape::Ball), 0);
    let rings = edges(&[solid(PartShape::Cylinder)]);
    let sides = rings.iter().filter(|edge| edge.crease == 0.0).count();
    assert_eq!(rings.len(), sides * 3);
}

#[test]
fn detail_past_the_budget_is_drawn_as_boxes() {
    let budget = Budget {
        corners: usize::MAX,
        edges: 0,
    };
    let balls = [solid(PartShape::Ball), solid(PartShape::Ball)];
    let drawn = Geometry::within(budget, &balls, &FxHashMap::default());
    assert_eq!(drawn.edges.len(), 24);
}

#[test]
fn a_blueprint_colors_the_world_and_leaves_with_its_key() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let scene = Scene {
        lighting: Lighting {
            ambient: [1.0; 3],
            ..Lighting::default()
        },
        ..Scene::default()
    };
    r.set_scene(&scene);
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO);
    let shot = |r: &mut Renderer| r.render_to_image(SIZE, SIZE, &camera).unwrap();
    let bare = shot(&mut r);
    r.set_blueprint(1, &[solid(PartShape::Block)], &FxHashMap::default(), WHOLE);
    assert!(r.blueprints_changed());
    let drawn = shot(&mut r);
    assert!(!r.blueprints_changed());
    let changed = bare
        .as_chunks::<4>()
        .0
        .iter()
        .zip(drawn.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    assert!((1500..8000).contains(&changed), "{changed} pixels");
    r.look_blueprint(
        1,
        BlueprintLook {
            opacity: 0.0,
            ..WHOLE
        },
    );
    assert_eq!(shot(&mut r), bare);
    r.look_blueprint(1, WHOLE);
    assert_eq!(shot(&mut r), drawn);
    r.remove_blueprint(1);
    assert_eq!(shot(&mut r), bare);
}

#[test]
fn a_real_thing_in_front_covers_the_blueprint() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut wall = part(PartShape::Block, 0.0, [1.0; 3], 0.0);
    wall.size = Vec3::new(40.0, 40.0, 1.0);
    wall.position.z = 5.0;
    let scene = Scene {
        parts: vec![wall],
        ..Scene::default()
    };
    r.set_scene(&scene);
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 12.0), Vec3::ZERO);
    let bare = r.render_to_image(SIZE, SIZE, &camera).unwrap();
    r.set_blueprint(1, &[solid(PartShape::Block)], &FxHashMap::default(), WHOLE);
    assert_eq!(r.render_to_image(SIZE, SIZE, &camera).unwrap(), bare);
}
