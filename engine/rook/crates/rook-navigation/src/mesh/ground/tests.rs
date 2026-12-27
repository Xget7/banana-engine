use glam::{Affine3A, Quat, Vec3};
use rook_dom::Dom;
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
        let snapshot = NavSnapshot::capture(&self.dom);
        let mut pins = Pins::default();
        loop {
            let found = cache.attempt(&mut pins, || {
                search::find_path_snapshot(
                    &snapshot,
                    Vec3::new(-24.0, 3.0, 0.0),
                    finish,
                    agent,
                    agent.height,
                    cache,
                    &self.chunks,
                )
            });
            match found {
                Ok(route) => return route,
                Err(mut work) => while !cache.advance(&mut work, &mut pins).0 {},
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

    let workspace = ground.dom.get_service("Workspace").unwrap();
    let roof = ground.dom.create_by_name("Part").unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3(Vec3::new(28.0, 2.0, 32.0)))),
        (
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(2.0, 9.0, 0.0))),
        ),
        ("Anchored", Value::Bool(true)),
    ] {
        ground.dom.set_property_by_name(roof, name, value).unwrap();
    }
    ground.dom.set_parent(roof, Some(workspace)).unwrap();
    assert_eq!(takeoff(&ground, &agent(true)), None, "under a part");
    ground.dom.destroy(roof).unwrap();
    assert_eq!(takeoff(&ground, &agent(true)), Some(near));

    ground.fill(&[trench(16.0)]);
    assert_eq!(takeoff(&ground, &agent(true)), None, "after digging");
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
        for (pair, action) in route.points.windows(2).zip(&route.actions[1..]) {
            let rise = (pair[1].y - pair[0].y).abs();
            assert!(
                *action != Action::Jump || rise <= 6.0,
                "height {height} run {run} jumps {rise} to {}",
                pair[1]
            );
        }
    }
}
