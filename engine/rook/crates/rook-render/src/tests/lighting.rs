use super::*;

/// Water's phase sums `WaterWaveSpeed` over time: it stops where it is at
/// speed 0 and goes on from there (as Studio's water does), and a clock
/// going back moves nothing.
#[test]
fn water_phase_follows_wave_speed() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut scene = Scene::default();
    r.set_scene(&scene);
    r.set_time(1.0);
    assert!((r.water_phase - 10.0).abs() < 1e-4, "{}", r.water_phase);
    scene.terrain.wave_speed = 0.0;
    r.update_lighting(&scene);
    r.set_time(3.0);
    assert!((r.water_phase - 10.0).abs() < 1e-4);
    scene.terrain.wave_speed = 4.0;
    r.update_lighting(&scene);
    r.set_time(3.5);
    assert!((r.water_phase - 12.0).abs() < 1e-4);
    r.set_time(0.0);
    assert!((r.water_phase - 12.0).abs() < 1e-4);
}

/// A part behind the camera, culled from the main pass, still shadows the
/// ground in view: the shadow pass draws what the sun sees.
/// The sky's tint for the time of day reaches all the sky does: at night
/// (tint 0) the sky draws black, and a part lit only by it and reflecting
/// it whole draws black too; by day both show.
#[test]
fn a_night_sky_draws_lights_and_reflects_nothing() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut mirror = part(PartShape::Block, 0.0, [0.0; 3], 0.0);
    mirror.size = Vec3::new(20.0, 1.0, 20.0);
    mirror.reflectance = 1.0;
    let camera = Camera::look_at(Vec3::new(0.0, 6.0, 20.0), Vec3::new(0.0, 0.0, 0.0));
    for (tint, lit) in [([1.0; 3], true), ([0.0; 3], false)] {
        r.set_scene(&Scene {
            parts: vec![mirror],
            lighting: Lighting {
                ambient: [0.0; 3],
                outdoor_ambient: [0.0; 3],
                sun_color: [0.0; 3],
                environment_diffuse: 1.0,
                environment_specular: 1.0,
                sky_tint: SkyTint::even(tint),
                ..Lighting::default()
            },
            ..Scene::default()
        });
        let image = r.render_to_image(32, 32, &camera).unwrap();
        let at = |x: usize, y: usize| &image[(y * 32 + x) * 4..][..3];
        let (sky, part) = (at(16, 1), at(16, 20));
        assert_eq!(
            sky.iter().any(|&c| c > 0),
            lit,
            "sky {sky:?} at tint {tint:?}"
        );
        assert_eq!(
            part.iter().any(|&c| c > 0),
            lit,
            "part {part:?} at tint {tint:?}"
        );
    }
}

#[test]
fn stars_are_squares_of_two_pixels() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    r.set_scene(&Scene {
        lighting: Lighting {
            sky_tint: SkyTint::even([0.0; 3]),
            stars: Stars {
                count: 200,
                opacity: 1.0,
            },
            ..Lighting::default()
        },
        ..Scene::default()
    });
    let camera = Camera::look_at(Vec3::ZERO, Vec3::new(1.0, 0.4, 0.3));
    let image = r.render_to_image(256, 192, &camera).unwrap();
    let lit = |x: usize, y: usize| image[(y * 256 + x) * 4 + 1] > 0;
    let mut squares = 0;
    for y in 1..190 {
        for x in 1..254 {
            if lit(x, y) && !lit(x - 1, y) && !lit(x, y - 1) && !lit(x - 1, y - 1) {
                assert!(lit(x + 1, y) && lit(x, y + 1) && lit(x + 1, y + 1));
                squares += 1;
            }
        }
    }
    assert!((8..60).contains(&squares), "{squares}");
}

#[test]
fn parts_out_of_view_still_cast_shadows() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(200.0, 1.0, 200.0);
    // A tower 15 studs behind the camera, with the sun behind it (a
    // cylinder, so it's a batch of its own).
    let mut tower = part(PartShape::Cylinder, 0.0, [0.8; 3], 0.0);
    tower.position = Vec3::new(0.0, 20.0, 15.0);
    // Standing up: a cylinder's axis is its X.
    tower.rotation = Mat3::from_rotation_z(std::f32::consts::FRAC_PI_2);
    tower.size = Vec3::new(40.0, 4.0, 4.0);
    let mut scene = Scene {
        parts: vec![ground],
        lighting: Lighting {
            sun_direction: Vec3::new(0.0, 1.0, 1.0).normalize(),
            sun_shadow_maps: true,
            ..Lighting::default()
        },
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, 0.0, -20.0));
    r.set_scene(&scene);
    let lit = r.render_to_image(64, 64, &camera).unwrap();
    scene.parts.push(tower);
    r.set_scene(&scene);
    let shadowed = r.render_to_image(64, 64, &camera).unwrap();
    assert_eq!(r.draw_counts().main.draws, 1, "the tower is out of view");
    let cascades = crate::lighting::shadow::cascades::CASCADES as u32;
    assert_eq!(r.draw_counts().shadow.draws, 2 * cascades);
    assert_ne!(lit, shadowed);
    // Updating the receiver filter changes the shadow's appearance.
    // The cached depth is still valid and the main geometry stays put.
    let counts = r.draw_counts();
    scene.lighting.shadow_softness = 0.0;
    r.update_lighting(&scene);
    let sharp = r.render_to_image(64, 64, &camera).unwrap();
    scene.lighting.shadow_softness = 1.0;
    r.update_lighting(&scene);
    let soft = r.render_to_image(64, 64, &camera).unwrap();
    assert_ne!(sharp, soft);
    assert_eq!(r.draw_counts().main, counts.main);
    if cfg!(feature = "shadow-cache-lab") {
        assert_eq!(r.draw_counts().shadow, Default::default());
        assert_eq!(r.shadow_cache_counts(), (2, 2));
    } else {
        assert_eq!(r.draw_counts().shadow, counts.shadow);
    }
}

