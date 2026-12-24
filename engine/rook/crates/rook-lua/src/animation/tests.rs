use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::blend::{Contribution, blend};
use super::clip::{Clip, Turned};
use super::easing::{Direction, Style, ease};
use super::track::{Event, ParameterKey, Track};
use super::*;

fn add(dom: &mut Dom, parent: Option<InstanceId>, class: &str, name: &str) -> InstanceId {
    let id = dom.create_by_name(class).unwrap();
    dom.set_name(id, name.into()).unwrap();
    if let Some(p) = parent {
        dom.set_parent(id, Some(p)).unwrap();
    }
    id
}

fn set(dom: &mut Dom, id: InstanceId, name: &str, value: Value) {
    dom.set_property_by_name(id, name, value).unwrap();
}

fn at(x: f32) -> CFrame {
    CFrame::from_position(glam::Vec3::new(x, 0.0, 0.0))
}

fn x(cf: CFrame) -> f32 {
    cf.position.x
}

fn enum_value(dom: &Dom, enum_name: &str, item: &str) -> u32 {
    let e = dom.database().enum_by_name(enum_name).unwrap();
    e.item_value(item).unwrap()
}

/// A keyframe at `time` posing `LowerTorso` (held to `HumanoidRootPart`)
/// at `x` studs, eased as `style`.
fn keyframe(
    dom: &mut Dom,
    sequence: InstanceId,
    name: &str,
    time: f32,
    x: f32,
    style: &str,
) -> InstanceId {
    let k = add(dom, Some(sequence), "Keyframe", name);
    set(dom, k, "Time", Value::Float32(time));
    let root = add(dom, Some(k), "Pose", "HumanoidRootPart");
    let pose = add(dom, Some(root), "Pose", "LowerTorso");
    set(dom, pose, "CFrame", Value::CFrame(at(x)));
    let style = enum_value(dom, "PoseEasingStyle", style);
    set(dom, pose, "EasingStyle", Value::Enum(style));
    k
}

/// A sequence moving LowerTorso from 0 at 0 s to 10 at 1 s, linearly.
fn ramp(dom: &mut Dom, looped: bool) -> InstanceId {
    let s = add(dom, None, "KeyframeSequence", "Ramp");
    set(dom, s, "Loop", Value::Bool(looped));
    keyframe(dom, s, "Keyframe", 0.0, 0.0, "Linear");
    keyframe(dom, s, "Keyframe", 1.0, 10.0, "Linear");
    s
}

#[test]
fn a_clip_poses_the_joint_between_a_pose_and_its_parent_pose() {
    let mut dom = Dom::new();
    let s = ramp(&mut dom, true);
    let clip = Clip::read(&dom, s);
    assert_eq!(clip.curves.len(), 1);
    assert_eq!(clip.curves[0].part0, "HumanoidRootPart");
    assert_eq!(clip.curves[0].part1, "LowerTorso");
    assert_eq!(clip.length, 1.0);
    assert!(clip.looped);
    assert_eq!(
        clip.priority,
        enum_value(&dom, "AnimationPriority", "Action")
    );
}

#[test]
fn a_clip_has_its_sequences_priority() {
    let mut dom = Dom::new();
    let s = ramp(&mut dom, false);
    let core = enum_value(&dom, "AnimationPriority", "Core");
    set(&mut dom, s, "Priority", Value::Enum(core));
    let clip = Clip::read(&dom, s);
    assert_eq!(clip.priority, CORE);
    assert!(!clip.looped);
}

#[test]
fn keyframes_out_of_order_are_ordered_by_time() {
    let mut dom = Dom::new();
    let s = add(&mut dom, None, "KeyframeSequence", "S");
    keyframe(&mut dom, s, "Keyframe", 2.0, 20.0, "Linear");
    keyframe(&mut dom, s, "Keyframe", 0.0, 0.0, "Linear");
    let clip = Clip::read(&dom, s);
    assert_eq!(clip.length, 2.0);
    assert_eq!(clip.curves[0].sample(1.0).position.x, 10.0);
}

