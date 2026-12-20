//! ScrollingFrames, checked against values read in Studio 0.743
//! (docs/behavior/gui/scrolling.md): a 200 × 100 frame at (10, 10) in the
//! 400 × 300 box, with no border unless a case gives one.

use super::*;

/// A ScrollingFrame in the box with `props` set, and a child at (10, 20)
/// half the canvas's size.
fn scroller(props: &[(&str, Value)]) -> (Dom, InstanceId, InstanceId) {
    let (mut dom, frame) = boxed();
    let mut all = vec![
        ("Size", udim2(0.0, 200, 0.0, 100)),
        ("Position", udim2(0.0, 10, 0.0, 10)),
        ("BorderSizePixel", Value::Int32(0)),
    ];
    all.extend(props.iter().cloned());
    let f = child(&mut dom, "ScrollingFrame", frame, &all);
    let c = child(
        &mut dom,
        "Frame",
        f,
        &[
            ("Position", udim2(0.0, 10, 0.0, 20)),
            ("Size", udim2(0.5, 0, 0.5, 0)),
        ],
    );
    (dom, f, c)
}

fn canvas(x: i32, y: i32) -> (&'static str, Value) {
    ("CanvasSize", udim2(0.0, x, 0.0, y))
}

fn sizes(dom: &Dom, f: InstanceId) -> (Vec2, Vec2) {
    (
        vec2_of(dom, f, "AbsoluteWindowSize"),
        vec2_of(dom, f, "AbsoluteCanvasSize"),
    )
}

#[track_caller]
fn check(props: &[(&str, Value)], window: [f32; 2], canvas: [f32; 2]) {
    let (mut dom, f, _) = scroller(props);
    laid_out(&mut dom);
    near(sizes(&dom, f), (window, canvas));
}

#[test]
fn bars_take_their_thickness_from_the_window() {
    check(&[canvas(300, 400)], [188.0, 88.0], [300.0, 400.0]);
    check(&[canvas(100, 400)], [188.0, 100.0], [200.0, 400.0]);
    check(&[canvas(300, 50)], [200.0, 88.0], [300.0, 100.0]);
    check(&[canvas(50, 50)], [200.0, 100.0], [200.0, 100.0]);
    // The vertical bar's room makes the horizontal one show.
    check(&[canvas(195, 400)], [188.0, 88.0], [200.0, 400.0]);
    check(
        &[canvas(300, 400), ("ScrollBarThickness", Value::Int32(30))],
        [170.0, 70.0],
        [300.0, 400.0],
    );
}

#[test]
fn insets_and_directions() {
    let (mut dom, f, c) = scroller(&[canvas(50, 50)]);
    set_enum(&mut dom, f, "VerticalScrollBarInset", "Always");
    set_enum(&mut dom, f, "HorizontalScrollBarInset", "Always");
    laid_out(&mut dom);
    near(sizes(&dom, f), ([200.0, 100.0], [188.0, 88.0]));
    near(rect(&dom, c, f), ([10.0, 20.0], [94.0, 44.0]));

    let (mut dom, f, _) = scroller(&[canvas(100, 400)]);
    set_enum(&mut dom, f, "VerticalScrollBarInset", "ScrollBar");
    laid_out(&mut dom);
    near(sizes(&dom, f), ([188.0, 100.0], [188.0, 400.0]));

    let (mut dom, f, _) = scroller(&[canvas(300, 400)]);
    set_enum(&mut dom, f, "ScrollingDirection", "X");
    laid_out(&mut dom);
    near(sizes(&dom, f), ([200.0, 88.0], [300.0, 400.0]));
}

#[test]
fn canvas_size_scales_with_the_parent() {
    // The default {0, 0}, {2, 0}: twice the 300-high box.
    check(&[], [188.0, 100.0], [200.0, 600.0]);
}

#[test]
fn borders_part_the_bars_from_the_window() {
    check(
        &[canvas(400, 600), ("BorderSizePixel", Value::Int32(3))],
        [185.0, 85.0],
        [400.0, 600.0],
    );
    let (mut dom, f, c) = scroller(&[canvas(400, 600), ("BorderSizePixel", Value::Int32(4))]);
    set_enum(&mut dom, f, "BorderMode", "Inset");
    laid_out(&mut dom);
    near(sizes(&dom, f), ([184.0, 84.0], [400.0, 600.0]));
    near(rect(&dom, c, f), ([14.0, 24.0], [196.0, 296.0]));
}