#[test]
fn without_quality_the_voxels_shadow_the_sun() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(200.0, 1.0, 200.0);
    let mut slab = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    slab.size = Vec3::new(40.0, 4.0, 40.0);
    let mut scene = Scene {
        parts: vec![ground],
        lighting: Lighting {
            sun_direction: Vec3::Y,
            ..Lighting::default()
        },
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 30.0, 30.0), Vec3::ZERO);
    r.set_scene(&scene);
    let lit = r.render_to_image(64, 64, &camera).unwrap();
    scene.parts.push(slab);
    scene.parts[1].position.y = 20.0;
    r.set_scene(&scene);
    let shadowed = r.render_to_image(64, 64, &camera).unwrap();
    assert_eq!(r.draw_counts().shadow.draws, 0);
    assert_ne!(lit, shadowed);
    // Out of view, and above the voxels around the camera.
    scene.parts[1].position.y = 400.0;
    r.set_scene(&scene);
    assert_eq!(r.render_to_image(64, 64, &camera).unwrap(), lit);
}

/// Parts and a light that move refill only the light voxels they reach,
/// and those draw what filling them all draws: the sun's shadow, a light
/// with `Shadows` behind a wall, and the sky's light under a roof (the
/// place lit by the sky, then not, as each reaches voxels the others do).
#[test]
fn moved_parts_and_lights_refill_what_a_whole_fill_draws() {
    let (Ok(mut moved), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(200.0, 1.0, 200.0);
    let mut roof = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    // Far enough from the light that their voxels' tiles differ.
    roof.position = Vec3::new(-90.0, 12.0, 0.0);
    roof.size = Vec3::new(24.0, 1.0, 24.0);
    let mut wall = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    wall.position = Vec3::new(14.0, 4.0, 0.0);
    wall.size = Vec3::new(1.0, 8.0, 12.0);
    let light = LocalLight {
        position: Vec3::new(20.0, 3.0, 0.0),
        shape: LightShape::Point,
        color: [1.0, 0.6, 0.2],
        brightness: 4.0,
        range: 24.0,
        shadows: true,
        part: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
    };
    let camera = Camera::look_at(Vec3::new(-25.0, 70.0, -90.0), Vec3::new(-25.0, 0.0, 0.0));
    for diffuse in [1.0, 0.0] {
        let mut scene = Scene {
            parts: vec![ground, roof, wall],
            lights: vec![light],
            lighting: Lighting {
                environment_diffuse: diffuse,
                ..Lighting::default()
            },
            ..Scene::default()
        };
        moved.set_scene(&scene);
        let mut before = moved.render_to_image(64, 64, &camera).unwrap();
        // The parts first, then the light, as each reaches the other's
        // voxels.
        for step in 0..2 {
            if step == 0 {
                scene.parts[1].position.x += 9.0;
                scene.parts[2].position.z += 5.0;
                scene.parts[2].rotation = Mat3::from_rotation_y(0.3);
                moved.move_parts(&scene, &[1, 2]);
            } else {
                scene.lights[0].position.x += 3.0;
                moved.update_lights(&scene, &[0]);
            }
            let after = moved.render_to_image(64, 64, &camera).unwrap();
            fresh.set_scene(&scene);
            assert_ne!(before, after);
            assert_eq!(after, fresh.render_to_image(64, 64, &camera).unwrap());
            before = after;
        }
    }
}

/// A light that turns on, one that comes and one that moves past where the
/// hash placed it each build the hash again, and refill only the tiles
/// they light, not the whole volume; every voxel still comes out as
/// filling them all.
#[test]
fn lights_that_change_the_hash_refill_only_what_they_light() {
    let (Ok(mut moved), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(200.0, 1.0, 200.0);
    let lamp = LocalLight {
        position: Vec3::new(20.0, 3.0, 0.0),
        shape: LightShape::Point,
        color: [1.0, 0.6, 0.2],
        brightness: 0.0,
        range: 16.0,
        shadows: false,
        part: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
    };
    let mut scene = Scene {
        parts: vec![ground],
        lights: vec![lamp],
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 40.0, 60.0), Vec3::ZERO);
    moved.set_scene(&scene);
    moved.render_to_image(16, 16, &camera).unwrap();
    let whole = 16 * 16 * 64;
    for step in 0..4 {
        match step {
            // Turned on: it reaches further than it did at brightness 0.
            0 => scene.lights[0].brightness = 4.0,
            1 => scene.lights.push(LocalLight {
                position: Vec3::new(-30.0, 3.0, 10.0),
                ..scene.lights[0]
            }),
            2 => scene.lights[0].position.x += 12.0,
            _ => _ = scene.lights.pop(),
        }
        let changed: Vec<usize> = (0..scene.lights.len()).collect();
        moved.update_lights(&scene, &changed);
        moved.render_to_image(16, 16, &camera).unwrap();
        let filled = moved.lights.filled_tiles();
        assert!(
            filled > 0 && filled < whole / 4,
            "step {step}: filled {filled} tiles of {whole}"
        );
        fresh.set_scene(&scene);
        fresh.render_to_image(16, 16, &camera).unwrap();
        assert!(moved.light_voxels() == fresh.light_voxels(), "step {step}");
    }
}

/// An off light (black: Brightness 0) on a part that creeps by float noise
/// every frame refills no voxels, however far it goes; when it lights up,
/// every voxel comes out as filling them all.
#[test]
fn an_off_light_that_moves_refills_nothing() {
    let (Ok(mut moved), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(200.0, 1.0, 200.0);
    let mut scene = Scene {
        parts: vec![ground],
        lights: vec![LocalLight {
            position: Vec3::new(20.0, 3.0, 0.0),
            shape: LightShape::Point,
            color: [1.0, 0.6, 0.2],
            brightness: 0.0,
            range: 16.0,
            shadows: true,
            part: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        }],
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 40.0, 60.0), Vec3::ZERO);
    moved.set_scene(&scene);
    moved.render_to_image(16, 16, &camera).unwrap();
    for step in [3e-5, 3e-5, 20.0] {
        scene.lights[0].position.x += step;
        moved.update_lights(&scene, &[0]);
        moved.render_to_image(16, 16, &camera).unwrap();
        assert_eq!(moved.lights.filled_tiles(), 0, "moved {step}");
    }
    scene.lights[0].brightness = 4.0;
    moved.update_lights(&scene, &[0]);
    moved.render_to_image(16, 16, &camera).unwrap();
    assert!(moved.lights.filled_tiles() > 0);
    fresh.set_scene(&scene);
    fresh.render_to_image(16, 16, &camera).unwrap();
    assert!(moved.light_voxels() == fresh.light_voxels());
}

/// A part moving under a light with `Shadows` refills the voxels behind
/// it seen from the light, layer by layer below it, not all the light
/// reaches; every voxel still comes out as filling them all.
#[test]
fn a_part_moving_under_a_shadowed_light_refills_its_shadow() {
    let (Ok(mut moved), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(200.0, 1.0, 200.0);
    let mut crate_ = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    crate_.position = Vec3::new(20.0, 24.0, 6.0);
    crate_.size = Vec3::splat(2.0);
    let mut scene = Scene {
        parts: vec![ground, crate_],
        lights: vec![LocalLight {
            position: Vec3::new(0.0, 40.0, 0.0),
            shape: LightShape::Point,
            color: [1.0; 3],
            brightness: 2.0,
            range: 60.0,
            shadows: true,
            part: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        }],
        lighting: Lighting {
            environment_diffuse: 0.0,
            sun_shadow_maps: true,
            ..Lighting::default()
        },
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 60.0, 80.0), Vec3::ZERO);
    moved.set_scene(&scene);
    moved.render_to_image(16, 16, &camera).unwrap();
    scene.parts[1].rotation = Mat3::from_rotation_y(0.7);
    moved.move_parts(&scene, &[1]);
    moved.render_to_image(16, 16, &camera).unwrap();
    // All the light reaches is 112 tiles here; the crate's shadow is two
    // by two tiles in each of the 13 layers from below it to the light's
    // lowest.
    let filled = moved.lights.filled_tiles();
    assert!(filled > 0 && filled <= 2 * 2 * 13, "filled {filled} tiles");
    fresh.set_scene(&scene);
    fresh.render_to_image(16, 16, &camera).unwrap();
    assert!(moved.light_voxels() == fresh.light_voxels());
}

/// A part moving high under open sky (a fan turning, say) refills the
/// light voxels in its own columns, not the cone below it that the sky's
/// light spreads through under roofs: with nothing blocked above them,
/// those voxels are lit by all of the sky whatever moved. What it draws is
/// still what filling them all draws.
#[test]
fn a_part_moving_under_open_sky_refills_only_its_columns() {
    let (Ok(mut moved), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    let mut roof = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    roof.position = Vec3::new(-60.0, 10.0, 0.0);
    roof.size = Vec3::new(24.0, 1.0, 24.0);
    let mut blade = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    blade.position = Vec3::new(40.0, 90.0, 0.0);
    blade.size = Vec3::new(6.0, 1.0, 1.0);
    let mut scene = Scene {
        parts: vec![roof, blade],
        lighting: Lighting {
            environment_diffuse: 1.0,
            sun_shadow_maps: true,
            ..Lighting::default()
        },
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 60.0, 80.0), Vec3::new(0.0, 0.0, 0.0));
    moved.set_scene(&scene);
    moved.render_to_image(64, 64, &camera).unwrap();
    scene.parts[1].rotation = Mat3::from_rotation_y(0.7);
    moved.move_parts(&scene, &[1]);
    let after = moved.render_to_image(64, 64, &camera).unwrap();
    // Its tile column (two tiles at most each way) in every layer below it;
    // the cone it widens into reaches tens of tiles a layer at the bottom.
    let filled = moved.lights.filled_tiles();
    assert!(filled > 0 && filled <= 4 * 64, "filled {filled} tiles");
    fresh.set_scene(&scene);
    assert_eq!(after, fresh.render_to_image(64, 64, &camera).unwrap());
}

/// A part moving under a low sun the voxels shadow refills the voxels
/// along its shadow's way down, layer by layer, not the box around the
/// whole slanted path; every voxel still comes out as filling them all.
#[test]
fn a_part_moving_under_a_low_sun_refills_its_shadows_path() {
    let (Ok(mut moved), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(400.0, 1.0, 400.0);
    let mut blade = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    blade.position = Vec3::new(0.0, 100.0, 0.0);
    blade.size = Vec3::new(6.0, 1.0, 1.0);
    let mut scene = Scene {
        parts: vec![ground, blade],
        lighting: Lighting {
            sun_direction: Vec3::new(1.0, 0.6, 0.4).normalize(),
            ..Lighting::default()
        },
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 60.0, 80.0), Vec3::ZERO);
    moved.set_scene(&scene);
    moved.render_to_image(16, 16, &camera).unwrap();
    scene.parts[1].rotation = Mat3::from_rotation_y(0.7);
    moved.move_parts(&scene, &[1]);
    moved.render_to_image(16, 16, &camera).unwrap();
    let swept = moved.lights.swept_tiles();
    assert!(swept > 0 && swept <= 36 * 64, "swept {swept} tiles");
    fresh.set_scene(&scene);
    fresh.render_to_image(16, 16, &camera).unwrap();
    assert!(moved.light_voxels() == fresh.light_voxels());
}

/// A camera that moves and turns far enough for the light voxels to follow
/// fills only what the volume came onto and what that reaches, and every
/// voxel comes out as filling them all where it went: the sky's light and
/// the sun under roofs that straddle the faces it crossed, and a light
/// with `Shadows` (with the sky and the sun in the voxels, then neither).
#[test]
fn a_moved_light_volume_fills_what_it_came_onto() {
    let (Ok(mut moved), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    let mut parts = Vec::new();
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(1600.0, 1.0, 1600.0);
    parts.push(ground);
    // Roofs everywhere the volume's faces may fall.
    for x in -10..=10 {
        for z in -10..=10 {
            let mut roof = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
            roof.position = Vec3::new(x as f32 * 76.0, 14.0, z as f32 * 76.0);
            roof.size = Vec3::new(30.0, 1.0, 30.0);
            parts.push(roof);
        }
    }
    let light = LocalLight {
        position: Vec3::new(120.0, 6.0, -30.0),
        shape: LightShape::Point,
        color: [1.0, 0.6, 0.2],
        brightness: 4.0,
        range: 30.0,
        shadows: true,
        part: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
    };
    let here = Camera::look_at(Vec3::new(0.0, 40.0, 60.0), Vec3::ZERO);
    let there = Camera::look_at(Vec3::new(150.0, 40.0, 20.0), Vec3::new(200.0, 0.0, -40.0));
    for (diffuse, quality) in [(1.0, false), (0.0, true)] {
        let scene = Scene {
            parts: parts.clone(),
            lights: vec![light],
            lighting: Lighting {
                environment_diffuse: diffuse,
                sun_shadow_maps: quality,
                sun_direction: Vec3::new(0.4, 1.0, 0.3).normalize(),
                ..Lighting::default()
            },
            ..Scene::default()
        };
        moved.set_scene(&scene);
        moved.render_to_image(16, 16, &here).unwrap();
        // The parts where it went are marked a little each frame first,
        // as many frames as the machine's speed takes, up to a brick a
        // frame; then it fills.
        let mut filled = Vec::new();
        while filled.last().is_none_or(|&f| f == 0)
            && filled.len() < crate::lighting::local::GpuLights::most_frames_to_move()
        {
            moved.render_to_image(16, 16, &there).unwrap();
            filled.push(moved.lights.filled_tiles());
        }
        let whole = 16 * 16 * 64;
        assert!(
            filled.iter().any(|&f| f > 0) && filled.iter().all(|&f| f < whole),
            "filled {filled:?} tiles of {whole}"
        );
        fresh.set_scene(&scene);
        fresh.render_to_image(16, 16, &there).unwrap();
        let [light, sun] = moved.light_voxels();
        let [fresh_light, fresh_sun] = fresh.light_voxels();
        assert!(light == fresh_light, "light voxels (sky {diffuse})");
        assert!(quality || sun == fresh_sun, "sun voxels");
    }
}

/// A square facing down casts no shadow from an overhead sun, as its only
/// faces point away from it; `DoubleSided` gives it faces towards the sun.
#[test]
fn double_sided_meshes_shadow_from_their_back() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let ground_at = |r: &mut Renderer, double_sided: bool| {
        let mut scene = square_scene(double_sided, Vec3::Y);
        // Turned to face down, over a ground.
        scene.parts[0].rotation = Mat3::from_rotation_x(std::f32::consts::FRAC_PI_2);
        scene.parts[0].position.y = 4.0;
        scene.lighting.sun_shadow_maps = true;
        let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
        ground.position.y = -0.5;
        ground.size = Vec3::new(100.0, 1.0, 100.0);
        scene.parts.push(ground);
        let camera = Camera {
            fov_y: 20.0,
            ..Camera::look_at(Vec3::new(9.0, 1.0, 0.0), Vec3::ZERO)
        };
        middle(r, &scene, &camera)
    };
    let single = ground_at(&mut r, false);
    let double = ground_at(&mut r, true);
    assert!(single[0] > double[0] + 30, "{single:?} {double:?}");
}

fn slab_shadow(distance: f32) -> Scene {
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(1600.0, 1.0, 1600.0);
    let mut slab = part(PartShape::Block, -45.0, [0.8; 3], 0.0);
    slab.position = Vec3::new(-45.0, 30.0, -distance);
    slab.size = Vec3::new(30.0, 0.5, 30.0);
    Scene {
        parts: vec![ground, slab],
        lighting: Lighting {
            sun_direction: Vec3::new(-1.0, 1.0, 0.0).normalize(),
            sun_shadow_maps: true,
            ..Lighting::default()
        },
        ..Scene::default()
    }
}

#[test]
fn a_part_450_studs_away_casts_a_shadow() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let camera = Camera {
        fov_y: 4.0,
        ..Camera::look_at(Vec3::new(0.0, 80.0, 0.0), Vec3::new(-15.0, 0.0, -450.0))
    };
    let mut scene = slab_shadow(450.0);
    let shadowed = middle(&mut r, &scene, &camera);
    scene.parts[1].cast_shadow = false;
    let lit = middle(&mut r, &scene, &camera);
    assert!(lit[0] > shadowed[0] + 30, "{lit:?} {shadowed:?}");
}