#[test]
fn a_curve_holds_its_first_and_last_poses_outside_them() {
    let mut dom = Dom::new();
    let s = add(&mut dom, None, "KeyframeSequence", "S");
    keyframe(&mut dom, s, "Keyframe", 0.5, 4.0, "Linear");
    keyframe(&mut dom, s, "Keyframe", 1.0, 8.0, "Linear");
    let curve = &Clip::read(&dom, s).curves[0];
    assert_eq!(curve.sample(0.0).position.x, 4.0);
    assert_eq!(curve.sample(5.0).position.x, 8.0);
    assert_eq!(curve.sample(0.75).position.x, 6.0);
}

#[test]
fn constant_easing_holds_the_pose_until_the_next() {
    let mut dom = Dom::new();
    let s = add(&mut dom, None, "KeyframeSequence", "S");
    keyframe(&mut dom, s, "Keyframe", 0.0, 0.0, "Constant");
    keyframe(&mut dom, s, "Keyframe", 1.0, 10.0, "Linear");
    let curve = &Clip::read(&dom, s).curves[0];
    assert_eq!(curve.sample(0.99).position.x, 0.0);
    assert_eq!(curve.sample(1.0).position.x, 10.0);
}

#[test]
fn easing_curves_start_at_0_and_end_at_1() {
    for style in [
        Style::Linear,
        Style::Elastic,
        Style::Cubic,
        Style::Bounce,
        Style::CubicV2,
    ] {
        for direction in [Direction::In, Direction::Out, Direction::InOut] {
            assert!(
                ease(style, direction, 0.0).abs() < 1e-9,
                "{style:?} {direction:?}"
            );
            assert!(
                (ease(style, direction, 1.0) - 1.0).abs() < 1e-9,
                "{style:?} {direction:?}"
            );
        }
    }
}

#[test]
fn cubic_v2_in_starts_slowly_and_legacy_cubic_in_quickly() {
    assert!((ease(Style::CubicV2, Direction::In, 0.5) - 0.125).abs() < 1e-9);
    assert!((ease(Style::CubicV2, Direction::Out, 0.5) - 0.875).abs() < 1e-9);
    assert!((ease(Style::Cubic, Direction::In, 0.5) - 0.875).abs() < 1e-9);
    assert!((ease(Style::CubicV2, Direction::InOut, 0.25) - 0.0625).abs() < 1e-9);
}

#[test]
fn bounce_out_ends_on_a_rising_bounce() {
    assert!(ease(Style::Bounce, Direction::Out, 0.9) > 0.9);
    assert!(ease(Style::Bounce, Direction::In, 0.1) < 0.1);
}

fn track() -> Track {
    let mut dom = Dom::new();
    let a = add(&mut dom, None, "Animator", "Animator");
    let anim = add(&mut dom, None, "Animation", "Animation");
    Track::new(a, anim, String::new(), Some(ClipKey::Asset(1)))
}

fn clip(dom: &mut Dom, looped: bool) -> Clip {
    let s = ramp(dom, looped);
    Clip::read(dom, s)
}

#[test]
fn play_fades_the_weight_in_over_its_fade_time() {
    let clip = clip(&mut Dom::new(), true);
    let mut t = track();
    assert_eq!(t.weight_current(), 0.0);
    assert!(t.play(0.2, 1.0, 1.0));
    assert_eq!(t.weight_target(), 1.0);
    t.advance(0.1, Some(&clip));
    assert!((t.weight_current() - 0.5).abs() < 1e-9);
    t.advance(0.1, Some(&clip));
    assert_eq!(t.weight_current(), 1.0);
    assert!((t.time - 0.2).abs() < 1e-9);
}

#[test]
fn play_with_no_fade_is_at_full_weight_at_once() {
    let mut t = track();
    t.play(0.0, 0.5, 1.0);
    assert_eq!(t.weight_current(), 0.5);
}

#[test]
fn speed_scales_how_fast_the_time_moves() {
    let clip = clip(&mut Dom::new(), true);
    let mut t = track();
    t.play(0.0, 1.0, 2.0);
    t.advance(0.25, Some(&clip));
    assert_eq!(t.time, 0.5);
}

#[test]
fn a_track_waits_at_its_start_for_its_clip() {
    let mut t = track();
    t.play(0.0, 1.0, 1.0);
    t.advance(0.5, None);
    assert_eq!(t.time, 0.0);
    assert!(t.playing);
}