#[test]
fn scroll_velocity_follows_the_wheel_ease_and_resets() {
    let (mut dom, f, _) = scroller(&[canvas(300, 400)]);
    let mut gui = laid_out(&mut dom);
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::ZERO);
    let hits = gui.objects_at(&dom, Vec2::new(50.0, 50.0));
    assert_eq!(gui.wheel(&dom, &hits, -1.0), Some(f));
    // One notch down: CanvasPosition heads for +100 on Y at 25/s.
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::new(0.0, 2500.0));
    let moves = gui.ease_scrolls(&dom);
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].0, f);
    set(
        &mut dom,
        f,
        "CanvasPosition",
        v2(moves[0].1.x, moves[0].1.y),
    );
    gui.sync(&mut dom);
    let first = gui.scroll_velocity(&dom, f);
    assert!(
        first.x == 0.0 && first.y > 0.0 && first.y < 2500.0,
        "{first}"
    );
    // A script moving the canvas cancels the ease's velocity now, and
    // the next frame drops the ease.
    set(&mut dom, f, "CanvasPosition", v2(0.0, 5.0));
    gui.sync(&mut dom);
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::ZERO);
    assert!(gui.ease_scrolls(&dom).is_empty());

    // Reset stops mid-coast where it is.
    let hits = gui.objects_at(&dom, Vec2::new(50.0, 50.0));
    assert_eq!(gui.wheel(&dom, &hits, -1.0), Some(f));
    let moves = gui.ease_scrolls(&dom);
    set(
        &mut dom,
        f,
        "CanvasPosition",
        v2(moves[0].1.x, moves[0].1.y),
    );
    gui.sync(&mut dom);
    let at = vec2_of(&dom, f, "CanvasPosition");
    assert!(gui.scroll_velocity(&dom, f).y > 0.0);
    gui.reset_scroll_velocity(f);
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::ZERO);
    assert!(gui.ease_scrolls(&dom).is_empty());
    assert_eq!(vec2_of(&dom, f, "CanvasPosition"), at);
    // Resetting a frame that isn't coasting is harmless.
    gui.reset_scroll_velocity(f);
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::ZERO);
}

#[test]
fn scroll_velocity_points_along_the_axis_the_wheel_moves() {
    let (mut dom, f, _) = scroller(&[canvas(1000, 0)]);
    let mut gui = laid_out(&mut dom);
    let hits = gui.objects_at(&dom, Vec2::new(50.0, 50.0));
    assert_eq!(gui.wheel(&dom, &hits, -1.0), Some(f));
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::new(2500.0, 0.0));
    gui.reset_scroll_velocity(f);
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::ZERO);

    // Nothing to scroll or already at the end: no velocity.
    let (mut dom, f, _) = scroller(&[canvas(50, 50)]);
    let mut gui = laid_out(&mut dom);
    let hits = gui.objects_at(&dom, Vec2::new(50.0, 50.0));
    assert_eq!(gui.wheel(&dom, &hits, -1.0), None);
    assert_eq!(gui.scroll_velocity(&dom, f), Vec2::ZERO);
}

#[test]
fn canvas_position_is_kept_within_the_canvas() {
    let at = |x, y| ("CanvasPosition", v2(x, y));
    let (mut dom, f, c) = scroller(&[canvas(300, 400), at(1000.0, 1000.0)]);
    laid_out(&mut dom);
    assert_eq!(vec2_of(&dom, f, "CanvasPosition"), Vec2::new(112.0, 312.0));
    near(rect(&dom, c, f), ([-102.0, -292.0], [150.0, 200.0]));
    // Children land on whole pixels.
    let (mut dom, f, c) = scroller(&[canvas(300, 400), at(10.6, 20.25)]);
    laid_out(&mut dom);
    near(rect(&dom, c, f), ([-1.0, 0.0], [150.0, 200.0]));
    // Scripts' writes are kept within the canvas at once.
    let (mut dom, f, _) = scroller(&[canvas(300, 400)]);
    let mut gui = laid_out(&mut dom);
    gui.set_canvas_position(&mut dom, f, Vec2::new(-50.0, 500.0))
        .unwrap();
    assert_eq!(vec2_of(&dom, f, "CanvasPosition"), Vec2::new(0.0, 312.0));
}

