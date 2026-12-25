use super::*;
use rapier3d::parry::query as parry;
use rapier3d::prelude::{Pose, Shape};
use rook_types::{BinaryString, Hull, PartShape};

use crate::assembly::{Impulse, set_velocity};
use crate::convert::pose_of;
use crate::query::{CastShape, Filter, Hit, Sweep};

struct Rng(u64);

impl Rng {
    fn range(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        low + (high - low) * ((self.0 >> 40) as f32 / 16_777_216.0)
    }

    fn grid(&mut self, low: f32, high: f32) -> f32 {
        (self.range(low, high) * 16.0).round() / 16.0
    }

    fn sizes(&mut self, low: f32, high: f32) -> Vec3 {
        Vec3::new(
            self.grid(low, high),
            self.grid(low, high),
            self.grid(low, high),
        )
    }

    fn turn(&mut self) -> CFrame {
        CFrame::angles(
            self.range(-3.0, 3.0),
            self.range(-1.5, 1.5),
            self.range(-3.0, 3.0),
        )
    }
}

const KINDS: [(&str, Option<u32>, PartShape); 5] = [
    ("Part", None, PartShape::Block),
    ("Part", Some(0), PartShape::Ball),
    ("Part", Some(2), PartShape::Cylinder),
    ("WedgePart", None, PartShape::Wedge),
    ("CornerWedgePart", None, PartShape::CornerWedge),
];

fn kind_of(dom: &mut Dom, kind: usize, cframe: CFrame, size: Vec3) -> InstanceId {
    let (class, shape, _) = KINDS[kind];
    let id = part_of(dom, class, cframe.position, size, true);
    if let Some(shape) = shape {
        set(dom, id, "Shape", Value::Enum(shape));
    }
    set(dom, id, "CFrame", Value::CFrame(cframe));
    id
}

#[test]
fn casts_meet_every_shape_where_the_grown_shape_touches_it() {
    const REACH: f32 = 3e-3;
    const DEPTH: f32 = 5e-3;
    const TILT: f32 = 1e-3;
    let mut rng = Rng(7);
    let mut wrong = Vec::new();
    let mut early = Vec::new();
    let mut hits = 0;
    for n in 0..9000 {
        let (target, cast) = (n % 5, (n / 5) % 5);
        let gradient = [0.0, 0.0, 0.5, -0.5, -1.0][(n / 50) % 5];
        let margin = [0.0, 0.25][(n / 250) % 2];
        let (target_size, cast_size) = (rng.sizes(1.0, 6.0), rng.sizes(0.5, 3.0));
        let turns = if (n / 25) % 2 == 1 {
            [rng.turn(), rng.turn()]
        } else {
            [CFrame::IDENTITY; 2]
        };
        let start = Vec3::new(rng.grid(-3.0, 3.0), 12.0, rng.grid(-3.0, 3.0));
        let direction = Vec3::new(rng.grid(-4.0, 4.0), -24.0, rng.grid(-4.0, 4.0));
        let from = CFrame::from_position(start) * turns[1];
        let mut dom = Dom::new();
        kind_of(&mut dom, target, turns[0], target_size);
        let part = kind_of(&mut dom, cast, from, cast_size);
        let sweep = Sweep {
            shape: CastShape::Part {
                part,
                size: cast_size,
            },
            cframe: from,
            direction,
            margin,
            gradient,
        };
        let hit = Physics::new().sweep(&mut dom, &sweep, &Filter::default());

        let (still, at) = crate::shape::collider_shape(KINDS[target].2, target_size).unwrap();
        let (moving, offset) = crate::shape::collider_shape(KINDS[cast].2, cast_size).unwrap();
        let still_at = pose_of(&turns[0]) * at;
        let length = direction.length();
        let placed = |travel: f32| {
            let scale = (1.0 + gradient * travel / length).max(1e-3);
            let shape = moving.scale_dyn(Vec3::splat(scale), 16).unwrap();
            let cframe = CFrame::from_position(start + direction * (travel / length)) * turns[1];
            let mut pose = pose_of(&cframe) * offset;
            pose.translation = pose_of(&cframe).translation
                + (pose.translation - pose_of(&cframe).translation) * scale;
            (shape, pose)
        };
        let margin_at = |travel: f32| match KINDS[cast].2 {
            PartShape::Ball => margin * (1.0 + gradient * travel / length),
            _ => margin,
        };
        let gap = |travel: f32| {
            let (shape, pose) = placed(travel);
            parry::contact(&still_at, &*still, &pose, &*shape, 100.0)
                .ok()
                .flatten()
                .map(|c| c.dist - margin_at(travel))
        };
        let deepest = |to: f32| {
            (0..200)
                .filter_map(|i| gap(to * i as f32 / 200.0))
                .fold(f32::MAX, f32::min)
        };
        let Some(hit) = hit else {
            let depth = deepest(length);
            if depth < -DEPTH {
                wrong.push(format!("#{n}: missed a target {depth} deep"));
            }
            continue;
        };
        hits += 1;
        let before = deepest(hit.distance);
        if before < -DEPTH {
            wrong.push(format!("#{n}: {before} deep before its hit"));
        }
        let surface =
            still.distance_to_local_point(still_at.inverse_transform_point(hit.position), false);
        if surface.abs() > REACH {
            early.push(format!("#{n}: hit point {surface} off the target"));
        }
        let (shape, pose) = placed(hit.distance);
        let margin = margin_at(hit.distance);
        let reach = shape.distance_to_point(&pose, hit.position, true) - margin;
        if reach.abs() > DEPTH {
            early.push(format!("#{n}: hit point {reach} off the cast"));
        }
        if KINDS[cast].2 == PartShape::Ball {
            let out = (pose.translation - hit.position).normalize();
            if (hit.normal - out).length() > REACH {
                early.push(format!("#{n}: normal {} beside {out}", hit.normal));
            }
        }
        let far = |shape: &dyn Shape, pose: &Pose, toward: Vec3| {
            let support = shape.as_support_map().unwrap();
            support.support_point(pose, toward).dot(toward)
        };
        let between = -far(&*shape, &pose, -hit.normal) - far(&*still, &still_at, hit.normal);
        if (between - margin).abs() > TILT {
            wrong.push(format!(
                "#{n}: normal {} leaves {}",
                hit.normal,
                between - margin
            ));
        }
    }
    assert!(hits > 4500, "{hits}");
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    assert!(early.len() * 100 < hits, "{}: {early:#?}", early.len());
}