#[test]
fn a_looped_track_wraps_and_fires_did_loop() {
    let clip = clip(&mut Dom::new(), true);
    let mut t = track();
    t.play(0.0, 1.0, 1.0);
    assert!(t.advance(0.75, Some(&clip)).is_empty());
    assert_eq!(t.advance(0.5, Some(&clip)), [Event::DidLoop]);
    assert!((t.time - 0.25).abs() < 1e-9);
    assert!(t.playing);
}

#[test]
fn an_unlooped_track_stops_at_its_end_and_ends_once_faded() {
    let clip = clip(&mut Dom::new(), false);
    let mut t = track();
    t.play(0.2, 1.0, 1.0);
    assert_eq!(t.advance(1.5, Some(&clip)), [Event::Stopped]);
    assert_eq!(t.time, 1.0);
    assert!(!t.playing);
    assert!(t.advance(0.1, Some(&clip)).is_empty());
    assert!((t.weight_current() - 0.5).abs() < 1e-9);
    assert_eq!(t.advance(0.1, Some(&clip)), [Event::Ended]);
    assert_eq!(t.weight_current(), 0.0);
}

#[test]
fn stop_fades_out_and_then_ends() {
    let clip = clip(&mut Dom::new(), true);
    let mut t = track();
    t.play(0.0, 1.0, 1.0);
    assert!(t.stop(0.1));
    assert!(!t.playing);
    assert!(!t.stop(0.1), "a second Stop stops nothing");
    assert_eq!(t.advance(0.1, Some(&clip)), [Event::Ended]);
}

#[test]
fn adjust_weight_fades_to_the_new_weight() {
    let clip = clip(&mut Dom::new(), true);
    let mut t = track();
    t.play(0.0, 1.0, 1.0);
    t.adjust_weight(0.0, 0.5);
    t.advance(0.25, Some(&clip));
    assert!((t.weight_current() - 0.5).abs() < 1e-9);
    assert!(t.playing, "a weight of 0 doesn't stop the track");
}

#[test]
fn keyframe_reached_fires_for_named_keyframes_only() {
    let mut dom = Dom::new();
    let s = add(&mut dom, None, "KeyframeSequence", "S");
    keyframe(&mut dom, s, "Keyframe", 0.0, 0.0, "Linear");
    keyframe(&mut dom, s, "Step", 0.5, 5.0, "Linear");
    let end = keyframe(&mut dom, s, "Keyframe", 1.0, 10.0, "Linear");
    let marker = add(&mut dom, Some(end), "KeyframeMarker", "Hit");
    set(&mut dom, marker, "Value", Value::String("loud".into()));
    let clip = Clip::read(&dom, s);
    assert_eq!(clip.time_of("Step"), Some(0.5));
    let mut t = track();
    t.play(0.0, 1.0, 1.0);
    assert_eq!(
        t.advance(0.6, Some(&clip)),
        [Event::KeyframeReached("Step".into())]
    );
    assert_eq!(
        t.advance(0.6, Some(&clip)),
        [
            Event::Marker {
                name: "Hit".into(),
                value: "loud".into()
            },
            Event::DidLoop
        ]
    );
}

fn c(priority: u32, weight: f64, x: f32) -> Contribution {
    Contribution {
        priority,
        weight,
        pose: Turned::packed(at(x)),
    }
}

const IDLE: u32 = 0;
const MOVEMENT: u32 = 1;
const ACTION: u32 = 2;

#[test]
fn a_full_weight_higher_priority_hides_lower_ones() {
    assert_eq!(x(blend(vec![c(IDLE, 1.0, 1.0), c(ACTION, 1.0, 5.0)])), 5.0);
}

#[test]
fn core_ranks_below_every_other_priority() {
    assert_eq!(x(blend(vec![c(CORE, 1.0, 1.0), c(IDLE, 1.0, 3.0)])), 3.0);
}

#[test]
fn tracks_of_one_priority_blend_by_weight_normalized_past_1() {
    let out = blend(vec![c(MOVEMENT, 1.0, 0.0), c(MOVEMENT, 3.0, 4.0)]);
    assert!((x(out) - 3.0).abs() < 1e-6);
}

#[test]
fn a_partial_weight_lets_lower_priorities_through() {
    let out = blend(vec![c(ACTION, 0.25, 8.0), c(IDLE, 1.0, 0.0)]);
    assert!((x(out) - 2.0).abs() < 1e-6);
}