#[test]
fn a_left_bar_moves_an_inset_canvas() {
    let (mut dom, f, c) = scroller(&[canvas(100, 400)]);
    set_enum(&mut dom, f, "VerticalScrollBarPosition", "Left");
    set_enum(&mut dom, f, "VerticalScrollBarInset", "ScrollBar");
    laid_out(&mut dom);
    near(rect(&dom, c, f), ([22.0, 20.0], [94.0, 200.0]));
}

#[test]
fn automatic_canvas_size_holds_what_is_inside() {
    let (mut dom, f, c) = scroller(&[canvas(0, 0)]);
    set_enum(&mut dom, f, "AutomaticCanvasSize", "Y");
    set(&mut dom, c, "Size", udim2(0.0, 50, 0.0, 50));
    set(&mut dom, c, "Position", udim2(0.0, 0, 0.0, 300));
    let deep = frame(&mut dom, c, udim2(0.0, 50, 0.0, 50));
    set(&mut dom, deep, "Position", udim2(0.0, 0, 0.0, 400));
    let padding = child(
        &mut dom,
        "UIPadding",
        f,
        &[
            ("PaddingTop", udim(0.0, 10)),
            ("PaddingBottom", udim(0.0, 20)),
        ],
    );
    laid_out(&mut dom);
    // A grandchild counts, with the padding: 10 + 300 + 400 + 50 + 20.
    near(sizes(&dom, f), ([188.0, 100.0], [200.0, 780.0]));
    dom.destroy(padding).unwrap();
    dom.destroy(deep).unwrap();
    set(&mut dom, f, "CanvasSize", udim2(0.0, 0, 0.0, 500));
    laid_out(&mut dom);
    near(sizes(&dom, f), ([188.0, 100.0], [200.0, 500.0]));
}

#[test]
fn automatic_canvas_size_with_a_list() {
    let (mut dom, f, c) = scroller(&[canvas(0, 0)]);
    dom.destroy(c).unwrap();
    set_enum(&mut dom, f, "AutomaticCanvasSize", "Y");
    child(&mut dom, "UIListLayout", f, &[("Padding", udim(0.0, 5))]);
    for _ in 0..5 {
        frame(&mut dom, f, udim2(0.0, 150, 0.0, 60));
    }
    laid_out(&mut dom);
    near(sizes(&dom, f), ([188.0, 100.0], [200.0, 320.0]));
}

#[test]
fn nested_scales_clip_fixed_offsets_and_exclude_offscreen_hits() {
    let (mut dom, player_gui) = client();
    let screen = child(&mut dom, "ScreenGui", player_gui, &[]);
    let outer = child(
        &mut dom,
        "Frame",
        screen,
        &[("Size", udim2(0.0, 300, 0.0, 400))],
    );
    let _oscale = child(
        &mut dom,
        "UIScale",
        outer,
        &[("Scale", Value::Float32(2.0))],
    );
    let f = child(
        &mut dom,
        "ScrollingFrame",
        outer,
        &[
            ("Size", udim2(0.0, 200, 0.0, 100)),
            ("CanvasSize", udim2(0.0, 300, 0.0, 400)),
            ("BorderSizePixel", Value::Int32(0)),
        ],
    );
    let _fscale = child(&mut dom, "UIScale", f, &[("Scale", Value::Float32(1.5))]);
    let c = child(
        &mut dom,
        "Frame",
        f,
        &[
            ("Position", udim2(0.0, 10, 0.0, 20)),
            ("Size", udim2(0.0, 50, 0.0, 60)),
        ],
    );
    let c2 = child(
        &mut dom,
        "Frame",
        f,
        &[
            ("Position", udim2(0.0, 10, 0.0, 300)),
            ("Size", udim2(0.0, 50, 0.0, 60)),
        ],
    );
    let mut gui = laid_out(&mut dom);
    let quads = drawn(&mut gui, &dom);
    let inset = crate::layout::GUI_INSET;
    let window = Vec2::new(564.0, 264.0);
    assert_eq!(vec2_of(&dom, f, "AbsoluteWindowSize"), window);
    assert_eq!(
        vec2_of(&dom, f, "AbsoluteCanvasSize"),
        Vec2::new(900.0, 1200.0)
    );
    let children: Vec<_> = quads
        .iter()
        .filter(|q| q.size == Vec2::new(150.0, 180.0))
        .collect();
    assert_eq!(children.len(), 2);
    for quad in children {
        assert_eq!(quad.clip, [0.0, inset, window.x, inset + window.y]);
    }
    assert!(gui.objects_at(&dom, Vec2::new(105.0, 150.0)).contains(&c));
    assert!(!gui.objects_at(&dom, Vec2::new(105.0, 990.0)).contains(&c2));
}