#[test]
fn a_near_shadow_edge_is_as_narrow_as_studios() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let camera = Camera {
        fov_y: 70.0,
        ..Camera::look_at(Vec3::new(0.0, 2.5, 0.01), Vec3::ZERO)
    };
    let mut scene = slab_shadow(0.0);
    let stud_pixels = 128.0 / (2.0 * 2.5 * 35f32.to_radians().tan());
    let mut width = |softness: f32| {
        scene.lighting.shadow_softness = softness;
        r.set_scene(&scene);
        let image = r.render_to_image(128, 128, &camera).unwrap();
        let row: Vec<f32> = (0..128)
            .map(|x| f32::from(image[(64 * 128 + x) * 4]))
            .collect();
        let (dark, lit) = row
            .iter()
            .fold((f32::MAX, 0f32), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(lit - dark > 30.0, "no edge: {row:?}");
        let partial = row
            .iter()
            .filter(|&&v| v > dark + 0.1 * (lit - dark) && v < lit - 0.1 * (lit - dark));
        partial.count() as f32 / stud_pixels
    };
    let (hard, usual, soft) = (width(0.0), width(0.2), width(1.0));
    let widths = [hard, usual, soft];
    assert!(hard < 0.22, "{widths:?}");
    assert!((0.22..0.45).contains(&usual), "{widths:?}");
    assert!((0.45..0.85).contains(&soft), "{widths:?}");
}

