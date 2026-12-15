//! Replay a browser recording using wgpu's native Metal backend.
//! No browser, simulation, network, display pacing or presentation.
include!("../../host.rs");
#[path = "../../render-lab/packet.rs"]
mod packet;
#[path = "../../wire.rs"]
mod wire;

use rook_render::{Antialiasing, Renderer, Scene};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf, time::Instant};

type ReplayResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: u32,
    size: [u32; 2],
    prelude: usize,
    frames: usize,
    warm: usize,
    samples: usize,
    start_step: u32,
    entries: Vec<(String, usize, usize)>,
    content: serde_json::Value,
}

impl Manifest {
    fn validate(&self) -> ReplayResult<()> {
        let window = self.frames.checked_sub(self.prelude);
        if self.version != 1
            || self.size != [1280, 812]
            || self.prelude == 0
            || self.warm != 12
            || self.samples != 72
            || self.frames != self.entries.len()
            || window != Some(self.warm + self.samples)
        {
            return Err("expected a version 1 replay with 12 warmup and 72 measured frames".into());
        }
        if self.entries[self.prelude..]
            .iter()
            .map(|e| e.1 as u128)
            .sum::<u128>()
            > 256 << 20
        {
            return Err("sample window too large".into());
        }
        Ok(())
    }
}

fn apply(
    data: &[u8],
    scene: &mut Scene,
    renderer: &mut Renderer,
) -> ReplayResult<rook_render::Camera> {
    let packet: wire::Packet = rmp_serde::from_slice(data)?;
    if let Some(install) = packet.install {
        let refused = install.apply(renderer);
        if !refused.is_empty() {
            return Err(format!("invalid install assets {refused:?}").into());
        }
    }
    packet.frame.apply(scene, renderer);
    renderer.finish_uploads();
    if renderer.is_uploading() {
        return Err("pending replay upload".into());
    }
    Ok(packet.camera)
}

fn main() -> ReplayResult<()> {
    install_host();
    let mut args = env::args_os().skip(1);
    let tape = PathBuf::from(args.next().ok_or("pass a replay directory")?);
    let mode = args.next().unwrap_or_else(|| "native".into());
    if args.next().is_some() || (mode != "native" && mode != "sets") {
        return Err("usage: metal <recording> [native|sets]".into());
    }
    let raw = fs::read(tape.join("manifest.json"))?;
    let m: Manifest = serde_json::from_slice(&raw)?;
    m.validate()?;
    let [width, height] = m.size;
    let mut instance = wgpu::InstanceDescriptor::new_without_display_handle();
    instance.backends = wgpu::Backends::METAL;
    let instance = wgpu::Instance::new(instance);
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    if adapter.get_info().backend != wgpu::Backend::Metal {
        return Err("requires a Metal adapter".into());
    }
    let mut descriptor = Renderer::device_descriptor(&adapter);
    if mode == "sets" {
        descriptor.required_features.remove(
            wgpu::Features::TEXTURE_BINDING_ARRAY
                | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING
                | wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY,
        );
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::with_antialiasing(
        &adapter,
        device.clone(),
        queue.clone(),
        format,
        Antialiasing::Msaa4,
    );
    if renderer.antialiasing() != Antialiasing::Msaa4 || !renderer.time_gpu() {
        return Err("4x MSAA and timestamps required".into());
    }
    renderer.set_gui_size(Some((width, height)));
    let target = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Metal replay"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let wait = || {
        device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })
    };
    // Stage the same deltas as replay.js and keep disk I/O out of the timed window.
    let mut scene = Scene::default();
    let mut bytes = 0;
    let mut packets = Vec::new();
    for (i, entry) in m.entries.iter().enumerate() {
        let data = packet::read(&tape.join(i.to_string()), entry)
            .map_err(|e| format!("packet {i}: {e}"))?;
        if i >= m.prelude {
            packets.push(data);
            continue;
        }
        apply(&data, &mut scene, &mut renderer)?;
        bytes += data.len();
        if bytes > 12 << 20 || i + 1 == m.prelude {
            queue.submit([]);
            wait()?;
            bytes = 0;
        }
    }

    let shots = env::var_os("METAL_SHOTS").map(PathBuf::from);
    if let Some(dir) = &shots {
        fs::create_dir(dir)?;
    }
    let mut rows = Vec::new();
    let mut checkpoints = Vec::new();
    for (i, data) in packets.iter().enumerate() {
        let index = i.checked_sub(m.warm);
        let started = Instant::now();
        let camera = apply(data, &mut scene, &mut renderer)?;
        renderer.set_time(((f64::from(m.start_step) + i as f64 + 1.) / 60.) as f32);
        if let Some(index @ (0 | 35 | 71)) = index {
            let pixels = renderer.render_to_image(width, height, &camera)?;
            if let Some(dir) = &shots {
                fs::write(dir.join(format!("{index}.rgba")), &pixels)?;
            }
            let counts = renderer.draw_counts();
            checkpoints.push(json!({
                "index": index,
                "camera": camera.position.to_array(),
                "mainTriangles": counts.main.triangles,
                "shadowTriangles": counts.shadow.triangles,
                "occludedInstances": counts.main.occluded_instances,
                "rgba": hex::encode(Sha256::digest(pixels)),
            }));
            continue;
        }
        renderer.render(&target, width, height, &camera);
        let submit = started.elapsed().as_secs_f64() * 1000.;
        wait()?;
        let wall = started.elapsed().as_secs_f64() * 1000.;
        // Resolve after the fence. Exclude query readback from frame service time.
        let times = renderer.gpu_times().ok_or("timestamp readback failed")?;
        if let Some(index) = index {
            if times.main <= 0.
                || !times.main.is_finite()
                || renderer.scene_size() != (width, height)
            {
                return Err(format!("invalid frame {index}").into());
            }
            rows.push(json!({
                "index": index,
                "submit": submit,
                "wall": wall,
                "passes": {"main": times.main, "shadow": times.shadow},
            }));
        }
    }
    let report = json!({
        "gpu": renderer.gpu(),
        "tape": hex::encode(Sha256::digest(raw)),
        "features": format!("{:?}",device.features()),
        "mode": mode.to_str(),
        "size": m.size,
        "samples": renderer.antialiasing().samples(),
        "content": m.content,
        "rows": rows,
        "checkpoints": checkpoints,
    });
    println!("{report}");
    Ok(())
}
