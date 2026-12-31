use std::error::Error;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::{Duration, Instant};

use glam::Vec3;
use rook_engine::session::Session;
use rook_engine::{DataModel, GamepadKind, InputEvent, Options, Server};
use rook_render::{Camera, Renderer};
use rook_scene::SceneCache;

const CLIENTS: usize = 64;
const PROFILES: [(&str, u32, u32, u32); 4] = [
    ("desktop", 1920, 1080, 1),
    ("controller", 1920, 1080, 1),
    ("phone", 844, 390, 3),
    ("tablet", 1024, 768, 2),
];

fn profile(index: usize) -> usize {
    index / (CLIENTS / PROFILES.len())
}

fn camera(index: usize) -> Camera {
    let side = if index < 32 { 1.0 } else { -1.0 };
    let x = (index % 8) as f32 * 20.0 - 70.0;
    let z = side * (22.0 + (index % 32 / 8) as f32 * 21.0);
    Camera::look_at(
        Vec3::new(x + 6.0, 15.0, z + side * 18.0),
        Vec3::new(x, 2.0, z - side * 12.0),
    )
}

fn battle(first: usize, count: usize, options: &Options) -> Result<Session, Box<dyn Error>> {
    let mut server = Server::new(options)?;
    server.start();
    server.run_extra_script("game.Players.CharacterAutoLoads = false")?;
    let mut session = Session::new(server, options.clone());
    for i in first..first + count {
        let id = i64::try_from(i + 1)?;
        let (name, width, height, density) = PROFILES[profile(i)];
        let devices = match name {
            "controller" => vec![InputEvent::GamepadConnected {
                pad: 0,
                kind: GamepadKind::Default,
                supported: Vec::new(),
            }],
            "phone" | "tablet" => vec![InputEvent::TouchScreen],
            _ => Vec::new(),
        };
        let player = session.join_with(&format!("Captain{id}"), id, &devices)?;
        let dm = session.client_mut(player).unwrap();
        dm.set_viewport(width, height);
        dm.set_density(density as f32);
    }
    session
        .server()
        .run_extra_script(include_str!("server.luau"))?;
    session.step();
    for dm in session.clients() {
        dm.run_extra_script(include_str!("client.luau"))?;
    }
    session.step();
    Ok(session)
}

fn logs(dm: &DataModel) -> Vec<String> {
    dm.take_log().into_iter().map(|e| e.message).collect()
}