#[test]
fn a_long_shadow_has_no_gap_from_near_to_450_studs() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut scene = slab_shadow(0.0);
    scene.parts[1].position = Vec3::new(-45.0, 30.0, -300.0);
    scene.parts[1].size = Vec3::new(30.0, 0.5, 700.0);
    let camera = Camera::look_at(Vec3::new(-15.0, 60.0, 0.0), Vec3::new(-15.0, 0.0, -150.0));
    let size = 512;
    r.set_scene(&scene);
    let image = r.render_to_image(size, size, &camera).unwrap();
    let ground = |x: f32, z: f32| {
        let p = camera
            .view_projection(1.0)
            .project_point3(Vec3::new(x, 0.0, z));
        let pixel = |v: f32| ((v * 0.5 + 0.5) * size as f32) as u32;
        let at = (pixel(-p.y) * size + pixel(p.x)) * 4;
        image[at as usize]
    };
    let distances = [
        40.0, 100.0, 118.0, 124.0, 130.0, 200.0, 275.0, 295.0, 305.0, 380.0, 450.0,
    ];
    let shade = distances.map(|z: f32| (ground(-15.0, -z), ground(10.0, -z)));
    assert!(
        shade
            .iter()
            .all(|&(dark, lit)| lit > dark.saturating_add(30)),
        "{shade:?}"
    );
}

