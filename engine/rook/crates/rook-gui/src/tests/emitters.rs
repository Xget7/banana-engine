use rook_types::{
    Color3, ColorSequence, ColorSequenceKeypoint, Content, GuiQuad, NumberRange, NumberSequence,
    NumberSequenceKeypoint, Paint, Value,
};

use super::*;

fn sequence(points: &[(f32, f32)]) -> Value {
    Value::NumberSequence(NumberSequence {
        keypoints: points
            .iter()
            .map(|&(time, value)| NumberSequenceKeypoint::new(time, value, 0.0))
            .collect(),
    })
}

fn emitter(dom: &mut Dom, parent: InstanceId, props: &[(&str, Value)]) -> InstanceId {
    let mut all: Vec<(&str, Value)> = vec![
        ("TextureContent", Value::Content(Content::from_uri(""))),
        ("Lifetime", Value::NumberRange(NumberRange::new(1.0, 1.0))),
        ("Speed", Value::NumberRange(NumberRange::new(0.0, 0.0))),
        ("Size", sequence(&[(0.0, 5.0), (1.0, 5.0)])),
        ("Transparency", sequence(&[(0.0, 0.0), (1.0, 0.0)])),
        ("SpreadAngle", Value::Float32(0.0)),
        ("EmissionSpread", v2(0.0, 0.0)),
    ];
    all.extend_from_slice(props);
    child(dom, "ParticleEmitter2D", parent, &all)
}

fn fixture(props: &[(&str, Value)]) -> (Dom, Gui, InstanceId, InstanceId) {
    let (mut dom, player_gui) = client();
    let screen = child(&mut dom, "ScreenGui", player_gui, &[]);
    let frame = child(
        &mut dom,
        "Frame",
        screen,
        &[
            ("Size", udim2(0.0, 100, 0.0, 100)),
            ("Position", udim2(0.0, 10, 0.0, 20)),
            ("BorderSizePixel", Value::Int32(0)),
        ],
    );
    let emitter = emitter(&mut dom, frame, props);
    set_enum(&mut dom, emitter, "EmissionMode", "Point");
    let mut gui = Gui::default();
    gui.set_time(0.0);
    gui.sync(&mut dom);
    (dom, gui, frame, emitter)
}

fn particles(gui: &mut Gui, dom: &Dom) -> Vec<GuiQuad> {
    drawn(gui, dom).into_iter().skip(1).collect()
}

#[test]
fn emit_draws_the_parent_emitter_burst() {
    let (mut dom, mut gui, _, emitter) = fixture(&[]);
    assert!(particles(&mut gui, &dom).is_empty(), "nothing before Emit");
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(3))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    let background = drawn(&mut gui, &dom)[0].clone();
    let quads = particles(&mut gui, &dom);
    assert_eq!(quads.len(), 3);
    for q in &quads {
        assert_eq!(q.center, background.center);
        assert_eq!(q.size, Vec2::splat(10.0));
        assert!(matches!(q.paint, Paint::Solid));
        assert_eq!(q.color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(q.clip, background.clip);
    }
}

#[test]
fn particles_die_at_the_end_of_their_lifetime() {
    let (mut dom, mut gui, _, emitter) =
        fixture(&[("Lifetime", Value::NumberRange(NumberRange::new(0.5, 0.5)))]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(1))]);
    gui.set_time(0.2);
    gui.sync(&mut dom);
    assert_eq!(particles(&mut gui, &dom).len(), 1);
    gui.set_time(0.4);
    gui.sync(&mut dom);
    assert_eq!(particles(&mut gui, &dom).len(), 1);
    gui.set_time(0.6);
    gui.sync(&mut dom);
    assert!(
        particles(&mut gui, &dom).is_empty(),
        "gone past its lifetime"
    );
    let generation = gui.generation();
    gui.set_time(0.8);
    gui.sync(&mut dom);
    assert_eq!(gui.generation(), generation, "a dead emitter draws no more");
}

#[test]
fn clear_removes_what_was_emitted() {
    let (mut dom, mut gui, _, emitter) = fixture(&[]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(4))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    assert_eq!(particles(&mut gui, &dom).len(), 4);
    gui.note_emitter_calls([(emitter, EmitterCall::Clear)]);
    gui.sync(&mut dom);
    assert!(particles(&mut gui, &dom).is_empty());
}