fn viewport(dom: &mut Dom, size: Vec2) {
    let ws = dom.find_service("Workspace").unwrap();
    let camera = dom.find_first_child_of_class(ws, "Camera").unwrap();
    set(dom, camera, "ViewportSize", v2(size.x, size.y));
}

fn tagged(dom: &Dom, gui: &mut Gui, tag: f32) -> Vec<[f32; 4]> {
    let quads = drawn(gui, dom);
    (quads.iter())
        .filter(|q| q.color[0] == tag)
        .map(|q| q.clip)
        .collect()
}

fn colored(dom: &mut Dom, parent: InstanceId, props: &[(&str, Value)], tag: f32) -> InstanceId {
    let mut all = vec![
        ("BorderSizePixel", Value::Int32(0)),
        (
            "BackgroundColor3",
            Value::Color3(rook_types::Color3::new(tag, 0.0, 0.0)),
        ),
    ];
    all.extend(props.iter().cloned());
    child(dom, "Frame", parent, &all)
}

#[test]
fn nested_ui_scales_clip_a_scrolling_frame_at_two_viewports() {
    for (w, h) in [(400.0, 400.0), (800.0, 600.0)] {
        let (mut dom, player_gui) = client();
        viewport(&mut dom, Vec2::new(w, h));
        let screen = child(&mut dom, "ScreenGui", player_gui, &[]);
        let outer = child(
            &mut dom,
            "Frame",
            screen,
            &[
                ("Position", udim2(0.0, 10, 0.0, 20)),
                ("Size", udim2(0.5, 0, 0.5, 0)),
            ],
        );
        child(
            &mut dom,
            "UIScale",
            outer,
            &[("Scale", Value::Float32(2.0))],
        );
        let f = child(
            &mut dom,
            "ScrollingFrame",
            outer,
            &[
                ("Size", udim2(0.5, 0, 0.5, 0)),
                ("CanvasSize", udim2(0.0, 200, 0.0, 300)),
                ("BorderSizePixel", Value::Int32(0)),
            ],
        );
        child(&mut dom, "UIScale", f, &[("Scale", Value::Float32(1.5))]);
        let c = child(
            &mut dom,
            "Frame",
            f,
            &[
                ("Position", udim2(0.0, 10, 0.0, 20)),
                ("Size", udim2(0.0, 50, 0.0, 60)),
                ("BorderSizePixel", Value::Int32(0)),
                (
                    "BackgroundColor3",
                    Value::Color3(rook_types::Color3::new(1.0, 0.0, 0.0)),
                ),
            ],
        );
        let far = child(
            &mut dom,
            "Frame",
            f,
            &[
                ("Position", udim2(0.0, 10, 0.0, 300)),
                ("Size", udim2(0.0, 50, 0.0, 60)),
                ("BorderSizePixel", Value::Int32(0)),
            ],
        );
        let mut gui = laid_out(&mut dom);
        let screen_size = Vec2::new(w, h - crate::layout::GUI_INSET);
        fn port(dom: &Dom, id: InstanceId) -> (Vec2, Vec2) {
            (
                vec2_of(dom, id, "AbsolutePosition"),
                vec2_of(dom, id, "AbsoluteSize"),
            )
        }
        assert_eq!(port(&dom, screen), (Vec2::ZERO, screen_size));
        assert_eq!(port(&dom, outer), (Vec2::new(10.0, 20.0), screen_size));
        let local = screen_size * 0.25;
        let k = 3.0;
        assert_eq!(port(&dom, f), (Vec2::new(10.0, 20.0), local * k));
        let window = (local - Vec2::splat(12.0)) * k;
        assert_eq!(vec2_of(&dom, f, "AbsoluteWindowSize"), window);
        assert_eq!(
            vec2_of(&dom, f, "AbsoluteCanvasSize"),
            Vec2::new(200.0, 300.0) * k
        );
        assert_eq!(
            port(&dom, c).0,
            Vec2::new(10.0, 20.0) + Vec2::new(10.0, 20.0) * k
        );
        assert_eq!(port(&dom, c).1, Vec2::new(50.0, 60.0) * k);
        assert_eq!(
            port(&dom, far).0,
            Vec2::new(10.0, 20.0) + Vec2::new(10.0, 300.0) * k
        );
        let want = [
            10.0,
            20.0 + crate::layout::GUI_INSET,
            10.0 + window.x,
            20.0 + crate::layout::GUI_INSET + window.y,
        ];
        let clips: Vec<[f32; 4]> = tagged(&dom, &mut gui, 1.0);
        assert!(clips.contains(&want), "{clips:?} lacks {want:?}");
        let hits = gui.objects_at(&dom, port(&dom, f).0 + Vec2::new(5.0, 5.0));
        assert!(hits.contains(&f) && !hits.contains(&far) && !hits.contains(&c));
        let hits = gui.objects_at(&dom, port(&dom, c).0 + port(&dom, c).1 * 0.5);
        assert!(hits.contains(&c) && hits.contains(&f));
    }
}