#[test]
fn a_ball_parts_margin_grows_with_it_as_a_spheres_does() {
    let mut rng = Rng(5);
    let mut hits = 0;
    for n in 0..400 {
        let mut dom = Dom::new();
        let turn = rng.turn();
        let target = kind_of(&mut dom, n % 5, turn, rng.sizes(1.0, 6.0));
        let start = Vec3::new(rng.grid(-4.0, 4.0), 12.0, rng.grid(-4.0, 4.0));
        let size = Vec3::splat(rng.grid(0.5, 3.0));
        let from = CFrame::from_position(start);
        let ball = kind_of(&mut dom, 1, from, size);
        let gradient = [-1.0, -0.5, 0.5, 1.0][(n / 5) % 4];
        let direction = Vec3::new(rng.grid(-4.0, 4.0), -24.0, rng.grid(-4.0, 4.0));
        let mut physics = Physics::new();
        let storage = dom.get_service("ReplicatedStorage").unwrap();
        let model = child(&mut dom, "WorldModel", storage, &[]);
        let only = Filter {
            exclude: [ball].into_iter().collect(),
            ..Filter::default()
        };
        for in_model in [false, true] {
            if in_model {
                dom.set_parent(target, Some(model)).unwrap();
            }
            let mut cast = |shape| {
                let sweep = Sweep {
                    shape,
                    cframe: from,
                    direction,
                    margin: 0.25,
                    gradient,
                };
                if in_model {
                    physics.model_sweep(&mut dom, model, &sweep, &only)
                } else {
                    physics.sweep(&mut dom, &sweep, &only)
                }
            };
            let part = cast(CastShape::Part { part: ball, size });
            let sphere = cast(CastShape::Sphere(size.x * 0.5));
            assert_eq!(part, sphere, "#{n} in_model={in_model}");
            hits += usize::from(part.is_some());
        }
    }
    assert!(hits > 200, "{hits}");
}

#[test]
fn a_shrinking_balls_margin_shrinks_past_a_target() {
    for (gradient, met) in [(0.0, true), (-0.5, true), (-1.0, false)] {
        let mut dom = Dom::new();
        block(&mut dom, Vec3::ZERO, true);
        let from = CFrame::from_position(Vec3::new(1.6, 10.0, 0.0));
        let ball = kind_of(&mut dom, 1, from, Vec3::splat(1.0));
        let sweep = Sweep {
            shape: CastShape::Part {
                part: ball,
                size: Vec3::splat(1.0),
            },
            cframe: from,
            direction: Vec3::NEG_Y * 20.0,
            margin: 0.5,
            gradient,
        };
        let hit = Physics::new().sweep(&mut dom, &sweep, &Filter::default());
        assert_eq!(hit.is_some(), met, "{gradient}: {hit:?}");
    }
}

#[test]
fn aligned_block_contacts_are_weighted_by_face_width() {
    for gradient in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        for (x, z) in [(0.0, 0.0), (2.1, 0.0), (-2.1, 0.0), (0.0, 2.1), (2.1, -2.1)] {
            for turn in [CFrame::IDENTITY, CFrame::angles(0.4, 0.3, 0.2)] {
                let mut dom = Dom::new();
                let target = part_of(&mut dom, "Part", Vec3::ZERO, Vec3::new(4.0, 2.0, 4.0), true);
                set(&mut dom, target, "CFrame", Value::CFrame(turn));
                let sweep = Sweep {
                    shape: CastShape::Block(Vec3::splat(2.0)),
                    cframe: turn * CFrame::from_position(Vec3::new(x, 10.0, z)),
                    direction: turn.rotation * (Vec3::NEG_Y * 20.0),
                    margin: 0.0,
                    gradient,
                };
                let hit = Physics::new().sweep(&mut dom, &sweep, &Filter::default());
                let hit = hit.unwrap();
                let distance = 8.0 / (1.0 + gradient / 20.0);
                let half = 1.0 + gradient * distance / 20.0;
                let contact = |at: f32| at * 2.0 / (2.0 + half);
                let want = turn.rotation * Vec3::new(contact(x), 1.0, contact(z));
                assert!((hit.distance - distance).abs() < 1e-3, "{}", hit.distance);
                assert!(
                    (hit.position - want).length() < 2e-3,
                    "{gradient} {x},{z}: {} {want}",
                    hit.position
                );
            }
        }
    }
}