fn voxel_station() -> Scene {
    let block = |min: [f32; 3], max: [f32; 3]| {
        let (min, max) = (Vec3::from(min), Vec3::from(max));
        let mut p = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
        p.position = (min + max) / 2.0;
        p.size = max - min;
        p
    };
    let mut ground = block([-200.0, -4.0, -200.0], [200.0, 0.0, 200.0]);
    ground.color = [0.639_215_7, 0.635_294_1, 0.647_058_8];
    ground.cast_shadow = false;
    let mut parts = vec![
        ground,
        block([-20.0, 2.0, -18.0], [-14.0, 2.5, -12.0]),
        block([-20.0, 8.0, -8.0], [-14.0, 8.5, -2.0]),
        block([-20.0, 24.0, 2.0], [-14.0, 24.5, 8.0]),
        block([3.0, 0.0, -8.0], [4.0, 2.0, -7.0]),
        block([4.0, 0.0, -8.0], [5.0, 2.0, -7.0]),
        block([3.0, 2.0, -8.0], [5.0, 4.0, -7.0]),
        block([2.0, 2.0, -8.0], [3.0, 4.0, -7.0]),
        block([5.0, 2.0, -8.0], [6.0, 4.0, -7.0]),
        block([3.4, 4.0, -8.1], [4.6, 5.2, -6.9]),
        block([-13.0, 8.0, 13.0], [-1.0, 8.6, 20.0]),
        block([-10.0, 0.0, 16.0], [-4.0, 8.0, 17.0]),
        block([10.0, 0.0, -4.0], [11.0, 1.0, -3.0]),
        block([14.0, 0.0, -5.0], [18.0, 4.0, -1.0]),
        block([10.0, 0.0, 0.0], [13.0, 0.2, 2.0]),
        block([10.0, 2.0, 9.1], [22.4, 2.3, 9.3]),
        block([10.0, 3.4, 9.1], [22.4, 3.7, 9.3]),
        block([12.0, 3.0, 14.0], [18.0, 3.5, 20.0]),
        block([15.0, 9.0, 16.0], [21.0, 9.5, 22.0]),
    ];
    for i in 0..=8 {
        let x = 10.0 + i as f32 * 1.5;
        parts.push(block([x, 0.0, 9.0], [x + 0.4, 4.0, 9.4]));
    }
    for (i, width) in [0.2, 0.5, 1.0].into_iter().enumerate() {
        let z = 6.0 + i as f32 * 3.0;
        parts.push(block([0.0, 0.0, z], [width, 10.0, z + width]));
    }
    Scene {
        parts,
        lighting: Lighting {
            sun_direction: Vec3::new(-0.5, 0.866_025_4, 0.0),
            ambient: [70.0 / 255.0; 3],
            outdoor_ambient: [128.0 / 255.0; 3],
            environment_diffuse: 0.0,
            environment_specular: 0.0,
            ..Lighting::default()
        },
        ..Scene::default()
    }
}