fn fingerprint(pixels: &[u8]) -> u64 {
    let mut hash = rustc_hash::FxHasher::default();
    pixels.hash(&mut hash);
    hash.finish()
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let count = match args.next().as_deref() {
        Some("shared") => CLIENTS,
        Some("independent") => 1,
        _ => return Err("expected shared or independent".into()),
    };
    let frames: u32 = args.next().as_deref().unwrap_or("16").parse()?;
    let output = args.next();
    if frames < 8 || args.next().is_some() {
        return Err("expected at least eight frames and an optional output folder".into());
    }
    let start = Instant::now();
    let content = rook_engine::settings::local_content();
    let options = Options {
        content: Some(content.clone()),
        ..Options::default()
    };
    let mut renderer = Renderer::headless()?;
    println!("gpu={}", renderer.gpu());
    let mut sessions = (0..CLIENTS)
        .step_by(count)
        .map(|i| battle(i, count, &options))
        .collect::<Result<Vec<_>, _>>()?;
    let mut views = Vec::new();
    for i in 0..CLIENTS {
        let dm = sessions[i / count].client_mut(i % count).unwrap();
        let camera = camera(i);
        let (_, width, height, density) = PROFILES[profile(i)];
        let mut view = SceneCache::for_data_model(dm, &content, camera.position);
        view.set_view(&camera, width * density, height * density);
        views.push(view);
    }
    println!(
        "sessions={} clients={} load_s={:.3}",
        sessions.len(),
        views.len(),
        start.elapsed().as_secs_f64()
    );
    let targets = PROFILES.map(|(_, width, height, scale)| {
        renderer
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("fleet"),
                size: wgpu::Extent3d {
                    width: width * scale,
                    height: height * scale,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    });
    let mut samples = [Duration::ZERO; 4];
    let mut initial = Vec::new();
    let mut shots = Vec::new();
    let mut timings = Vec::new();
    let mut measured = Instant::now();
    for frame in 0..frames.checked_add(2).ok_or("too many frames")? {
        let tick = Instant::now();
        for session in &mut sessions {
            session.step();
        }
        let mut group = Instant::now();
        for (i, view) in views.iter_mut().enumerate() {
            let dm = sessions[i / count].client_mut(i % count).unwrap();
            let (_, width, height, density) = PROFILES[profile(i)];
            let camera = camera(i);
            renderer.set_gui_size(Some((width, height)));
            let (width, height) = (width * density, height * density);
            let mut update = view.update(dm, camera.position);
            update.change = rook_render::SceneChange::Full;
            update.apply(&view.scene, &mut renderer);
            renderer.set_time(dm.now() as f32);
            if frame < 2 {
                let pixels = renderer.render_to_image(width, height, &camera)?;
                assert_eq!(pixels.len(), (width * height * 4) as usize);
                if frame == 0 {
                    initial.push(fingerprint(&pixels));
                } else {
                    assert_ne!(fingerprint(&pixels), initial[i], "static view {i}");
                    if output.is_some() {
                        shots.push((width, height, pixels));
                    }
                }
            } else {
                renderer.render(&targets[profile(i)], width, height, &camera);
                if profile(i + 1) != profile(i) {
                    renderer.device.poll(wgpu::PollType::Wait {
                        submission_index: None,
                        timeout: None,
                    })?;
                    samples[profile(i)] += group.elapsed();
                    group = Instant::now();
                }
            }
            assert_eq!(renderer.scene_size(), (width, height));
            assert!(renderer.draw_counts().main.triangles > 0);
        }
        if frame == 0 {
            println!("all_first_frames_s={:.3}", start.elapsed().as_secs_f64());
        } else if frame == 1 {
            measured = Instant::now();
        } else {
            timings.push(tick.elapsed());
        }
    }
    let seconds = measured.elapsed().as_secs_f64();
    for session in &sessions {
        assert_eq!(logs(session.server()), Vec::<String>::new());
    }
    for (i, dm) in sessions.iter().flat_map(Session::clients).enumerate() {
        assert_eq!(logs(dm), [(i + 1).to_string()], "client {}", i + 1);
        dm.run_extra_script(
            "for id = 1, 64 do assert(workspace['Hull' .. id]:GetAttribute('HP') < 100) end",
        )?;
    }
    timings.sort_unstable();
    println!(
        "round_p50_ms={:.2} round_p95_ms={:.2}",
        timings[timings.len() / 2].as_secs_f64() * 1000.,
        timings[timings.len() * 95 / 100].as_secs_f64() * 1000.
    );
    let fps = f64::from(frames) / seconds;
    println!(
        "frames_per_view={frames} elapsed_s={seconds:.3} fps_per_view={fps:.3} total_fps={:.3}",
        fps * CLIENTS as f64
    );
    for ((name, w, h, scale), sample) in PROFILES.iter().zip(samples) {
        println!(
            "{name} {}x{} mean_draw_ms={:.2}",
            w * scale,
            h * scale,
            sample.as_secs_f64() * 1000.0 / (f64::from(frames) * (CLIENTS / PROFILES.len()) as f64)
        );
    }
    if let Some(folder) = output {
        for (i, (width, height, pixels)) in shots.iter().enumerate() {
            let file =
                Path::new(&folder).join(format!("{}-{:02}.png", PROFILES[profile(i)].0, i + 1));
            image::save_buffer(file, pixels, *width, *height, image::ColorType::Rgba8)?;
        }
    }
    Ok(())
}