#[test]
fn aligned_contacts_keep_their_weight_far_from_a_large_blocks_center() {
    let turn = CFrame::angles(0.4, 0.3, 0.2);
    let mut wrong = Vec::new();
    for yaw in [0.0, std::f32::consts::FRAC_PI_2] {
        for size in [0.05, 1.0, 4.0] {
            for (x, z) in [(300.3, -200.7), (-901.1, 700.9), (511.3, 13.7)] {
                let mut dom = Dom::new();
                let floor = Vec3::new(2048.0, 2.0, 2048.0);
                let target = part_of(&mut dom, "Part", Vec3::ZERO, floor, true);
                set(&mut dom, target, "CFrame", Value::CFrame(turn));
                let sweep = Sweep {
                    shape: CastShape::Block(Vec3::new(size, 2.0, 2.0 * size)),
                    cframe: turn
                        * CFrame::from_position(Vec3::new(x, 10.0, z))
                        * CFrame::angles(0.0, yaw, 0.0),
                    direction: turn.rotation * (Vec3::NEG_Y * 20.0),
                    margin: 0.0,
                    gradient: 0.0,
                };
                let hit = Physics::new()
                    .sweep(&mut dom, &sweep, &Filter::default())
                    .unwrap();
                let (wide, deep) = if yaw == 0.0 {
                    (size, 2.0 * size)
                } else {
                    (2.0 * size, size)
                };
                let weight = |width: f32| 2048.0 / (2048.0 + width);
                let want = turn.rotation * Vec3::new(x * weight(wide), 1.0, z * weight(deep));
                let off = (hit.position - want).length();
                if off > 2e-3 {
                    wrong.push(format!("{yaw} {size} {x},{z}: {off}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn face_cast(target: usize, cast: usize, yaw: f32, tilt: f32) -> Hit {
    let mut dom = Dom::new();
    let turn = if target == 3 {
        CFrame::angles(std::f32::consts::PI, 0.0, 0.0)
    } else {
        CFrame::IDENTITY
    };
    kind_of(&mut dom, target, turn, Vec3::new(4.0, 2.0, 4.0));
    let from = CFrame::from_position(Vec3::new(2.1, 10.0, 0.0)) * CFrame::angles(0.0, yaw, tilt);
    let size = Vec3::splat(2.0);
    let part = kind_of(&mut dom, cast, from, size);
    let sweep = Sweep {
        shape: CastShape::Part { part, size },
        cframe: from,
        direction: Vec3::NEG_Y * 20.0,
        margin: 0.0,
        gradient: 0.0,
    };
    let only = Filter {
        exclude: [part].into_iter().collect(),
        ..Filter::default()
    };
    Physics::new().sweep(&mut dom, &sweep, &only).unwrap()
}

#[test]
fn width_weights_hold_through_quarter_turns_and_stop_at_a_visible_yaw() {
    for quarter in 0..4 {
        let yaw = std::f32::consts::FRAC_PI_2 * quarter as f32;
        for nudge in [0.0, 1e-4] {
            let hit = face_cast(0, 0, yaw + nudge, 0.0);
            let off = (hit.position - Vec3::new(1.4, 1.0, 0.0)).length();
            assert!(off < 1e-3, "{quarter} {nudge}: {}", hit.position);
        }
    }
    let square = 2.1 - 2.0_f32.sqrt();
    let turned = face_cast(0, 0, std::f32::consts::FRAC_PI_4, 0.0).position;
    assert!(turned.x > square && turned.x < 2.0, "{turned}");
    assert!((turned.x - 1.4).abs() > 0.01, "{turned}");
}

const SERVER: Vec3 = Vec3::new(64.0, 2400.0, -64.0);
const CLIENT: Vec3 = Vec3::new(128.0, 2400.0, 64.0);

struct StudioRow {
    target: usize,
    cast: usize,
    size: Vec3,
    base: Vec3,
    turn: [f32; 3],
    from: [f32; 3],
    margin: f32,
    distance: f32,
    position: [f32; 3],
    normal: [f32; 3],
}

impl StudioRow {
    fn block(turn: [f32; 3], from: [f32; 3], distance: f32, position: [f32; 3]) -> Self {
        Self {
            target: 0,
            cast: 0,
            size: Vec3::splat(2.0),
            base: SERVER,
            turn,
            from,
            margin: 0.0,
            distance,
            position,
            normal: [0.0, 1.0, 0.0],
        }
    }

    fn miss(&self) -> Option<String> {
        const PRINTED: f32 = 2.5e-4;
        let base = self.base;
        let mut dom = Dom::new();
        let upright = if self.target == 3 {
            CFrame::angles(std::f32::consts::PI, 0.0, 0.0)
        } else {
            CFrame::IDENTITY
        };
        let at = CFrame::from_position(base) * upright;
        kind_of(&mut dom, self.target, at, Vec3::new(4.0, 2.0, 4.0));
        let [x, y, z] = self.turn;
        let cframe = CFrame {
            position: base + Vec3::from_array(self.from),
            rotation: CFrame::angles(x, y, z).rotation,
        };
        let part = kind_of(&mut dom, self.cast, cframe, self.size);
        let sweep = Sweep {
            shape: CastShape::Part {
                part,
                size: self.size,
            },
            cframe,
            direction: Vec3::NEG_Y * 20.0,
            margin: self.margin,
            gradient: 0.0,
        };
        let only = Filter {
            exclude: [part].into_iter().collect(),
            ..Filter::default()
        };
        let hit = Physics::new().sweep(&mut dom, &sweep, &only).unwrap();
        let position = hit.position - base;
        let near = |a: Vec3, b: [f32; 3]| (a - Vec3::from_array(b)).abs().max_element() < PRINTED;
        let met = (hit.distance - self.distance).abs() < PRINTED
            && near(position, self.position)
            && near(hit.normal, self.normal);
        (!met).then(|| {
            format!(
                "{} on {} at {:?}: {} {position} {}, Studio {} {:?} {:?}",
                self.cast,
                self.target,
                self.from,
                hit.distance,
                hit.normal,
                self.distance,
                self.position,
                self.normal
            )
        })
    }
}

fn assert_met_as_in_studio(rows: &[StudioRow]) {
    let wrong: Vec<_> = rows.iter().filter_map(StudioRow::miss).collect();
    assert!(
        wrong.is_empty(),
        "{} of {}: {wrong:#?}",
        wrong.len(),
        rows.len()
    );
}

#[test]
fn flat_faces_of_every_shape_are_weighted_by_width() {
    let mut rows = Vec::new();
    for (x, z, position) in [
        (0.0, 0.0, [0.0, 1.0, 0.0]),
        (2.1, 0.6, [1.4, 1.0, 0.4]),
        (-1.2, 1.7, [-0.8, 1.0, 1.1333]),
    ] {
        let flat = || StudioRow::block([0.0; 3], [x, 10.0, z], 8.0, position);
        for (target, cast) in [(0, 3), (3, 0), (3, 3), (0, 4)] {
            rows.push(StudioRow {
                target,
                cast,
                ..flat()
            });
        }
        rows.push(StudioRow {
            margin: 0.25,
            distance: 7.75,
            ..flat()
        });
    }
    assert_met_as_in_studio(&rows);
}

#[test]
fn an_edge_resting_askew_on_a_face_meets_it_where_studio_reports() {
    assert_met_as_in_studio(
        &[
            (-1.5, [-1.0857, 1.0, 1.1574]),
            (-1.0, [-0.6908, 1.0, 1.0553]),
            (-0.5, [-0.5722, 1.0, 0.6849]),
            (0.0, [-0.2042, 1.0, 0.5567]),
            (0.5, [0.1638, 1.0, 0.4285]),
            (1.0, [0.5318, 1.0, 0.3004]),
            (1.5, [0.8998, 1.0, 0.1722]),
            (2.0, [1.2679, 1.0, 0.044]),
            (2.5, [1.6359, 1.0, -0.0842]),
        ]
        .map(|(x, position)| StudioRow::block([0.0, 0.8, 0.5], [x, 10.0, 0.2], 7.643, position)),
    );
}

#[test]
fn a_yawed_face_meets_a_face_where_studio_reports() {
    assert_met_as_in_studio(
        &[
            (1e-4, [1.4, 1.0, 0.4]),
            (1e-3, [1.3999, 1.0, 0.4005]),
            (1e-2, [1.3987, 1.0, 0.4047]),
            (0.1, [1.3874, 1.0, 0.4469]),
            (0.3, [1.3669, 1.0, 0.5427]),
            (0.6, [1.3478, 1.0, 0.6941]),
        ]
        .map(|(yaw, position)| StudioRow::block([0.0, yaw, 0.0], [2.1, 10.0, 0.6], 8.0, position)),
    );
}

#[test]
fn crossing_edges_meet_where_studio_reports() {
    let crossing = |x, y, z| StudioRow {
        base: CLIENT,
        normal: [0.783, 0.622, 0.0],
        ..StudioRow::block([0.4, 0.3, 0.2], [x, 10.0, y], 8.0176, [2.0, 1.0, z])
    };
    assert_met_as_in_studio(&[
        crossing(2.9, 0.0, -0.2338),
        crossing(2.9, 0.5, 0.1314),
        crossing(2.9, 1.0, 0.4967),
    ]);
}

#[test]
fn a_rim_crossing_an_edge_meets_it_where_studio_reports() {
    let rim = |turn, x, distance, z, normal| StudioRow {
        cast: 2,
        size: Vec3::new(1.0, 3.0, 3.0),
        normal,
        ..StudioRow::block(turn, [x, 10.0, 0.3], distance, [2.0, 1.0, z])
    };
    assert_met_as_in_studio(&[
        rim([0.4, 0.3, 0.2], 2.5, 8.1156, -0.91, [0.9228, 0.3853, 0.0]),
        rim(
            [0.9, 0.5, 0.3],
            2.2,
            8.2519,
            -1.0748,
            [0.8277, 0.5612, -1e-4],
        ),
        rim([0.9, 0.5, 0.3], 2.5, 8.7064, -1.1573, [0.8382, 0.5454, 0.0]),
    ]);
}

#[test]
fn a_tilted_block_is_met_at_its_lowest_edge() {
    let hit = face_cast(0, 0, 0.0, 0.2);
    let low = CFrame::angles(0.0, 0.0, 0.2).rotation * Vec3::new(-1.0, -1.0, 0.0);
    let want = Vec3::new(2.1 + low.x, 1.0, 0.0);
    let off = (hit.position - want).length();
    assert!(off < 1e-3, "{} {want}", hit.position);
}

fn assert_met_along_an_edge(at: Vec3, turn: CFrame, rows: &[(Vec3, Vec3, f32, f32)]) {
    let placed = CFrame::from_position(at) * turn;
    let mut wrong = Vec::new();
    for &(target, size, z, want) in rows {
        let mut dom = Dom::new();
        let part = part_of(&mut dom, "Part", at, target, true);
        set(&mut dom, part, "CFrame", Value::CFrame(placed));
        let x = target.x * 0.5;
        let sweep = Sweep {
            shape: CastShape::Block(size),
            cframe: placed
                * CFrame::from_position(Vec3::new(x + 0.9, 10.0, z))
                * CFrame::angles(0.0, 0.0, 0.5),
            direction: turn.rotation * (Vec3::NEG_Y * 20.0),
            margin: 0.0,
            gradient: 0.0,
        };
        let hit = Physics::new()
            .sweep(&mut dom, &sweep, &Filter::default())
            .unwrap();
        let want = turn.rotation * Vec3::new(x, target.y * 0.5, want);
        let met = hit.position - at;
        if (met - want).length() > 1e-3 {
            wrong.push(format!("{target} {size} {z}: {met} {want}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const FLOOR: Vec3 = Vec3::new(4.0, 2.0, 4.0);
const CUBE: Vec3 = Vec3::splat(2.0);
const EDGES: [(Vec3, Vec3, f32, f32); 10] = [
    (FLOOR, CUBE, 0.0, 0.0),
    (FLOOR, CUBE, 0.75, 0.5),
    (FLOOR, CUBE, 1.5, 1.0),
    (FLOOR, CUBE, 2.5, 1.6667),
    (FLOOR, Vec3::new(2.0, 2.0, 1.0), 0.75, 0.6),
    (Vec3::new(4.0, 2.0, 8.0), CUBE, 0.3, 0.24),
    (Vec3::new(8.0, 2.0, 4.0), CUBE, 0.3, 0.2),
    (Vec3::new(4.0, 2.0, 2.0), CUBE, 0.3, 0.15),
    (Vec3::new(4.0, 4.0, 4.0), CUBE, 0.3, 0.2),
    (Vec3::new(4.0, 2.0, 1.0), CUBE, 0.3, 0.1),
];

#[test]
fn a_face_met_along_an_edge_is_weighted_by_both_lengths() {
    let long = [
        (FLOOR, Vec3::new(2.0, 2.0, 4.0), 0.75, 0.375),
        (FLOOR, Vec3::new(2.0, 2.0, 8.0), 2.0, 0.6667),
    ];
    assert_met_along_an_edge(SERVER, CFrame::IDENTITY, &EDGES);
    assert_met_along_an_edge(SERVER, CFrame::IDENTITY, &long);
}

#[test]
fn a_turned_face_met_along_an_edge_is_weighted_by_both_lengths() {
    assert_met_along_an_edge(Vec3::ZERO, CFrame::angles(0.4, 0.3, 0.2), &EDGES);
}

#[test]
fn crossing_edges_are_reported_where_they_cross() {
    let mut dom = Dom::new();
    part_of(&mut dom, "Part", Vec3::ZERO, Vec3::new(4.0, 2.0, 4.0), true);
    let turn = CFrame::angles(0.4, 0.3, 0.2);
    let sweep = Sweep {
        cframe: CFrame::from_position(Vec3::new(2.9, 10.0, 0.0)) * turn,
        ..block_down(0.0, 0.0, 2.0, 0.0)
    };
    let hit = Physics::new()
        .sweep(&mut dom, &sweep, &Filter::default())
        .unwrap();
    let corner = |z: f32| turn.rotation * Vec3::new(-1.0, -1.0, z) + Vec3::X * 2.9;
    let (near, far) = (corner(-1.0), corner(1.0));
    let crossing = near.lerp(far, (2.0 - near.x) / (far.x - near.x));
    let want = Vec3::new(2.0, 1.0, crossing.z);
    assert!(
        (hit.position - want).length() < 1e-3,
        "{} {want}",
        hit.position
    );
    assert!((hit.distance - (9.0 + crossing.y)).abs() < 1e-3);
    let normal = (far - near).cross(Vec3::NEG_Z).normalize();
    assert!(
        (hit.normal - normal).length() < 1e-3,
        "{} {normal}",
        hit.normal
    );
}

#[test]
fn a_rim_crossing_an_edge_is_reported_square_to_both() {
    let axes = |x, y, z| CFrame {
        position: Vec3::ZERO,
        rotation: glam::Mat3::from_cols(x, y, z),
    };
    let target_turn = axes(
        Vec3::new(0.884_348_2, -0.332_037_8, -0.328_145_1),
        Vec3::new(0.364_019_42, 0.050_404_854, 0.930_026_5),
        Vec3::new(-0.292_263_84, -0.941_918_43, 0.165_443_64),
    );
    let cast_turn = axes(
        Vec3::new(0.272_263_65, 0.760_597_77, 0.589_375_56),
        Vec3::new(-0.669_340_6, 0.589_743_6, -0.451_868_95),
        Vec3::new(-0.691_271, -0.271_465_5, 0.669_664_74),
    );
    let mut dom = Dom::new();
    kind_of(&mut dom, 4, target_turn, Vec3::new(2.6875, 2.75, 4.4375));
    let from = CFrame::from_position(Vec3::new(1.6875, 12.0, 0.75)) * cast_turn;
    let size = Vec3::new(0.5, 2.8125, 1.9375);
    let part = kind_of(&mut dom, 2, from, size);
    let sweep = Sweep {
        shape: CastShape::Part { part, size },
        cframe: from,
        direction: Vec3::new(-2.0, -24.0, -1.125),
        margin: 0.0,
        gradient: -1.0,
    };
    let hit = Physics::new()
        .sweep(&mut dom, &sweep, &Filter::default())
        .unwrap();
    let want = Vec3::new(-0.1918, 0.6906, 0.6974);
    assert!((hit.distance - 9.982_795).abs() < 1e-3, "{}", hit.distance);
    assert!((hit.normal - want).length() < 2e-4, "{} {want}", hit.normal);
}

fn block_down(x: f32, y: f32, size: f32, gradient: f32) -> Sweep {
    Sweep {
        shape: CastShape::Block(Vec3::splat(size)),
        cframe: CFrame::from_position(Vec3::new(x, y, 0.0)),
        direction: Vec3::NEG_Y * 20.0,
        margin: 0.0,
        gradient,
    }
}

fn cuboid(min: Vec3, max: Vec3) -> Hull {
    let positions = (0..8)
        .map(|i| {
            let pick = |bit, low, high| if i & bit == 0 { low } else { high };
            [
                pick(4, min.x, max.x),
                pick(2, min.y, max.y),
                pick(1, min.z, max.z),
            ]
        })
        .collect();
    let indices = vec![
        0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4,
        1, 5, 7, 1, 7, 3,
    ];
    Hull { positions, indices }
}

fn split_union(dom: &mut Dom) -> InstanceId {
    let id = part_of(
        dom,
        "UnionOperation",
        Vec3::ZERO,
        Vec3::new(6.0, 4.0, 2.0),
        true,
    );
    set(dom, id, "InitialSize", v3(6.0, 2.0, 2.0));
    let hulls = [
        cuboid(Vec3::new(-3.0, -1.0, -1.0), Vec3::new(-1.0, 1.0, 1.0)),
        cuboid(Vec3::new(1.0, -1.0, -1.0), Vec3::new(3.0, 1.0, 1.0)),
    ];
    let blob = rook_content::decode::mesh::union::physics::encode(&hulls);
    set(
        dom,
        id,
        "PhysicalConfigData",
        Value::BinaryString(blob.into()),
    );
    id
}

fn assert_floor_hit(hit: Hit, distance: f32, height: f32) {
    assert!(
        (hit.distance - distance).abs() < 2e-3,
        "{} {distance}",
        hit.distance
    );
    assert!((hit.position.y - height).abs() < 2e-3, "{}", hit.position);
    assert!(hit.normal.y > 0.9999, "{}", hit.normal);
}

#[test]
fn growing_casts_meet_scaled_saved_hulls_in_both_worlds() {
    let mut dom = Dom::new();
    let union = split_union(&mut dom);
    let storage = dom.get_service("ReplicatedStorage").unwrap();
    let model = child(&mut dom, "WorldModel", storage, &[]);
    let mut physics = Physics::new();
    let all = Filter::default();
    for in_model in [false, true] {
        if in_model {
            dom.set_parent(union, Some(model)).unwrap();
        }
        let mut cast = |x, size, gradient| {
            let sweep = block_down(x, 10.0, size, gradient);
            if in_model {
                physics.model_sweep(&mut dom, model, &sweep, &all)
            } else {
                physics.sweep(&mut dom, &sweep, &all)
            }
        };
        for gradient in [-1.0, -0.5, 0.0, 0.5] {
            let hit = cast(2.0, 2.0, gradient).unwrap();
            assert_floor_hit(hit, 7.0 / (1.0 + gradient / 20.0), 2.0);
        }
        assert!(cast(0.0, 1.5, 0.0).is_none());
        assert!(cast(0.0, 1.5, -0.5).is_none());
        let grown = cast(0.0, 1.5, 1.0).unwrap();
        assert!(
            (grown.distance - 7.25 / 1.0375).abs() < 2e-3,
            "{}",
            grown.distance
        );
    }
}

#[test]
fn growing_casts_meet_terrain() {
    use glam::IVec3;
    use rook_terrain::{Grid, TerrainMaterial, Voxel};
    let mut grid = Grid::new();
    for x in 17..=32 {
        for z in -8..=7 {
            grid.set(
                IVec3::new(x, 10, z),
                Voxel::new(TerrainMaterial::Grass, 255),
            );
        }
    }
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    let bytes = Value::BinaryString(BinaryString::from(grid.encode()));
    set(&mut dom, terrain, "SmoothGrid", bytes);
    dom.set_parent(terrain, Some(ws)).unwrap();
    let mut physics = Physics::new();
    let all = Filter::default();
    let over = Vec3::new(102.0, 60.0, 0.0);
    let ground = physics
        .raycast(&mut dom, over, Vec3::NEG_Y * 30.0, &all)
        .unwrap()
        .position
        .y;
    for gradient in [-1.0, -0.5, 0.5] {
        let sweep = block_down(over.x, ground + 10.0, 2.0, gradient);
        let hit = physics.sweep(&mut dom, &sweep, &all).unwrap();
        assert_eq!(hit.part, terrain);
        assert_floor_hit(hit, 9.0 / (1.0 + gradient / 20.0), ground);
    }
    let above = Vec3::new(102.0, ground + 14.0, 2.0);
    let wedge = kind_of(&mut dom, 3, CFrame::from_position(above), Vec3::splat(4.0));
    let shape = CastShape::Part {
        part: wedge,
        size: Vec3::splat(4.0),
    };
    let sweep = Sweep::new(shape, CFrame::from_position(above), Vec3::NEG_Y * 40.0);
    let mut filter = Filter::default();
    filter.instances.insert(terrain);
    filter.include = true;
    let hit = physics.sweep(&mut dom, &sweep, &filter).unwrap();
    assert!((hit.normal - Vec3::Y).length() < 1e-3, "{:?}", hit.normal);
    let under = Vec3::new(above.x, ground, above.z);
    assert!((hit.position - under).length() < 1e-2, "{:?}", hit.position);
}

#[test]
fn a_part_buried_in_terrain_is_listed_only_if_it_collides() {
    use glam::IVec3;
    use rook_terrain::{Grid, TerrainMaterial, Voxel};
    let mut grid = Grid::new();
    for x in 17..=32 {
        for y in 7..=10 {
            for z in -8..=7 {
                grid.set(IVec3::new(x, y, z), Voxel::new(TerrainMaterial::Grass, 255));
            }
        }
    }
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    let bytes = Value::BinaryString(BinaryString::from(grid.encode()));
    set(&mut dom, terrain, "SmoothGrid", bytes);
    dom.set_parent(terrain, Some(ws)).unwrap();
    let buried = block(&mut dom, Vec3::new(98.0, 36.0, 2.0), true);
    let mut physics = Physics::new();
    assert_eq!(
        physics.touching_parts(&mut dom, buried, false),
        vec![terrain]
    );
    set(&mut dom, buried, "CanCollide", Value::Bool(false));
    assert!(physics.touching_parts(&mut dom, buried, false).is_empty());
}

#[test]
fn contact_depth_is_measured_across_shapes_and_turns() {
    let mut rng = Rng(3);
    for n in 0..240 {
        let kind = [0, 1, 3][n % 3];
        let turn = if n % 2 == 0 {
            CFrame::IDENTITY
        } else {
            rng.turn()
        };
        let depth = [1.0 / 128.0, 1.0 / 16.0, 0.25][(n / 6) % 3];
        let at = Vec3::new(rng.grid(-2.0, 2.0), 2.0 - depth, rng.grid(-2.0, 2.0));
        let mut dom = Dom::new();
        let base = kind_of(&mut dom, 0, turn, Vec3::new(8.0, 2.0, 8.0));
        let on = turn * CFrame::from_position(at);
        let other = kind_of(&mut dom, kind, on, Vec3::splat(2.0));
        let mut physics = Physics::new();
        for part in [base, other] {
            let mut touches =
                |ignored| physics.are_parts_touching_others(&mut dom, None, &[part], Some(ignored));
            assert!(touches(depth - 2e-4), "#{n} {depth}");
            assert!(!touches(depth + 2e-4), "#{n} {depth}");
        }
    }
}

fn weightless() -> Dom {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    dom
}

fn moving(dom: &Dom, part: InstanceId) -> [Vec3; 2] {
    ["AssemblyLinearVelocity", "AssemblyAngularVelocity"]
        .map(|name| dom.vector3_property(part, name).unwrap())
}

fn weld(dom: &mut Dom, a: InstanceId, b: InstanceId) {
    child(
        dom,
        "WeldConstraint",
        a,
        &[
            ("Part0", Value::Ref(Some(a.to_ref()))),
            ("Part1", Value::Ref(Some(b.to_ref()))),
        ],
    );
}

#[test]
fn an_off_center_impulse_turns_a_welded_assembly() {
    let mut rng = Rng(11);
    for _ in 0..40 {
        let mut dom = weightless();
        let turn = rng.turn();
        let at = |x| turn * CFrame::from_position(Vec3::X * x);
        let a = kind_of(&mut dom, 0, at(-2.0), Vec3::splat(2.0));
        let b = kind_of(&mut dom, 0, at(2.0), Vec3::splat(2.0));
        for part in [a, b] {
            set(&mut dom, part, "Anchored", Value::Bool(false));
        }
        weld(&mut dom, a, b);
        let mut physics = Physics::new();
        let mass = physics.part_mass(&dom, a);
        let up = turn.rotation * Vec3::Y;
        let push = Impulse::AtPosition(up * mass * 0.2, at(2.0).position);
        physics.apply_impulse(&mut dom, a, push);
        assert_eq!(moving(&dom, b), [Vec3::ZERO; 2]);
        run(&mut physics, &mut dom, 1.0 / 60.0);
        let inertia = 2.0 * mass * (8.0 / 12.0 + 4.0);
        let spin = 0.4 * mass / inertia * 0.95_f32.powf(1.0 / 60.0);
        for part in [a, b] {
            let [linear, angular] = moving(&dom, part);
            assert!((linear - up * 0.1).length() < 1e-5, "{linear}");
            let want = turn.rotation * Vec3::Z * spin;
            assert!((angular - want).length() < 1e-4, "{angular} {want}");
        }
    }
}

#[test]
fn an_impulse_outlasts_changes_made_before_the_next_step() {
    let decay = 0.95_f32.powf(1.0 / 60.0);
    for warm in [false, true] {
        for change in [
            "none",
            "size",
            "move",
            "weld",
            "collide",
            "massless",
            "twice",
            "short frame",
            "linear",
            "angular",
            "anchor",
        ] {
            let mut dom = weightless();
            let far = block(&mut dom, Vec3::X * 6.0, false);
            let part = block(&mut dom, Vec3::ZERO, false);
            let mut physics = Physics::new();
            if warm {
                run(&mut physics, &mut dom, 0.1);
            }
            let mass = physics.part_mass(&dom, part);
            let spin = Vec3::Y * mass * (8.0 / 12.0);
            physics.apply_impulse(&mut dom, part, Impulse::Linear(Vec3::X * mass));
            physics.apply_impulse(&mut dom, part, Impulse::Angular(spin));
            let mut want = [Vec3::X, Vec3::Y * decay];
            match change {
                "size" => set(&mut dom, part, "Size", v3(2.0, 2.0, 2.5)),
                "move" => {
                    let up = CFrame::from_position(Vec3::Y * 5.0);
                    set(&mut dom, part, "CFrame", Value::CFrame(up));
                }
                "weld" => {
                    set(&mut dom, far, "Size", v3(1.0, 1.0, 1.0));
                    weld(&mut dom, part, far);
                    want[0] *= 8.0 / 9.0;
                    want[1] *= (8.0 / 12.0) / (8.0 / 12.0 + 1.0 / 48.0 + 36.0 / 9.0);
                }
                "collide" => set(&mut dom, part, "CanCollide", Value::Bool(false)),
                "massless" => set(&mut dom, part, "Massless", Value::Bool(true)),
                "twice" => {
                    set(&mut dom, part, "Size", v3(2.0, 2.0, 2.5));
                    physics.sync(&mut dom);
                    set(&mut dom, part, "Size", v3(2.0, 2.0, 3.0));
                }
                "short frame" => {
                    physics.sync(&mut dom);
                    physics.step(1e-4);
                    physics.write_back(&mut dom);
                    set(&mut dom, part, "Size", v3(2.0, 2.0, 2.5));
                }
                "linear" => {
                    set_velocity(&mut dom, part, "AssemblyLinearVelocity", Vec3::Z).unwrap();
                    want[0] += Vec3::Z;
                }
                "angular" => {
                    set_velocity(&mut dom, part, "AssemblyAngularVelocity", Vec3::Z).unwrap();
                    want[1] += Vec3::Z * decay;
                }
                "anchor" => {
                    set(&mut dom, part, "Anchored", Value::Bool(true));
                    want = [Vec3::ZERO; 2];
                }
                _ => {}
            }
            if matches!(change, "size" | "twice" | "short frame") {
                let depth = if change == "twice" { 3.0 } else { 2.5 };
                want[0] *= 2.0 / depth;
                want[1] *= 16.0 / (depth * (4.0 + depth * depth));
            }
            assert_eq!(moving(&dom, part)[0].x, 0.0);
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let got = moving(&dom, part);
            for (got, want) in got.into_iter().zip(want) {
                assert!(
                    (got - want).length() < 1e-3,
                    "{change} warm={warm}: {got} {want}"
                );
            }
            set(&mut dom, part, "Size", v3(2.0, 2.0, 2.25));
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let after = moving(&dom, part)[0];
            assert!((after - want[0]).length() < 1e-3, "{change}: {after}");
        }
    }
}