type Sun<'a> = (f32, f32, f32, &'a [(f32, f32, f32)]);

#[test]
fn voxel_lighting_fills_faces_turned_from_the_sun_as_studio_does() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut cube = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    cube.position = Vec3::new(0.0, 4.0, 0.0);
    cube.size = Vec3::splat(8.0);
    let mut scene = voxel_station();
    scene.parts.truncate(1);
    scene.parts.push(cube);
    scene.lighting.sun_direction = Vec3::new(-0.5, 0.866_025_4, 0.0);
    scene.lighting.sun_color = [1.0; 3];
    scene.lighting.fill_color = [0.4; 3];
    let mut face = |scene: &Scene, out: Vec3| {
        let at = Vec3::new(0.0, 4.0, 0.0) + out * 4.0;
        let camera = Camera::look_at(at + out * 8.0 + Vec3::new(0.0, 1.0, 0.0), at);
        f32::from(middle(&mut r, scene, &camera)[1])
    };
    let away = face(&scene, Vec3::X);
    let edge_on = face(&scene, Vec3::NEG_Z);
    assert!(away - edge_on > 15.0, "{away} {edge_on}");
    scene.lighting.sun_shadow_maps = true;
    let away = face(&scene, Vec3::X);
    let edge_on = face(&scene, Vec3::NEG_Z);
    assert!((away - edge_on).abs() < 4.0, "{away} {edge_on}");
}

