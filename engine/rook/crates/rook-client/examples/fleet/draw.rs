use std::error::Error;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use rook_render::{Renderer, Scene, SceneChange, ToRender};

use super::{CLIENTS, GROUP, PROFILES, camera, profile};

pub(super) struct View {
    pub scene: Scene,
    pub changes: ToRender,
    pub time: f32,
}

fn fingerprint(pixels: &[u8]) -> u64 {
    let mut hash = rustc_hash::FxHasher::default();
    pixels.hash(&mut hash);
    hash.finish()
}

fn wait_for_gpu(
    renderer: &Renderer,
    submission_index: Option<wgpu::SubmissionIndex>,
) -> Result<Duration, wgpu::PollError> {
    let poll = Instant::now();
    renderer.device.poll(wgpu::PollType::Wait {
        submission_index,
        timeout: None,
    })?;
    Ok(poll.elapsed())
}

pub(super) fn run(
    ready: Sender<()>,
    tasks: &Receiver<(Instant, Vec<View>)>,
    recycle: &Sender<Scene>,
    start: Instant,
    frames: u32,
    output: Option<&str>,
    indices: &[usize],
) -> Result<(), Box<dyn Error>> {
    let mut renderer = Renderer::headless()?;
    println!("gpu={}", renderer.gpu());
    let groups = super::groups(indices).collect::<Vec<_>>();
    let targets = groups
        .iter()
        .map(|group| {
            let (_, width, height, scale) = PROFILES[profile(group[0])];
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
        })
        .collect::<Vec<_>>();
    ready.send(())?;
    drop(ready);
    let mut samples = [Duration::ZERO; PROFILES.len()];
    let mut initial = [0; CLIENTS];
    let mut timings = Vec::new();
    let mut latency = Vec::new();
    let mut measured = Instant::now();
    let mut completed = measured;
    let mut wait = Duration::ZERO;
    let mut record = Duration::ZERO;
    let mut triangles = 0;
    let mut calls = 0u64;
    for frame in 0..frames + 2 {
        for (group, ids) in groups.iter().enumerate() {
            let (name, w, h, scale) = PROFILES[profile(ids[0])];
            let last = group + 1 == groups.len();
            let (tick, batch) = tasks.recv()?;
            assert_eq!(batch.len(), ids.len());
            let begin = Instant::now();
            let (width, height) = (w * scale, h * scale);
            renderer.set_gui_size(Some((w, h)));
            let mut fence = None;
            for (offset, view) in batch.into_iter().enumerate() {
                let i = ids[offset];
                let final_view = last && offset + 1 == ids.len();
                let camera = camera(i);
                let mut changes = view.changes;
                changes.change = SceneChange::Full;
                changes.apply(&view.scene, &mut renderer);
                renderer.set_time(view.time);
                if frame < 2 {
                    renderer.finish_uploads();
                    let pixels = renderer.render_to_image(width, height, &camera)?;
                    assert_eq!(pixels.len(), (width * height * 4) as usize);
                    if frame == 0 {
                        initial[i] = fingerprint(&pixels);
                    } else {
                        assert_ne!(fingerprint(&pixels), initial[i], "static view {i}");
                        if let Some(folder) = output {
                            let file = Path::new(folder).join(format!("{name}-{:02}.png", i + 1));
                            image::save_buffer(
                                file,
                                &pixels,
                                width,
                                height,
                                image::ColorType::Rgba8,
                            )?;
                        }
                    }
                } else {
                    renderer.render(&targets[group], width, height, &camera);
                    if last && ids.len() - (offset + 1) == GROUP / 2 {
                        fence = Some(renderer.queue.submit([]));
                    }
                    if final_view && fence.is_some() {
                        wait += wait_for_gpu(&renderer, fence.take())?;
                    }
                    let draws = renderer.draw_counts().main;
                    triangles += draws.triangles;
                    calls += u64::from(draws.calls);
                    record += renderer.record_time();
                }
                assert_eq!(renderer.scene_size(), (width, height));
                assert!(renderer.draw_counts().main.triangles > 0);
                if frame == 1 && final_view {
                    println!("measuring_frames={frames}");
                    measured = Instant::now();
                    completed = measured;
                }
                recycle.send(view.scene).map_err(|_| "simulation stopped")?;
            }
            if frame >= 2 {
                wait += wait_for_gpu(&renderer, None)?;
                let now = Instant::now();
                samples[group] += now - begin;
                if last {
                    timings.push(now - completed);
                    latency.push(now - tick);
                    completed = now;
                }
            }
        }
        if frame == 0 {
            println!("all_first_frames_s={:.3}", start.elapsed().as_secs_f64());
        }
    }
    let seconds = (completed - measured).as_secs_f64();
    timings.sort_unstable();
    latency.sort_unstable();
    let ms = 1000.0 / f64::from(frames);
    println!(
        "round_p99_ms={:.2} round_max_ms={:.2} latency_p95_ms={:.2}",
        timings[timings.len() * 99 / 100].as_secs_f64() * 1000.,
        timings.last().unwrap().as_secs_f64() * 1000.,
        latency[latency.len() * 95 / 100].as_secs_f64() * 1000.
    );
    println!(
        "mean_record_ms={:.2} mean_gpu_wait_ms={:.2} main_triangles={triangles} main_calls={calls}",
        record.as_secs_f64() * ms,
        wait.as_secs_f64() * ms
    );

    println!(
        "round_p50_ms={:.2} round_p95_ms={:.2}",
        timings[timings.len() / 2].as_secs_f64() * 1000.,
        timings[timings.len() * 95 / 100].as_secs_f64() * 1000.
    );
    let fps = f64::from(frames) / seconds;
    println!(
        "frames_per_view={frames} elapsed_s={seconds:.3} fps_per_view={fps:.3} total_fps={:.3}",
        fps * indices.len() as f64
    );
    for (ids, sample) in groups.iter().zip(samples) {
        let (name, w, h, scale) = PROFILES[profile(ids[0])];
        println!(
            "{name} {}x{} mean_draw_ms={:.2}",
            w * scale,
            h * scale,
            sample.as_secs_f64() * 1000.0 / (f64::from(frames) * ids.len() as f64)
        );
    }
    Ok(())
}
