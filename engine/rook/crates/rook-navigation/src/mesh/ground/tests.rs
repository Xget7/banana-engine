use glam::{Affine3A, Quat, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_physics::{Physics, TerrainChunk};
use rook_terrain::TerrainMaterial;
use rook_terrain::grid::edit::Shape;
use rook_types::{CFrame, Value, Vector3};

use crate::geometry::NavSnapshot;
use crate::mesh::{self, MeshCache, Pins};
use crate::search::{self, Route};
use crate::{Action, Agent, JUMP};

struct Ground {
    dom: Dom,
    physics: Physics,
    chunks: Vec<TerrainChunk>,
}

impl Ground {
    fn new(shapes: &[(Shape, TerrainMaterial)]) -> Self {
        let mut dom = Dom::new();
        let workspace = dom.get_service("Workspace").unwrap();
        let terrain = dom.create_by_name("Terrain").unwrap();
        dom.set_name(terrain, "Terrain".to_string()).unwrap();
        dom.set_parent(terrain, Some(workspace)).unwrap();
        let mut ground = Self {
            dom,
            physics: Physics::default(),
            chunks: Vec::new(),
        };
        ground.fill(shapes);
        ground
    }

    fn fill(&mut self, shapes: &[(Shape, TerrainMaterial)]) {
        let workspace = self.dom.get_service("Workspace").unwrap();
        let terrain = self.dom.children(workspace)[0];
        for (shape, material) in shapes {
            (self.physics)
                .edit_terrain(&mut self.dom, terrain, |grid| {
                    ((), grid.fill(shape, *material))
                })
                .expect("Workspace's Terrain");
        }
        self.physics.write_terrain(&mut self.dom);
        let reach = Vec3::splat(64.0);
        self.chunks = self.physics.terrain_chunks(&mut self.dom, -reach, reach);
    }

    fn route(&self, finish: Vec3, agent: &Agent) -> Option<Route> {
        self.kept_route(&MeshCache::default(), finish, agent)
    }

    fn kept_route(&self, cache: &MeshCache, finish: Vec3, agent: &Agent) -> Option<Route> {
        self.pinned_route(cache, &mut Pins::default(), (START, finish), agent)
    }

    fn part(&mut self, center: Vec3, size: Vec3, yaw: f32) -> InstanceId {
        let workspace = self.dom.get_service("Workspace").unwrap();
        let part = self.dom.create_by_name("Part").unwrap();
        let pose = CFrame {
            position: center,
            ..CFrame::angles(0.0, yaw, 0.0)
        };
        for (name, value) in [
            ("Size", Value::Vector3(Vector3(size))),
            ("CFrame", Value::CFrame(pose)),
            ("Anchored", Value::Bool(true)),
        ] {
            self.dom.set_property_by_name(part, name, value).unwrap();
        }
        self.dom.set_parent(part, Some(workspace)).unwrap();
        part
    }

    fn pinned_route(
        &self,
        cache: &MeshCache,
        pins: &mut Pins,
        (start, finish): (Vec3, Vec3),
        agent: &Agent,
    ) -> Option<Route> {
        let snapshot = NavSnapshot::capture(&self.dom);
        loop {
            let found = cache.attempt(pins, || {
                search::find_path_snapshot(
                    &snapshot,
                    start,
                    finish,
                    agent,
                    agent.height,
                    cache,
                    &self.chunks,
                )
            });
            match found {
                Ok(route) => return route,
                Err(mut work) => while !cache.advance(&mut work, pins).0 {},
            }
        }
    }
}

impl Ground {
    fn blocked(&self, route: &Route, agent: &Agent) -> Vec<bool> {
        let snapshot = NavSnapshot::capture(&self.dom);
        let (cache, mut pins) = (MeshCache::default(), Pins::default());
        loop {
            let found = cache.attempt(&mut pins, || {
                mesh::ground_blocked(
                    &cache,
                    &snapshot,
                    &self.chunks,
                    &route.points,
                    &route.actions,
                    agent,
                )
            });
            match found {
                Ok(blocked) => return blocked,
                Err(mut work) => while !cache.advance(&mut work, &mut pins).0 {},
            }
        }
    }
}

fn block(low: [f32; 3], high: [f32; 3]) -> Shape {
    let (low, high) = (Vec3::from(low), Vec3::from(high));
    Shape::Block {
        pose: Affine3A::from_translation((low + high) / 2.0),
        size: high - low,
    }
}

fn floor(extra: &[(Shape, TerrainMaterial)]) -> Vec<(Shape, TerrainMaterial)> {
    let mut shapes = vec![(
        block([-32.0, -8.0, -12.0], [32.0, 0.0, 12.0]),
        TerrainMaterial::Grass,
    )];
    shapes.extend_from_slice(extra);
    shapes
}

fn trench(width: f32) -> (Shape, TerrainMaterial) {
    (
        block([0.0, -12.0, -16.0], [width, 4.0, 16.0]),
        TerrainMaterial::Air,
    )
}

fn agent(jumping: bool) -> Agent {
    Agent {
        can_jump: jumping,
        waypoint_spacing: f32::INFINITY,
        ..Agent::default()
    }
}

fn jumps(route: &Route) -> usize {
    (route.actions.iter())
        .filter(|action| **action == Action::Jump)
        .count()
}

const START: Vec3 = Vec3::new(-24.0, 3.0, 0.0);
const ACROSS: Vec3 = Vec3::new(24.0, 3.0, 0.0);

#[test]
fn a_jumping_agent_crosses_a_terrain_trench_from_behind_its_edge() {
    let ground = Ground::new(&floor(&[trench(4.0)]));
    assert!(ground.route(ACROSS, &agent(false)).is_none());
    for radius in [2.0, 4.0] {
        let body = Agent {
            radius,
            radius_explicit: true,
            ..agent(true)
        };
        let route = ground.route(ACROSS, &body).expect("a route");
        assert_eq!(jumps(&route), 1);
        let landing = (route.actions.iter())
            .position(|action| *action == Action::Jump)
            .unwrap();
        let takeoff = route.points[landing - 1];
        assert!(
            takeoff.x <= -radius,
            "radius {radius} takes off at {takeoff}"
        );
        assert!(route.points[landing].x >= 4.0, "{}", route.points[landing]);
        assert!(!ground.blocked(&route, &body).contains(&true));
    }
}

#[test]
fn kept_jump_links_follow_terrain_parts_and_radius() {
    let mut ground = Ground::new(&floor(&[trench(4.0)]));
    let cache = MeshCache::default();
    let wide = Agent {
        radius: 4.0,
        radius_explicit: true,
        ..agent(true)
    };
    let takeoff = |ground: &Ground, body: &Agent| {
        let route = ground.kept_route(&cache, ACROSS, body)?;
        let landing = (route.actions.iter()).position(|action| *action == Action::Jump)?;
        Some(route.points[landing - 1].x)
    };
    let near = takeoff(&ground, &agent(true)).expect("a jump");
    assert!(takeoff(&ground, &wide).expect("a jump") < near);

    let roof = ground.part(Vec3::new(2.0, 9.0, 0.0), Vec3::new(28.0, 2.0, 32.0), 0.0);
    assert_eq!(takeoff(&ground, &agent(true)), None, "under a part");
    ground.dom.destroy(roof).unwrap();
    assert_eq!(takeoff(&ground, &agent(true)), Some(near));

    ground.fill(&[trench(16.0)]);
    assert_eq!(takeoff(&ground, &agent(true)), None, "after digging");
}

#[test]
fn a_tilted_bar_over_only_the_gap_refuses_the_jump() {
    let mut ground = Ground::new(&floor(&[trench(4.0)]));
    let bar = ground.part(Vec3::new(2.0, 9.0, 0.0), Vec3::new(1.0, 2.0, 40.0), 0.0);
    let tilted = CFrame {
        position: Vec3::new(2.0, 9.0, 0.0),
        ..CFrame::angles(0.05, 0.0, 0.0)
    };
    ground
        .dom
        .set_property_by_name(bar, "CFrame", Value::CFrame(tilted))
        .unwrap();
    assert!(ground.route(ACROSS, &agent(true)).is_none());
}

#[test]
fn a_jump_path_is_blocked_by_what_rises_into_its_gap() {
    let rows: [fn(&mut Ground); 2] = [
        |ground| {
            ground.fill(&[(
                block([0.0, -8.0, -16.0], [4.0, 16.0, 16.0]),
                TerrainMaterial::Rock,
            )]);
        },
        |ground| {
            ground.part(Vec3::new(2.0, 8.0, 0.0), Vec3::new(2.0, 16.0, 32.0), 0.0);
        },
    ];
    for (row, raise) in rows.into_iter().enumerate() {
        let mut ground = Ground::new(&floor(&[trench(4.0)]));
        let route = ground.route(ACROSS, &agent(true)).expect("a route");
        let landing = (route.actions.iter())
            .position(|action| *action == Action::Jump)
            .unwrap();
        assert!(!ground.blocked(&route, &agent(true)).contains(&true));
        raise(&mut ground);
        assert!(ground.blocked(&route, &agent(true))[landing], "row {row}");
    }
}

#[test]
fn a_reused_older_grid_still_refuses_a_jump_under_a_new_part() {
    let mut ground = Ground::new(&floor(&[trench(4.0)]));
    let (cache, mut pins) = (MeshCache::default(), Pins::default());
    let mut found = |ground: &Ground| {
        let route = ground.pinned_route(&cache, &mut pins, (START, ACROSS), &agent(true));
        (route.is_some(), cache.rasters())
    };
    assert!(found(&ground).0);
    let aside = Vec3::new(-28.0, 20.0, 10.0);
    for turn in 0..3 {
        ground.part(aside + Vec3::Y * 4.0 * turn as f32, Vec3::splat(1.0), 0.0);
        assert!(found(&ground).0, "turn {turn}");
    }
    let rasters = found(&ground).1;
    let roof = ground.part(Vec3::new(2.0, 9.0, 0.0), Vec3::new(28.0, 2.0, 32.0), 0.0);
    assert_eq!(found(&ground), (false, rasters), "under a part, older grid");
    ground.dom.destroy(roof).unwrap();
    assert_eq!(found(&ground), (true, rasters), "part removed, older grid");
    ground.fill(&[trench(16.0)]);
    assert!(!found(&ground).0, "after digging");
}

#[test]
fn a_terrain_jump_is_refused_outside_what_parts_allow() {
    let refused = |name: &str| Agent {
        costs: [(name.to_string(), f32::INFINITY)].into_iter().collect(),
        ..agent(true)
    };
    let rock = TerrainMaterial::Rock;
    let rows = [
        ("a wider gap", floor(&[trench(16.0)]), agent(true)),
        (
            "a low ceiling",
            floor(&[
                trench(4.0),
                (block([-12.0, 8.0, -16.0], [16.0, 12.0, 16.0]), rock),
            ]),
            agent(true),
        ),
        (
            "a rise above a jump",
            floor(&[(block([0.0, 0.0, -16.0], [32.0, 16.0, 16.0]), rock)]),
            agent(true),
        ),
        (
            "a refused landing",
            floor(&[
                trench(4.0),
                (
                    block([4.0, -8.0, -16.0], [16.0, 0.0, 16.0]),
                    TerrainMaterial::Sand,
                ),
            ]),
            refused("Sand"),
        ),
        ("a refused jump", floor(&[trench(4.0)]), refused(JUMP)),
    ];
    for (name, shapes, body) in rows {
        let finish = if name == "a rise above a jump" {
            Vec3::new(24.0, 19.0, 0.0)
        } else {
            ACROSS
        };
        assert!(
            Ground::new(&shapes).route(finish, &body).is_none(),
            "{name}"
        );
    }
}

#[test]
fn jumping_changes_no_route_that_walking_finds() {
    let rock = TerrainMaterial::Rock;
    let shapes = [
        floor(&[]),
        floor(&[(block([-4.0, 0.0, -12.0], [4.0, 16.0, 4.0]), rock)]),
    ];
    for shapes in shapes {
        let ground = Ground::new(&shapes);
        let walked = ground.route(ACROSS, &agent(false)).expect("a walked route");
        let jumping = ground.route(ACROSS, &agent(true)).expect("a route");
        assert_eq!(jumping.points, walked.points);
        assert_eq!(jumping.actions, walked.actions);
    }
}

fn wedge(height: f32, run: f32) -> Vec<(Shape, TerrainMaterial)> {
    let grass = TerrainMaterial::Grass;
    floor(&[
        (block([8.0, 0.0, -12.0], [32.0, height, 12.0]), grass),
        (
            Shape::Wedge {
                pose: Affine3A::from_rotation_translation(
                    Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    Vec3::new(8.0 - run / 2.0, height / 2.0, 0.0),
                ),
                size: Vec3::new(24.0, height, run),
            },
            grass,
        ),
    ])
}

#[test]
fn no_jump_up_a_wedge_rises_more_than_a_jump() {
    for (height, run) in [(16.0, 12.0), (24.0, 18.09)] {
        let top = Vec3::new(24.0, height + 3.0, 0.0);
        let ground = Ground::new(&wedge(height, run));
        let route = ground.route(top, &agent(true)).expect("a route");
        assert!(jumps(&route) > 0, "height {height}");
        assert!(!ground.blocked(&route, &agent(true)).contains(&true));
        let tops: Vec<f32> = (route.supports.iter())
            .map(|support| support.expect("a surface under the waypoint").top)
            .collect();
        for (pair, action) in tops.windows(2).zip(&route.actions[1..]) {
            let rise = (pair[1] - pair[0]).abs();
            assert!(
                *action != Action::Jump || rise <= 6.0,
                "height {height} run {run} jumps {rise} to {}",
                pair[1]
            );
        }
    }
}

#[test]
fn a_jumping_agent_climbs_any_upward_face_it_has_the_rise_and_room_for() {
    let run = |height: f32, degrees: f32| height / degrees.to_radians().tan();
    let refused = |name: &str| Agent {
        costs: [(name.to_string(), f32::INFINITY)].into_iter().collect(),
        ..agent(true)
    };
    let wide = Agent {
        radius: 8.0,
        radius_explicit: true,
        ..agent(true)
    };
    let rows = [
        ("run 8", 16.0, 8.0, agent(true), true),
        ("h16 72 degrees", 16.0, run(16.0, 72.0), agent(true), false),
        ("h24 60 degrees", 24.0, run(24.0, 60.0), agent(true), true),
        ("h16 70 degrees", 16.0, run(16.0, 70.0), agent(true), true),
        ("without jumping", 16.0, 8.0, agent(false), false),
        ("refused jump", 16.0, 8.0, refused(JUMP), false),
        ("refused material", 16.0, 8.0, refused("Grass"), false),
        ("too wide", 16.0, 8.0, wide, false),
    ];
    for (name, height, run, body, found) in rows {
        let ground = Ground::new(&wedge(height, run));
        let top = Vec3::new(24.0, height + 3.0, 0.0);
        let route = ground.route(top, &body);
        assert_eq!(route.is_some(), found, "{name}");
        if let Some(route) = route {
            assert!(jumps(&route) > 0, "{name}");
            assert!(!ground.blocked(&route, &body).contains(&true), "{name}");
        }
    }
}

impl Ground {
    fn ramp(degrees: f32) -> (Self, Vec3) {
        let height = 10.0_f32;
        let run = height / degrees.to_radians().tan();
        let mut ground = Ground::new(&[]);
        ground.part(Vec3::new(-8.0, -0.5, 0.0), Vec3::new(16.0, 1.0, 16.0), 0.0);
        ground.part(
            Vec3::new(run + 8.0, (height - 1.0) / 2.0, 0.0),
            Vec3::new(16.0, height + 1.0, 16.0),
            0.0,
        );
        let wedge = ground.part(
            Vec3::new(run / 2.0, height / 2.0, 0.0),
            Vec3::new(16.0, height, run),
            std::f32::consts::FRAC_PI_2,
        );
        (ground.dom)
            .set_property_by_name(wedge, "Shape", Value::Enum(3))
            .unwrap();
        (ground, Vec3::new(run + 10.0, height + 3.0, 0.0))
    }

    fn ramp_route(&self, finish: Vec3, agent: &Agent) -> Option<Route> {
        let ends = (Vec3::new(-10.0, 3.0, 0.0), finish);
        self.pinned_route(&MeshCache::default(), &mut Pins::default(), ends, agent)
    }
}

#[test]
fn a_part_wedge_is_walked_and_climbed_only_within_the_measured_slopes() {
    let rows = [
        (30.0, false, true),
        (46.0, false, true),
        (48.0, false, false),
        (48.0, true, true),
        (78.0, true, true),
        (80.0, true, false),
        (86.0, true, false),
    ];
    for (degrees, jumping, found) in rows {
        let (ground, finish) = Ground::ramp(degrees);
        let route = ground.ramp_route(finish, &agent(jumping));
        assert_eq!(route.is_some(), found, "{degrees} jumping {jumping}");
    }
}

#[test]
fn a_wedge_path_is_blocked_only_by_what_is_put_in_its_way() {
    for (degrees, jumping) in [(30.0, false), (62.0, true)] {
        let (mut ground, finish) = Ground::ramp(degrees);
        let agent = agent(jumping);
        let route = ground.ramp_route(finish, &agent).unwrap();
        assert!(
            !ground.blocked(&route, &agent).contains(&true),
            "{degrees} open"
        );
        ground.part(Vec3::new(2.0, 10.0, 0.0), Vec3::new(1.0, 30.0, 16.0), 0.0);
        assert!(
            ground.blocked(&route, &agent).contains(&true),
            "{degrees} walled"
        );
    }
}

#[test]
fn a_floor_over_a_buried_wedge_is_not_a_ramp() {
    let (ground, _) = Ground::ramp(30.0);
    let snapshot = NavSnapshot::capture(&ground.dom);
    let crossing = |height: f32| [Vec3::new(1.0, height, 0.0), Vec3::new(9.0, height, 0.0)];
    assert!(mesh::on_ramp(&snapshot, &crossing(4.0)));
    assert!(!mesh::on_ramp(&snapshot, &crossing(11.0)));
}

#[test]
fn a_waypoint_on_a_part_over_terrain_keeps_the_height_of_the_part() {
    let mut ground = Ground::new(&floor(&[]));
    for (from, to, top) in [(4.0, 8.0, 3.0), (8.0, 12.0, 4.0), (12.0, 32.0, 5.0)] {
        let center = Vec3::new((from + to) / 2.0, top - 0.5, 0.0);
        ground.part(center, Vec3::new(to - from, 1.0, 24.0), 0.0);
    }
    let route = ground
        .route(ACROSS + Vec3::Y * 3.0, &agent(false))
        .expect("a route up the steps");
    let last = route.points.last().expect("a last waypoint");
    assert!((last.y - 5.0).abs() < 1e-3, "{last}");
}