#[test]
fn voxel_sun_shadows_match_studios_on_the_ground() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let suns: [Sun; 4] = [
        (
            -0.5,
            0.866_025_4,
            0.08,
            &[
                (-18.0, -5.5, 0.46),
                (-14.0, -5.5, 0.51),
                (-9.0, -5.5, 0.18),
                (-6.0, -5.5, 0.07),
                (-15.0, 5.0, 0.17),
                (-9.0, 5.0, 0.22),
                (-3.0, 5.0, 0.14),
                (-9.0, 10.0, 0.0),
                (-8.0, 12.0, 0.23),
                (8.0, -5.5, 0.01),
                (0.0, 5.0, 0.11),
                (8.0, 16.5, 0.1),
            ],
        ),
        (
            -0.793_353_3,
            0.608_761_4,
            0.08,
            &[
                (-9.0, -5.0, 0.29),
                (0.0, -5.0, 0.17),
                (8.0, -5.0, 0.11),
                (0.0, 5.0, 0.09),
                (8.0, 5.0, 0.13),
                (8.0, 16.5, 0.5),
                (35.0, 16.5, 0.16),
                (20.0, -15.0, 0.01),
            ],
        ),
        (
            -0.906_277_2,
            0.422_683_9,
            0.12,
            &[
                (-9.0, -5.0, 0.21),
                (0.0, -5.0, 0.21),
                (8.0, -5.0, 0.2),
                (20.0, -5.0, 0.13),
                (35.0, 5.0, 0.09),
                (55.0, 5.0, 0.09),
                (8.0, 10.0, 0.08),
                (8.0, 16.5, 0.64),
                (35.0, 16.5, 0.36),
                (55.0, 16.5, 0.14),
                (20.0, -15.0, 0.01),
            ],
        ),
        (
            -0.980_785_25,
            0.195_090_38,
            0.15,
            &[
                (0.0, -5.0, 0.11),
                (8.0, -5.0, 0.16),
                (20.0, -5.0, 0.16),
                (35.0, -5.0, 0.13),
                (8.0, 10.0, 0.11),
                (8.0, 16.5, 0.5),
                (35.0, 16.5, 0.53),
                (55.0, 16.5, 0.44),
                (20.0, -15.0, 0.0),
            ],
        ),
    ];
    let mut wrong = Vec::new();
    for (x, y, slack, studio) in suns {
        let mut scene = voxel_station();
        scene.lighting.sun_direction = Vec3::new(x, y, 0.0);
        let mut sample = |scene: &Scene| {
            studio
                .iter()
                .map(|&(x, z, _)| {
                    let at = Vec3::new(x, 0.0, z);
                    let camera = Camera::look_at(at + Vec3::new(0.0, 5.0, -3.0), at);
                    f32::from(middle(&mut r, scene, &camera)[1])
                })
                .collect::<Vec<_>>()
        };
        let shadowed = sample(&scene);
        scene.lighting.global_shadows = false;
        let lit = sample(&scene);
        scene.lighting.sun_color = [0.0; 3];
        let sunless = sample(&scene);
        for (i, &(x, z, want)) in studio.iter().enumerate() {
            let got = (lit[i] - shadowed[i]) / (lit[i] - sunless[i]);
            if (got - want).abs() > slack {
                wrong.push((y, x, z, want, (got * 100.0).round() / 100.0));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "(sun height, x, z, Studio, ours): {wrong:?}"
    );
}

#[test]
fn voxel_sun_shadows_leave_an_open_wedge_slope_lit() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut scene = voxel_station();
    let mut ramp = part(PartShape::Wedge, 0.0, [0.8; 3], 0.0);
    ramp.position = Vec3::new(60.0, 6.0, 0.0);
    ramp.size = Vec3::new(32.0, 12.0, 24.0);
    scene.parts.push(ramp);
    let normal = Vec3::new(0.0, 24.0, -12.0).normalize();
    let mut sample = |scene: &Scene| {
        [-7.0, -5.0, -3.0, -1.0, 1.0, 3.0, 5.0, 7.0].map(|z: f32| {
            let at = Vec3::new(60.0, 6.0 + z * 0.5, z);
            let camera = Camera::look_at(at + normal * 8.0, at);
            f32::from(middle(&mut r, scene, &camera)[1])
        })
    };
    let shadowed = sample(&scene);
    scene.lighting.global_shadows = false;
    let lit = sample(&scene);
    assert!(
        lit.iter().zip(&shadowed).all(|(l, s)| l - s <= 6.0),
        "lit {lit:?}, shadowed {shadowed:?}"
    );
}

/// A part's name, size and place, the lamp's height, and the share of the
/// light Studio leaves behind it.
type Standing<'a> = (&'a str, [f32; 3], [f32; 3], f32, f32);

/// What Studio leaves of a lamp's light behind walls and posts, by how
/// each stands in the voxels (docs/behavior/lighting/local-lights.md,
/// "Shadows").
#[test]
fn parts_stop_a_lamps_light_in_the_voxels_as_studio_does() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(60.0, 1.0, 60.0);
    let mut scene = Scene {
        parts: vec![ground],
        lighting: Lighting {
            ambient: [0.0; 3],
            outdoor_ambient: [0.0; 3],
            sun_color: [0.0; 3],
            environment_diffuse: 0.0,
            ..Lighting::default()
        },
        ..Scene::default()
    };
    let cases: [Standing; 8] = [
        (
            "a thin wall in one voxel",
            [0.25, 10.0, 60.0],
            [10.0, 5.0, 0.0],
            6.0,
            0.16,
        ),
        (
            "a wall in one voxel",
            [1.0, 10.0, 60.0],
            [10.0, 5.0, 0.0],
            6.0,
            0.16,
        ),
        (
            "a wall across two voxels",
            [1.0, 10.0, 60.0],
            [8.0, 5.0, 0.0],
            6.0,
            0.5,
        ),
        (
            "a thick wall across two",
            [4.0, 10.0, 60.0],
            [8.0, 5.0, 0.0],
            6.0,
            0.35,
        ),
        (
            "a 4-stud post",
            [4.0, 10.0, 4.0],
            [8.0, 5.0, 0.0],
            6.0,
            0.82,
        ),
        (
            "a 2-stud post",
            [2.0, 10.0, 2.0],
            [8.0, 5.0, 0.0],
            6.0,
            0.93,
        ),
        (
            "a 1-stud post",
            [1.0, 10.0, 1.0],
            [8.0, 5.0, 0.0],
            6.0,
            0.97,
        ),
        (
            "a post under a low lamp",
            [0.6, 2.0, 0.6],
            [0.0, 1.0, 0.0],
            2.5,
            1.0,
        ),
    ];
    let mut wrong = Vec::new();
    for (what, size, at, height, studio) in cases {
        let mut post = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
        post.size = Vec3::from(size);
        post.position = Vec3::from(at);
        let mut light = |scene: &Scene| {
            let spot = Vec3::new(18.0, 0.0, 0.0);
            let camera = Camera::look_at(spot + Vec3::new(0.0, 5.0, -3.0), spot);
            r.set_scene(scene);
            r.render_to_image(16, 16, &camera).unwrap();
            voxel_light(&r, Vec3::new(18.0, 6.0, 2.0))
        };
        scene.lights = vec![LocalLight {
            position: Vec3::new(0.0, height, 0.0),
            shape: LightShape::Point,
            color: [1.0; 3],
            brightness: 1.0,
            range: 24.0,
            shadows: false,
            part: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        }];
        scene.parts.truncate(1);
        scene.parts.push(post);
        let open = light(&scene);
        scene.lights[0].shadows = true;
        let left = light(&scene) / open;
        if (left - studio).abs() > 0.2 {
            wrong.push((what, studio, left));
        }
    }
    assert!(wrong.is_empty(), "(part, Studio, ours): {wrong:?}");
}