#[test]
fn nested_scrolling_frames_clip_to_both_windows() {
    let (mut dom, player_gui) = client();
    let screen = child(&mut dom, "ScreenGui", player_gui, &[]);
    let outer = child(
        &mut dom,
        "ScrollingFrame",
        screen,
        &[
            ("Size", udim2(0.0, 200, 0.0, 100)),
            ("CanvasSize", udim2(0.0, 400, 0.0, 400)),
            ("BorderSizePixel", Value::Int32(0)),
        ],
    );
    let inner = child(
        &mut dom,
        "ScrollingFrame",
        outer,
        &[
            ("Position", udim2(0.0, 50, 0.0, 50)),
            ("Size", udim2(0.0, 100, 0.0, 100)),
            ("CanvasSize", udim2(0.0, 200, 0.0, 200)),
            ("BorderSizePixel", Value::Int32(0)),
        ],
    );
    child(
        &mut dom,
        "UIScale",
        inner,
        &[("Scale", Value::Float32(2.0))],
    );
    colored(&mut dom, inner, &[("Size", udim2(0.0, 10, 0.0, 10))], 0.5);
    let inset = crate::layout::GUI_INSET;
    let clip = |dom: &mut Dom, gui: &mut Gui| tagged(dom, gui, 0.5);
    let mut gui = laid_out(&mut dom);
    assert_eq!(
        clip(&mut dom, &mut gui),
        [[50.0, 50.0 + inset, 188.0, 88.0 + inset]]
    );
    set(&mut dom, outer, "CanvasPosition", v2(20.0, 30.0));
    gui.sync(&mut dom);
    assert_eq!(
        clip(&mut dom, &mut gui),
        [[30.0, 20.0 + inset, 188.0, 88.0 + inset]]
    );
    set(&mut dom, inner, "CanvasPosition", v2(5.0, 7.0));
    gui.sync(&mut dom);
    assert_eq!(
        clip(&mut dom, &mut gui),
        [[30.0, 20.0 + inset, 188.0, 88.0 + inset]]
    );
    set(&mut dom, inner, "ClipsDescendants", Value::Bool(false));
    gui.sync(&mut dom);
    assert_eq!(
        clip(&mut dom, &mut gui),
        [[0.0, 0.0 + inset, 188.0, 88.0 + inset]]
    );
    set(&mut dom, inner, "ClipsDescendants", Value::Bool(true));
    set(&mut dom, outer, "Rotation", Value::Float32(10.0));
    gui.sync(&mut dom);
    assert_eq!(
        clip(&mut dom, &mut gui),
        [[f32::MIN, f32::MIN + inset, f32::MAX, f32::MAX + inset]]
    );
}

#[test]
fn a_scaled_scrolling_frames_bar_drags_where_it_draws() {
    let (mut dom, player_gui) = client();
    let screen = child(&mut dom, "ScreenGui", player_gui, &[]);
    let f = child(
        &mut dom,
        "ScrollingFrame",
        screen,
        &[
            ("Size", udim2(0.0, 200, 0.0, 100)),
            ("CanvasSize", udim2(0.0, 300, 0.0, 400)),
            ("BorderSizePixel", Value::Int32(0)),
        ],
    );
    child(&mut dom, "UIScale", f, &[("Scale", Value::Float32(2.0))]);
    let gui = laid_out(&mut dom);
    let drag = gui
        .grab_bar(f, Vec2::new(189.0, 1.0) * 2.0)
        .expect("on the thumb");
    let to = gui.drag_bar(&drag, Vec2::new(189.0, 21.0) * 2.0).unwrap();
    assert!((to.y - 20.0 * 400.0 / 88.0).abs() < 1e-3, "{to}");
    assert_eq!(to.x, 0.0);
}