#[test]
fn weight_left_over_goes_to_the_rest_pose() {
    let out = blend(vec![c(IDLE, 0.5, 4.0)]);
    assert!((x(out) - 2.0).abs() < 1e-6);
}

#[test]
fn rotations_blend_halfway() {
    let quarter = CFrame::angles(0.0, std::f32::consts::FRAC_PI_2, 0.0);
    let out = blend(vec![
        Contribution {
            priority: IDLE,
            weight: 0.5,
            pose: Turned::packed(quarter),
        },
        Contribution {
            priority: IDLE,
            weight: 0.5,
            pose: Turned::REST,
        },
    ]);
    let eighth = CFrame::angles(0.0, std::f32::consts::FRAC_PI_4, 0.0);
    assert!(out.fuzzy_eq(&eighth, 1e-4), "{out:?}");
}

/// A model with a HumanoidRootPart and a LowerTorso joined by a Motor6D,
/// a Humanoid and its Animator.
fn rig(dom: &mut Dom) -> (InstanceId, InstanceId) {
    let model = add(dom, None, "Model", "Rig");
    let root = add(dom, Some(model), "Part", "HumanoidRootPart");
    let torso = add(dom, Some(model), "Part", "LowerTorso");
    let joint = add(dom, Some(torso), "Motor6D", "Root");
    set(dom, joint, "Part0", Value::Ref(Some(root.to_ref())));
    set(dom, joint, "Part1", Value::Ref(Some(torso.to_ref())));
    let humanoid = add(dom, Some(model), "Humanoid", "Humanoid");
    let animator = add(dom, Some(humanoid), "Animator", "Animator");
    (animator, joint)
}

fn transform(dom: &Dom, joint: InstanceId) -> f32 {
    x(dom.cframe_property(joint, "Transform").unwrap())
}

#[test]
fn an_animator_poses_its_rigs_joint_and_puts_it_back_at_rest() {
    let mut dom = Dom::new();
    let (animator, joint) = rig(&mut dom);
    let s = ramp(&mut dom, true);
    let mut a = Animations::default();
    let clip = Clip::read(&dom, s);
    a.clips
        .insert(ClipKey::Asset(1), ClipState::Ready(Arc::new(clip)));
    let t = add(&mut dom, None, "AnimationTrack", "Ramp");
    let mut track = Track::new(animator, animator, String::new(), Some(ClipKey::Asset(1)));
    track.play(0.0, 1.0, 1.0);
    a.tracks.insert(t, track);
    a.animators.insert(animator, vec![t]);
    step(&mut dom, &mut a, 0.5);
    assert!((transform(&dom, joint) - 5.0).abs() < 1e-5);
    a.tracks.get_mut(&t).unwrap().stop(0.0);
    assert_eq!(step(&mut dom, &mut a, 0.1), [(t, Event::Ended)]);
    assert_eq!(transform(&dom, joint), 0.0);
}

#[test]
fn a_destroyed_track_stops_posing() {
    let mut dom = Dom::new();
    let (animator, joint) = rig(&mut dom);
    let s = ramp(&mut dom, true);
    let mut a = Animations::default();
    let clip = Clip::read(&dom, s);
    a.clips
        .insert(ClipKey::Asset(1), ClipState::Ready(Arc::new(clip)));
    let t = add(&mut dom, None, "AnimationTrack", "Ramp");
    let mut track = Track::new(animator, animator, String::new(), Some(ClipKey::Asset(1)));
    track.play(0.0, 1.0, 1.0);
    a.tracks.insert(t, track);
    a.animators.insert(animator, vec![t]);
    step(&mut dom, &mut a, 0.5);
    dom.destroy(t).unwrap();
    step(&mut dom, &mut a, 0.1);
    assert_eq!(transform(&dom, joint), 0.0);
    assert!(a.tracks.is_empty());
}

#[test]
fn step_animator_only_steps_its_own_tracks() {
    let mut dom = Dom::new();
    let (animator_a, joint_a) = rig(&mut dom);
    let (animator_b, joint_b) = rig(&mut dom);
    let s = ramp(&mut dom, true);
    let mut a = Animations::default();
    let clip = Clip::read(&dom, s);
    a.clips
        .insert(ClipKey::Asset(1), ClipState::Ready(Arc::new(clip)));
    for (animator, name) in [(animator_a, "A"), (animator_b, "B")] {
        let t = add(&mut dom, None, "AnimationTrack", name);
        let mut track = Track::new(animator, animator, String::new(), Some(ClipKey::Asset(1)));
        track.play(0.0, 1.0, 1.0);
        a.tracks.insert(t, track);
        a.animators.insert(animator, vec![t]);
    }
    step_animator(&mut dom, &mut a, animator_a, 0.5);
    assert!((transform(&dom, joint_a) - 5.0).abs() < 1e-5);
    assert_eq!(transform(&dom, joint_b), 0.0);
}