/// The red light in the voxel that holds `at`.
fn voxel_light(r: &Renderer, at: Vec3) -> f32 {
    let [voxels, _] = r.light_voxels();
    let size = glam::UVec3::new(256, 64, 256);
    let texel = voxels.len() / size.element_product() as usize;
    let k = (at / 4.0).floor().as_ivec3().rem_euclid(size.as_ivec3());
    let i = (k.x + 256 * (k.y + 64 * k.z)) as usize * texel;
    let half = u16::from_le_bytes([voxels[i], voxels[i + 1]]);
    f32::from((half & 1023) + 1024) * f32::from(half >> 10 & 31).exp2() / 25.0f32.exp2()
}

#[test]
fn a_realistic_lamps_shadow_is_sharp_and_follows_its_caster() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let mut ground = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    ground.position.y = -0.5;
    ground.size = Vec3::new(200.0, 1.0, 200.0);
    let mut post = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    post.position = Vec3::new(6.0, 4.0, 0.0);
    post.size = Vec3::new(1.0, 8.0, 1.0);
    let lamp = LocalLight {
        position: Vec3::new(0.0, 6.0, 0.0),
        shape: LightShape::Point,
        color: [1.0; 3],
        brightness: 1.0,
        range: 24.0,
        shadows: true,
        part: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
    };
    let mut scene = Scene {
        parts: vec![ground, post],
        lights: vec![lamp],
        lighting: Lighting {
            pixel_lights: true,
            ambient: [0.0; 3],
            outdoor_ambient: [0.0; 3],
            sun_color: [0.0; 3],
            ..Lighting::default()
        },
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(12.0, 24.0, 0.1), Vec3::new(12.0, 0.0, 0.0));
    let ground_at = |image: &[u8], at: Vec3| {
        let clip = camera.view_projection(1.0).project_point3(at);
        let x = ((clip.x + 1.0) * 64.0) as usize;
        let y = ((1.0 - clip.y) * 64.0) as usize;
        f32::from(image[(y * 128 + x) * 4 + 1])
    };
    let (behind, beside) = (Vec3::new(12.0, 0.0, 0.0), Vec3::new(12.0, 0.0, 5.0));
    let mut unlit = scene.clone();
    unlit.lights[0].brightness = 0.0;
    r.set_scene(&unlit);
    let base = r.render_to_image(128, 128, &camera).unwrap();
    let light = |image: &[u8], at| ground_at(image, at) - ground_at(&base, at);
    r.set_scene(&scene);
    let shadowed = r.render_to_image(128, 128, &camera).unwrap();
    assert!(
        light(&shadowed, beside) > 20.0,
        "{}",
        light(&shadowed, beside)
    );
    assert!(
        light(&shadowed, behind) < 0.1 * light(&shadowed, beside),
        "behind {} beside {}",
        light(&shadowed, behind),
        light(&shadowed, beside)
    );
    let mut lantern = part(PartShape::Block, 0.0, [0.8; 3], 0.0);
    lantern.position = scene.lights[0].position;
    lantern.size = Vec3::splat(2.0);
    scene.parts.push(lantern);
    r.update_parts(&scene, &[2]);
    let housed = r.render_to_image(128, 128, &camera).unwrap();
    assert!(
        light(&housed, beside) > 0.9 * light(&shadowed, beside),
        "{}",
        light(&housed, beside)
    );
    scene.parts[1].position.z = 40.0;
    r.move_parts(&scene, &[1]);
    let moved = r.render_to_image(128, 128, &camera).unwrap();
    assert!(
        light(&moved, behind) > 0.8 * light(&moved, beside),
        "behind {} beside {}",
        light(&moved, behind),
        light(&moved, beside)
    );
}
