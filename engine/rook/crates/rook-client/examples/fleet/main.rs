mod draw;

use std::error::Error;
use std::sync::mpsc::{channel, sync_channel};
use std::time::{Duration, Instant};

use draw::View;
use glam::Vec3;
use rook_engine::session::Session;
use rook_engine::{DataModel, GamepadKind, InputEvent, Options, Server};
use rook_render::Camera;
use rook_scene::SceneCache;

const CLIENTS: usize = 64;
const PROFILES: [(&str, u32, u32, u32); 4] = [
    ("desktop", 1920, 1080, 1),
    ("controller", 1920, 1080, 1),
    ("phone", 844, 390, 3),
    ("tablet", 1024, 768, 2),
];

const GROUP: usize = CLIENTS / PROFILES.len();

fn profile(index: usize) -> usize {
    index / GROUP
}

fn groups(indices: &[usize]) -> impl Iterator<Item = &[usize]> {
    indices.chunk_by(|&a, &b| profile(a) == profile(b))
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

fn selection(value: &str) -> Result<Vec<usize>, &'static str> {
    let mut selected = [false; CLIENTS];
    for token in value.split(',') {
        let id = token.parse::<usize>().map_err(|_| "invalid view ID")?;
        if !(1..=CLIENTS).contains(&id) || token != id.to_string() {
            return Err("expected decimal view IDs from 1 to 64");
        }
        if selected[id - 1] {
            return Err("duplicate view ID");
        }
        selected[id - 1] = true;
    }
    Ok((0..CLIENTS).filter(|&i| selected[i]).collect())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let count = match args.next().as_deref() {
        Some("shared") => CLIENTS,
        Some("independent") => 1,
        _ => return Err("expected shared or independent".into()),
    };
    let frames: u32 = args.next().as_deref().unwrap_or("16").parse()?;
    let mut args = args.peekable();
    let output = args.next_if(|arg| !arg.starts_with("--"));
    let indices = match args.next() {
        Some(arg) if count == 1 && args.next().is_none() => {
            let indices = selection(arg.strip_prefix("--views=").ok_or("expected --views=IDs")?)?;
            let ids = indices
                .iter()
                .map(|i| (i + 1).to_string())
                .collect::<Vec<_>>();
            println!("view_ids={}", ids.join(","));
            indices
        }
        Some(_) => return Err("only independent accepts a final --views=IDs".into()),
        None => (0..CLIENTS).collect(),
    };
    if frames < 8 {
        return Err("expected at least eight frames".into());
    }
    let rounds = frames.checked_add(2).ok_or("too many frames")?;
    let start = Instant::now();
    let content = rook_engine::settings::local_content();
    let options = Options {
        content: Some(content.clone()),
        ..Options::default()
    };
    let (submit, tasks) = sync_channel(0);
    let (recycle, scenes) = channel();
    let (ready, loaded) = channel();
    let (finish, result) = channel();
    let render_indices = indices.clone();
    rook_platform::get().threads.spawn(
        "fleet render",
        Box::new(move || {
            let run = draw::run(
                ready,
                &tasks,
                &recycle,
                start,
                frames,
                output.as_deref(),
                &render_indices,
            );
            let _ = finish.send(run.map_err(|error| error.to_string()));
        }),
    )?;
    let mut sessions = indices
        .iter()
        .copied()
        .step_by(count)
        .map(|i| battle(i, count, &options))
        .collect::<Result<Vec<_>, _>>()?;
    let mut views = Vec::new();
    for (slot, &i) in indices.iter().enumerate() {
        let dm = sessions[slot / count].client_mut(slot % count).unwrap();
        let camera = camera(i);
        let (_, width, height, density) = PROFILES[profile(i)];
        let mut view = SceneCache::for_data_model(dm, &content, camera.position);
        view.set_view(&camera, width * density, height * density);
        views.push(view);
    }
    if loaded.recv().is_err() {
        result.recv()??;
        return Err("renderer did not start".into());
    }
    println!(
        "sessions={} clients={} load_s={:.3}",
        sessions.len(),
        views.len(),
        start.elapsed().as_secs_f64()
    );

    let mut simulation = Duration::ZERO;
    let mut extract = Duration::ZERO;
    let mut step = || -> Result<(), Box<dyn Error>> {
        for frame in 0..rounds {
            if frame != 0 {
                for view in &mut views {
                    view.scene = scenes.recv()?;
                }
            }
            let tick = Instant::now();
            let mut clock = None;
            let mut views = views.iter_mut().enumerate();
            for batch in groups(&indices) {
                let mut jobs = Vec::with_capacity(batch.len());
                for (&i, (slot, view)) in batch.iter().zip(&mut views) {
                    let session = &mut sessions[slot / count];
                    if slot.is_multiple_of(count) {
                        let begin = Instant::now();
                        session.step();
                        if frame >= 2 {
                            simulation += begin.elapsed();
                        }
                    }
                    let begin = Instant::now();
                    let dm = session.client_mut(slot % count).unwrap();
                    assert_eq!(
                        dm.now(),
                        *clock.get_or_insert(dm.now()),
                        "client {i} out of step"
                    );
                    let changes = view.update(dm, camera(i).position);
                    jobs.push(View {
                        scene: std::mem::take(&mut view.scene),
                        changes,
                        time: dm.now() as f32,
                    });
                    if frame >= 2 {
                        extract += begin.elapsed();
                    }
                }
                submit.send((tick, jobs)).map_err(|_| "renderer stopped")?;
            }
        }
        Ok(())
    };
    let sent = step();
    drop(submit);
    result.recv()??;
    sent?;
    let ms = 1000.0 / f64::from(frames);
    println!(
        "mean_simulation_ms={:.2} mean_extract_ms={:.2}",
        simulation.as_secs_f64() * ms,
        extract.as_secs_f64() * ms
    );
    for session in &sessions {
        assert_eq!(logs(session.server()), Vec::<String>::new());
    }
    for (i, dm) in indices
        .into_iter()
        .zip(sessions.iter().flat_map(Session::clients))
    {
        assert_eq!(logs(dm), [(i + 1).to_string()], "client {}", i + 1);
        dm.run_extra_script(
            "for id = 1, 64 do assert(workspace['Hull' .. id]:GetAttribute('HP') < 100) end",
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_views_keep_their_profile_and_camera_order() {
        let indices = selection("64,2,49,16,33").unwrap();
        assert_eq!(
            groups(&indices).collect::<Vec<_>>(),
            [&[1, 15][..], &[32], &[48, 63]]
        );
        for invalid in [
            "", "0", "65", "1,2,1", "1,", "1,,2", " 2", "+1", "01", "1.5",
        ] {
            assert!(selection(invalid).is_err(), "{invalid}");
        }
    }
}