#[test]
fn targets_read_back_sorted_and_clear_by_name() {
    let mut dom = Dom::new();
    let part_a = add(&mut dom, None, "Part", "A");
    let part_b = add(&mut dom, None, "Part", "B");
    let mut t = track();
    assert!(t.target_names().is_empty());
    assert_eq!(t.target("B"), None, "a missing name has no target");
    t.set_target("B".into(), Some(part_b));
    t.set_target("A".into(), Some(part_a));
    assert_eq!(t.target_names(), ["A".to_owned(), "B".to_owned()]);
    assert_eq!(t.target("A"), Some(part_a));
    t.set_target("A".into(), Some(part_b));
    assert_eq!(t.target("A"), Some(part_b), "a name keeps one target");
    t.set_target("A".into(), None);
    assert_eq!(t.target("A"), None);
    assert_eq!(t.target_names(), ["B".to_owned()]);
}

#[test]
fn a_target_stands_in_for_its_name_when_matching_a_joint() {
    let mut dom = Dom::new();
    let lower = add(&mut dom, None, "Part", "LowerTorso");
    let upper = add(&mut dom, None, "Part", "UpperTorso");
    let mut t = track();
    assert!(t.matches_part("LowerTorso", lower, "LowerTorso"));
    assert!(!t.matches_part("LowerTorso", upper, "UpperTorso"));
    t.set_target("LowerTorso".into(), Some(upper));
    assert!(!t.matches_part("LowerTorso", lower, "LowerTorso"));
    assert!(t.matches_part("LowerTorso", upper, "UpperTorso"));
    assert!(
        t.matches_part("UpperTorso", upper, "UpperTorso"),
        "an unmapped name still matches its part"
    );
}

/// A rig whose root holds a LowerTorso and the LowerTorso an UpperTorso,
/// each by its own Motor6D, with a Humanoid and its Animator.
fn two_joint_rig(dom: &mut Dom) -> (InstanceId, InstanceId, InstanceId, InstanceId, InstanceId) {
    let model = add(dom, None, "Model", "Rig");
    let root = add(dom, Some(model), "Part", "HumanoidRootPart");
    let lower = add(dom, Some(model), "Part", "LowerTorso");
    let upper = add(dom, Some(model), "Part", "UpperTorso");
    let joint_a = add(dom, Some(lower), "Motor6D", "A");
    set(dom, joint_a, "Part0", Value::Ref(Some(root.to_ref())));
    set(dom, joint_a, "Part1", Value::Ref(Some(lower.to_ref())));
    let joint_b = add(dom, Some(upper), "Motor6D", "B");
    set(dom, joint_b, "Part0", Value::Ref(Some(root.to_ref())));
    set(dom, joint_b, "Part1", Value::Ref(Some(upper.to_ref())));
    let humanoid = add(dom, Some(model), "Humanoid", "Humanoid");
    let animator = add(dom, Some(humanoid), "Animator", "Animator");
    (animator, lower, upper, joint_a, joint_b)
}