#[test]
fn calls_apply_in_order() {
    let (mut dom, mut gui, _, emitter) = fixture(&[]);
    gui.note_emitter_calls([
        (emitter, EmitterCall::Emit(2)),
        (emitter, EmitterCall::Clear),
    ]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    assert!(particles(&mut gui, &dom).is_empty(), "Emit then Clear");
    gui.note_emitter_calls([
        (emitter, EmitterCall::Clear),
        (emitter, EmitterCall::Emit(2)),
    ]);
    gui.set_time(0.2);
    gui.sync(&mut dom);
    assert_eq!(particles(&mut gui, &dom).len(), 2, "Clear then Emit");
}

#[test]
fn a_destroyed_emitter_takes_its_particles() {
    let (mut dom, mut gui, _, emitter) = fixture(&[]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(2))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    assert_eq!(particles(&mut gui, &dom).len(), 2);
    dom.destroy(emitter).unwrap();
    gui.sync(&mut dom);
    assert!(particles(&mut gui, &dom).is_empty());
}

#[test]
fn emission_offset_moves_the_birth_place() {
    let (mut dom, mut gui, _, emitter) = fixture(&[("EmissionOffset", v2(1.0, 0.0))]);
    let background = drawn(&mut gui, &dom)[0].clone();
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(1))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    let quads = particles(&mut gui, &dom);
    assert_eq!(quads.len(), 1);
    assert_eq!(quads[0].center, background.center + Vec2::new(100.0, 0.0));
}

#[test]
fn speed_carries_particles_up_the_canvas() {
    let (mut dom, mut gui, _, emitter) =
        fixture(&[("Speed", Value::NumberRange(NumberRange::new(10.0, 10.0)))]);
    let background = drawn(&mut gui, &dom)[0].clone();
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(1))]);
    gui.set_time(0.5);
    gui.sync(&mut dom);
    let quads = particles(&mut gui, &dom);
    assert_eq!(quads.len(), 1);
    assert!(
        quads[0]
            .center
            .abs_diff_eq(background.center + Vec2::new(0.0, -5.0), 1e-3),
        "{:?}",
        quads[0].center
    );
}

#[test]
fn size_follows_the_particle_life() {
    let (mut dom, mut gui, _, emitter) = fixture(&[("Size", sequence(&[(0.0, 2.0), (1.0, 6.0)]))]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(1))]);
    gui.set_time(0.5);
    gui.sync(&mut dom);
    let quads = particles(&mut gui, &dom);
    assert_eq!(quads.len(), 1);
    assert_eq!(quads[0].size, Vec2::splat(8.0));
}

#[test]
fn color_and_transparency_follow_the_particle_life() {
    let (mut dom, mut gui, _, emitter) = fixture(&[
        ("Transparency", sequence(&[(0.0, 0.0), (1.0, 1.0)])),
        (
            "Color",
            Value::ColorSequence(ColorSequence {
                keypoints: vec![
                    ColorSequenceKeypoint::new(0.0, Color3::new(1.0, 0.0, 0.0).into()),
                    ColorSequenceKeypoint::new(1.0, Color3::new(0.0, 0.0, 1.0).into()),
                ],
            }),
        ),
    ]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(1))]);
    gui.set_time(0.5);
    gui.sync(&mut dom);
    let quads = particles(&mut gui, &dom);
    assert_eq!(quads.len(), 1);
    assert!(
        (quads[0].color[0] - 0.5).abs() < 1e-3,
        "{:?}",
        quads[0].color
    );
    assert!(
        (quads[0].color[2] - 0.5).abs() < 1e-3,
        "{:?}",
        quads[0].color
    );
    assert!(
        (quads[0].color[3] - 0.5).abs() < 1e-3,
        "{:?}",
        quads[0].color
    );
}

#[test]
fn locked_particles_follow_their_parent() {
    let (mut dom, mut gui, frame, emitter) = fixture(&[("LockedToParent", Value::Bool(true))]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(1))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    let before = particles(&mut gui, &dom)[0].center;
    set(&mut dom, frame, "Position", udim2(0.0, 30, 0.0, 50));
    gui.set_time(0.2);
    gui.sync(&mut dom);
    let quads = particles(&mut gui, &dom);
    assert_eq!(quads.len(), 1);
    assert!(
        quads[0]
            .center
            .abs_diff_eq(before + Vec2::new(20.0, 30.0), 1e-3),
        "{:?}",
        quads[0].center
    );
}

#[test]
fn negative_controls_draw_nothing() {
    let (mut dom, mut gui, frame, emitter) = fixture(&[]);
    gui.note_emitter_calls([(frame, EmitterCall::Emit(3))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    assert!(particles(&mut gui, &dom).is_empty(), "not a 2D emitter");
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(0))]);
    gui.sync(&mut dom);
    assert!(
        particles(&mut gui, &dom).is_empty(),
        "no particles asked for"
    );

    let (mut dom, mut gui, _, emitter) =
        fixture(&[("Lifetime", Value::NumberRange(NumberRange::new(0.0, 0.0)))]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(3))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    assert!(
        particles(&mut gui, &dom).is_empty(),
        "a lifetime of 0 emits nothing"
    );
}

#[test]
fn a_missing_texture_draws_nothing() {
    let (mut dom, mut gui, _, emitter) = fixture(&[(
        "TextureContent",
        Value::Content(Content::from_uri("rbxassetid://1")),
    )]);
    gui.note_emitter_calls([(emitter, EmitterCall::Emit(2))]);
    gui.set_time(0.1);
    gui.sync(&mut dom);
    assert!(particles(&mut gui, &dom).is_empty());
}