#[test]
fn a_target_remaps_the_joint_a_pose_goes_to() {
    let mut dom = Dom::new();
    let (animator, lower, upper, joint_a, joint_b) = two_joint_rig(&mut dom);
    let s = ramp(&mut dom, true);
    let mut a = Animations::default();
    let clip = Clip::read(&dom, s);
    a.clips
        .insert(ClipKey::Asset(1), ClipState::Ready(Arc::new(clip)));
    let t = add(&mut dom, None, "AnimationTrack", "Ramp");
    let mut track = Track::new(animator, animator, String::new(), Some(ClipKey::Asset(1)));
    track.play(0.0, 1.0, 1.0);
    a.tracks.insert(t, track);
    a.animators.insert(animator, vec![t]);
    step(&mut dom, &mut a, 0.5);
    assert!((transform(&dom, joint_a) - 5.0).abs() < 1e-5);
    assert_eq!(transform(&dom, joint_b), 0.0);

    a.tracks
        .get_mut(&t)
        .unwrap()
        .set_target("LowerTorso".into(), Some(upper));
    assert_eq!(a.tracks.get(&t).unwrap().target("LowerTorso"), Some(upper));
    step(&mut dom, &mut a, 0.0);
    assert_eq!(
        transform(&dom, joint_a),
        0.0,
        "the named joint is no longer posed"
    );
    assert!((transform(&dom, joint_b) - 5.0).abs() < 1e-5);

    a.tracks
        .get_mut(&t)
        .unwrap()
        .set_target("LowerTorso".into(), None);
    step(&mut dom, &mut a, 0.0);
    assert!((transform(&dom, joint_a) - 5.0).abs() < 1e-5);
    assert_eq!(transform(&dom, joint_b), 0.0);
    assert_eq!(a.tracks.get(&t).unwrap().target("LowerTorso"), None);
    assert_eq!(dom.ref_property(joint_a, "Part1"), Some(lower));
}

#[test]
fn targets_read_back_across_playback_and_go_with_a_forgotten_track() {
    let mut dom = Dom::new();
    let (animator, _, upper, _, _) = two_joint_rig(&mut dom);
    let animation = add(&mut dom, None, "Animation", "Animation");
    let t = add(&mut dom, None, "AnimationTrack", "Track");
    let mut track = Track::new(animator, animation, String::new(), None);
    track.set_target("Upper".into(), Some(upper));
    track.play(0.0, 1.0, 1.0);
    track.stop(0.0);
    track.play(0.0, 1.0, -1.0);
    assert_eq!(track.target("Upper"), Some(upper));
    let mut a = Animations::default();
    a.tracks.insert(t, track);
    a.forget(t);
    assert!(a.tracks.is_empty(), "a freed track takes its targets");
}

#[test]
fn parameters_read_back_across_playback_and_go_with_a_forgotten_track() {
    let mut dom = Dom::new();
    let (animator, _) = rig(&mut dom);
    let animation = add(&mut dom, None, "Animation", "Animation");
    let t = add(&mut dom, None, "AnimationTrack", "Track");
    let mut track = Track::new(animator, animation, String::new(), None);
    let speed = ParameterKey::from("Speed");
    let flag = ParameterKey::from("Flag");
    assert_eq!(track.parameter(&speed), None);
    track.set_parameter(speed.clone(), mlua::Value::Number(2.0));
    track.set_parameter(flag.clone(), mlua::Value::Boolean(true));
    track.play(0.0, 1.0, 1.0);
    track.stop(0.0);
    track.play(0.0, 1.0, -1.0);
    assert_eq!(track.parameter(&speed), Some(&mlua::Value::Number(2.0)));
    assert_eq!(track.parameter(&flag), Some(&mlua::Value::Boolean(true)));
    track.set_parameter(ParameterKey::from("Kept"), mlua::Value::Integer(7));
    let mut a = Animations::default();
    a.tracks.insert(t, track);
    a.forget(t);
    assert!(a.tracks.is_empty(), "a freed track takes its parameters");
}

#[test]
fn a_loaded_animation_model_goes_without_journal_entries_and_is_freed() {
    let mut dom = Dom::new();
    let mut animations = Animations::default();
    let model = add(&mut dom, None, "Model", "Model");
    let sequence = add(&mut dom, Some(model), "KeyframeSequence", "Clip");
    let keyframe = add(&mut dom, Some(sequence), "Keyframe", "Keyframe");
    let root = add(&mut dom, Some(keyframe), "Pose", "HumanoidRootPart");
    let torso = add(&mut dom, Some(root), "Pose", "LowerTorso");
    let start = dom.journal().end();
    loaded(&mut dom, &mut animations, 5, Some(model));
    assert_eq!(dom.journal().since(start), []);
    assert!(dom.journal().is_enabled());
    assert!(matches!(
        animations.clips.get(&ClipKey::Asset(5)),
        Some(ClipState::Ready(_))
    ));
    let made = [model, sequence, keyframe, root, torso];
    assert!(made.iter().all(|&id| dom.is_destroyed(id)));
    dom.announce_collectable(|_| false);
    let freed = dom.free_collected(|_| false);
    assert!(made.iter().all(|id| freed.contains(id)));
}
