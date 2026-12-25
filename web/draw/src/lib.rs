include!("../../host.rs");
#[cfg(feature = "baked-lod")]
#[path = "../../mesh_lod/baked.rs"]
mod baked;
#[cfg(any(feature = "baked-lod", feature = "welded-mesh"))]
#[path = "../../mesh_lod/eligible.rs"]
mod eligible;
#[cfg(feature = "welded-mesh")]
#[path = "../../mesh_lod/welded.rs"]
mod welded;
#[cfg(any(feature = "baked-lod", feature = "welded-mesh"))]
use rook_content::decode::mesh::Mesh;
mod blueprint;
#[cfg(feature = "rest-lab")]
mod rest;
#[path = "../../wire.rs"]
mod wire;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
use wasm_bindgen::prelude::*;

// The recorded asset ID can change across scenes. Reject impossible
// lengths before scanning or hashing attributes on the presentation thread.
// Only the full fingerprint can select an entry.
#[cfg(any(feature = "baked-lod", feature = "welded-mesh"))]
struct Candidates<B> {
    bank: B,
    sizes: std::collections::BTreeSet<usize>,
}

// Keep the private data tables out of the async initializer. Inlining
// their byte arrays into multiple codegen units duplicates them in wasm.
#[cfg(feature = "welded-mesh")]
#[inline(never)]
fn welds() -> Result<Candidates<welded::Bank>, String> {
    static BYTES: &[u8] = include_bytes!(env!("ROOK_WELDED_MESHES"));
    let bank: welded::Bank = rmp_serde::from_slice(BYTES).map_err(|e| e.to_string())?;
    let sizes = bank.0.values().map(Vec::len).collect();
    Ok(Candidates { bank, sizes })
}

#[cfg(feature = "baked-lod")]
#[inline(never)]
fn levels() -> Result<Candidates<baked::Bank>, String> {
    static BYTES: &[u8] = include_bytes!(env!("ROOK_BAKED_LODS"));
    let bank: baked::Bank = rmp_serde::from_slice(BYTES).map_err(|e| e.to_string())?;
    let sizes = bank
        .0
        .values()
        .filter_map(|t| t.starts.first().map(|&n| n as usize))
        .collect();
    Ok(Candidates { bank, sizes })
}

#[wasm_bindgen]
pub async fn init(
    canvas: web_sys::HtmlCanvasElement,
    native_resolution: Option<bool>,
) -> Result<View, JsValue> {
    let native_resolution = native_resolution.unwrap_or(false);
    std::panic::set_hook(Box::new(|e| {
        web_sys::console::error_1(&e.to_string().into())
    }));
    install_host();
    let canvas_size = (canvas.width(), canvas.height());
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(|e| e.to_string())?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            // A preference only. Browser and OS policy still choose the device.
            power_preference: if native_resolution || cfg!(feature = "distance-proxy-lab") {
                wgpu::PowerPreference::HighPerformance
            } else {
                wgpu::PowerPreference::None
            },
            ..Default::default()
        })
        .await
        .map_err(|e| e.to_string())?;
    let (device, queue) = adapter
        .request_device(&rook_render::Renderer::device_descriptor(&adapter))
        .await
        .map_err(|e| e.to_string())?;
    let size = (canvas_size.0.max(1), canvas_size.1.max(1));
    let mut config = surface
        .get_default_config(&adapter, size.0, size.1)
        .ok_or("the adapter can't draw to the canvas")?;
    // Rook draws for an sRGB target, which its own window picks from the
    // surface's formats. A canvas offers none, but gives a view of one:
    // without it every pixel comes out as its light, far too dark.
    let format = config.format.add_srgb_suffix();
    config.view_formats = vec![format];
    surface.configure(&device, &config);
    // Edges smoothed with four samples a pixel, where the adapter can.
    let renderer = rook_render::Renderer::with_antialiasing(
        &adapter,
        device.clone(),
        queue.clone(),
        format,
        rook_render::Antialiasing::Msaa4,
    );
    Ok(View {
        #[cfg(feature = "welded-mesh")]
        welds: welds()?,
        #[cfg(feature = "baked-lod")]
        levels: levels()?,
        renderer,
        surface,
        device,
        config,
        format,
        queue,
        size,
        interactive: false,
        native_resolution,
        sharp: false,
        #[cfg(feature = "rest-lab")]
        rest: rest::Rest::default(),
        density: 1.0,
        pending: Arc::default(),
        scene: Default::default(),
        camera: None,
        install: String::new(),
        time: 0.0,
        sketches: Default::default(),
        #[cfg(feature = "distance-proxy-lab")]
        cpu_samples: Default::default(),
    })
}
use rook_render::{Camera, SceneChange};
#[wasm_bindgen]
pub struct View {
    #[cfg(feature = "welded-mesh")]
    welds: Candidates<welded::Bank>,
    #[cfg(feature = "baked-lod")]
    levels: Candidates<baked::Bank>,
    renderer: rook_render::Renderer,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    config: wgpu::SurfaceConfiguration,
    /// The format frames are drawn in: the canvas's, as sRGB.
    format: wgpu::TextureFormat,
    queue: wgpu::Queue,
    /// The canvas's size in pixels.
    size: (u32, u32),
    interactive: bool,
    native_resolution: bool,
    sharp: bool,
    #[cfg(feature = "rest-lab")]
    rest: rest::Rest,
    density: f32,
    pending: Arc<AtomicU32>,
    /// The page's copy of the worker's scene, equal to it after each packet.
    scene: rook_render::Scene,
    camera: Option<Camera>,
    /// What the first packet brought from Roblox's packages, for the checks.
    install: String,
    time: f32,
    sketches: blueprint::Sketches,
    #[cfg(feature = "distance-proxy-lab")]
    cpu_samples: std::collections::VecDeque<[f64; 3]>,
}
#[wasm_bindgen]
impl View {
    /// The device that actually renders can differ from the startup probe.
    #[cfg(target_arch = "wasm32")]
    pub fn adapter_info(&self) -> JsValue {
        self.device
            .as_webgpu()
            .map(|device| device.adapter_info().into())
            .unwrap_or(JsValue::UNDEFINED)
    }

    /// Read per submission without formatting or parsing the full stats string.
    pub fn at_native_resolution(&self) -> bool {
        self.renderer.scene_size() == self.size
    }

    /// Bound latency independently of the optional higher resolution floor.
    /// The existing resize path tracks changes in display density and zoom.
    pub fn enable_interactive(&mut self, sharp: bool) {
        self.sharp = sharp;
        self.interactive = true;
    }

    /// Staging packets while busy still updates the camera and scene.
    pub fn backlogged(&self) -> bool {
        // A completion callback can arrive more than one display tick
        // after the work finished. Allow one extra pending callback only
        // while the measured GPU window fits the gameplay budget.
        let limit = 2;
        #[cfg(feature = "distance-proxy-lab")]
        let limit = limit
            + u32::from(
                self.renderer
                    .gpu_frame_ms()
                    .is_some_and(|ms| ms < 1000. / 60.),
            );
        self.pending.load(Ordering::Acquire) >= limit
    }

    /// Take a `wire::Packet` and draw it. Returns how many scene entries it changed.
    pub fn frame(&mut self, data: &[u8], time: f32) -> Result<usize, JsValue> {
        self.consume(data, Some(time))
    }
    /// Consume the full delta while the GPU is busy or loading hides the scene.
    /// The next presentation flushes uploads and draws the latest camera.
    pub fn stage(&mut self, data: &[u8]) -> Result<usize, JsValue> {
        self.consume(data, None)
    }

    fn consume(&mut self, data: &[u8], present: Option<f32>) -> Result<usize, JsValue> {
        let packet: wire::Packet = rmp_serde::from_slice(data).map_err(|e| e.to_string())?;
        #[cfg(any(feature = "baked-lod", feature = "welded-mesh"))]
        let packet = {
            let mut packet = packet;
            for mesh in packet.frame.new_meshes_mut() {
                #[cfg(feature = "baked-lod")]
                if self.levels.sizes.contains(&mesh.indices.len())
                    && let Err(error) = self.levels.bank.apply(mesh)
                {
                    // Both validators reject before mutating. A bad optional
                    // entry must never discard an incremental scene packet.
                    web_sys::console::warn_1(&error.into());
                }
                #[cfg(feature = "welded-mesh")]
                if self.welds.sizes.contains(&mesh.positions.len())
                    && let Err(error) = self.welds.bank.apply(mesh)
                {
                    web_sys::console::warn_1(&error.into());
                }
            }
            packet
        };
        if let Some(install) = &packet.install {
            self.install = format!(
                "head {} surfaces {} water {} brdf {}",
                install.head.as_ref().map_or(0, |m| m.positions.len()),
                install.surfaces.as_ref().map_or(0, |[colors, _]| colors.width),
                install.water.as_ref().map_or(0, Vec::len),
                install.brdf_size,
            );
            for file in install.apply(&mut self.renderer) {
                web_sys::console::warn_1(&format!("{file} isn't laid out as expected").into());
            }
        }
        let changes = packet.frame.changes_in(&mut self.scene);
        let changed = match &changes.change {
            SceneChange::None => 0,
            SceneChange::Parts { changed, moved, .. } => changed.len() + moved.len(),
            SceneChange::Full => self.scene.parts.len(),
        };
        changes.apply(&self.scene, &mut self.renderer);
        // A wall-clock upload budget otherwise changes which parts are visible
        // at each checkpoint. Charge late uploads to both arms of the replay.
        #[cfg(feature = "replay")]
        {
            self.renderer.finish_uploads();
            if self.renderer.is_uploading() {
                return Err("pending replay upload".into());
            }
        }
        let Some(time) = present else {
            self.camera = Some(packet.camera);
            return Ok(changed);
        };
        self.present(packet.camera, time)?;
        Ok(changed)
    }

    fn present(&mut self, camera: Camera, time: f32) -> Result<(), JsValue> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            other => return Err(format!("surface {other:?}").into()),
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.format),
            ..Default::default()
        });
        #[cfg(feature = "web-detail")]
        self.renderer
            .set_web_detail(cfg!(feature = "replay") || (self.interactive && !self.sharp));
        // Private walking trials keep the normal upload and queue budgets.
        #[cfg(not(any(feature = "replay", feature = "fixed-detail-lab")))]
        self.renderer.adapt_web_detail();
        // The scene drawn smaller while the GPU's frames take longer than
        // the simulation's step, the GUI still at the canvas's size.
        #[cfg(not(any(feature = "replay", feature = "full-resolution-lab")))]
        self.renderer
            .adapt_render_scale(std::time::Duration::from_secs(1) / 60);
        // Keep timestamps at native resolution in replays and quality trials.
        // The governor discards samples over 250 ms, below this budget.
        #[cfg(any(feature = "replay", feature = "full-resolution-lab"))]
        self.renderer
            .adapt_render_scale(std::time::Duration::from_secs(1));
        #[cfg(feature = "rest-lab")]
        if self.interactive {
            let c = &camera;
            let settled = self.rest.settled(
                time,
                c.position.to_array(),
                c.rotation.to_cols_array(),
                c.fov_y,
            );
            self.renderer
                .set_render_scale(if settled { 1.0 } else { 0.5 });
        }
        let floor = (1.25 / self.density).min(1.0);
        if self.native_resolution {
            self.renderer.set_render_scale(1.0);
        } else if self.sharp && self.renderer.render_scale() < floor {
            self.renderer.set_render_scale(floor);
        }
        self.renderer.set_time(time);
        let (width, height) = self.size;
        self.renderer.render(&view, width, height, &camera);
        #[cfg(feature = "distance-proxy-lab")]
        {
            if self.cpu_samples.len() == 120 {
                self.cpu_samples.pop_front();
            }
            let times = self.renderer.stage_times();
            self.cpu_samples.push_back([
                times.draws.as_secs_f64() * 1000.,
                self.renderer.record_time().as_secs_f64() * 1000.,
                self.renderer.draw_counts().main.triangles as f64,
            ]);
        }
        self.queue.present(frame);
        if self.interactive {
            let pending = Arc::clone(&self.pending);
            pending.fetch_add(1, Ordering::Release);
            self.queue.on_submitted_work_done(move || {
                pending.fetch_sub(1, Ordering::Release);
            });
        }
        self.camera = Some(camera);
        self.time = time;
        Ok(())
    }
    /// The canvas is `width` by `height` pixels now, and the game's GUI
    /// is laid out at `gui_width` by `gui_height` (the page's CSS pixels;
    /// 0 for the canvas's own): the frames after this are drawn at the
    /// canvas's size, every length the game gives in pixels a GUI pixel.
    /// A canvas size with nothing to draw into is ignored.
    pub fn resize(&mut self, width: u32, height: u32, gui_width: u32, gui_height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let gui = (gui_width > 0 && gui_height > 0).then_some((gui_width, gui_height));
        self.density = gui.map_or(1., |(_, h)| height as f32 / h as f32);
        self.renderer.set_gui_size(gui);
        if (width, height) == self.size {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.renderer.size_targets(width, height);
        self.size = (width, height);
    }
    /// Where the last frame's camera was.
    pub fn camera(&self) -> Vec<f32> {
        self.camera
            .map_or(Vec::new(), |c| c.position.to_array().to_vec())
    }
    /// What the page's scene holds, for the checks.
    pub fn stats(&self) -> String {
        let s = &self.scene;
        let post = &s.post;
        let draws = self.renderer.draw_counts();
        let times = self.renderer.stage_times();
        let (shadow_hits, shadow_misses) = self.renderer.shadow_cache_counts();
        let (particles, particle_calls) = self.renderer.particle_counts();
        let stats = format!(
            concat!(
                "{} heads {} parts {} meshes {} lights {} emitters {} beams {} highlights {} sun {:?}",
                " trails {} wires {} bloom {} rays {} dof {} blur {} colorCorrection {}",
                " shadowSoftness {} mainTriangles {} shadowTriangles {} reducedSlots {} lodSavedTriangles {}",
                " lodScale {:.2} multiLevelMeshes {} particles {} particleCalls {} mainCalls {} shadowCalls {} effectsAndGuiCpuMs {:.3} lightsCpuMs {:.3} recordCpuMs {:.3}",
                " samples {} renderScale {:.2} sceneSize {}x{} gpuFrameMs {} mapless {}",
                " occludedInstances {} gpuDrivenDraws {} hlodGroups {} lightReferences {} shadowHits {} shadowMisses {} maplessDraws {} bundleHits {} bundleMisses {}",
            ),
            self.install,
            s.parts
                .iter()
                .filter(|p| p.shape == rook_render::DrawShape::Head)
                .map(|p| format!("{:?}/{:?}/{}", p.position, p.size, p.transparency))
                .collect::<Vec<_>>()
                .join(";"),
            s.parts.len(),
            s.meshes.len(),
            s.lights.len(),
            s.emitters.iter().flatten().count(),
            s.beams.iter().flatten().count(),
            s.highlights.len(),
            s.lighting.sun_direction,
            s.trails.iter().flatten().count(),
            s.floor_wires.iter().flatten().count(),
            post.bloom.is_some(),
            post.sun_rays.is_some(),
            post.depth_of_field.is_some(),
            post.blur,
            !post.color.is_identity(),
            s.lighting.shadow_softness,
            draws.main.triangles,
            draws.shadow.triangles,
            draws.main.reduced_instances,
            draws.main.triangles_saved,
            self.renderer.detail_distance_scale(),
            s.meshes
                .values()
                .filter(|m| !m.levels.starts.is_empty())
                .count(),
            particles,
            particle_calls,
            draws.main.calls,
            draws.shadow.calls,
            times.effects.as_secs_f64() * 1000.0,
            times.lights.as_secs_f64() * 1000.0,
            self.renderer.record_time().as_secs_f64() * 1000.0,
            self.renderer.antialiasing().samples(),
            self.renderer.render_scale(),
            self.renderer.scene_size().0,
            self.renderer.scene_size().1,
            self.renderer
                .gpu_frame_ms()
                .map_or("none".to_owned(), |ms| format!("{ms:.2}")),
            u8::from(cfg!(feature = "mapless-lab")),
            draws.main.occluded_instances,
            self.renderer.gpu_driven_draws(),
            draws.main.hlod_groups + draws.shadow.hlod_groups,
            self.renderer.light_references(),
            shadow_hits,
            shadow_misses,
            draws.main.mapless_draws,
            self.renderer.bundle_counts().0,
            self.renderer.bundle_counts().1,
        );
        #[cfg(feature = "distance-proxy-lab")]
        let stats = {
            let mut stats = stats;
            #[cfg(feature = "web-detail")]
            {
                use std::fmt::Write;
                write!(
                    &mut stats,
                    " distantInstances {}",
                    draws.main.distant_instances
                )
                .unwrap();
            }
            let n = self.cpu_samples.len();
            if n > 0 {
                use std::fmt::Write;
                let percentile = |column: usize, percent: usize| {
                    let mut samples: Vec<_> =
                        self.cpu_samples.iter().map(|row| row[column]).collect();
                    samples.sort_unstable_by(f64::total_cmp);
                    samples[(n * percent).div_ceil(100) - 1]
                };
                write!(&mut stats,
                    " proxyInstances {} cpuSamples {} drawPrepP50Ms {:.3} drawPrepP95Ms {:.3} recordP50Ms {:.3} recordP95Ms {:.3} peakMainTriangles {:.0} instancesCpuMs {:.3} passesCpuMs {:.3}",
                    draws.main.proxy_instances, n, percentile(0, 50), percentile(0, 95),
                    percentile(1, 50), percentile(1, 95), percentile(2, 100),
                    times.instances.as_secs_f64() * 1000., times.passes.as_secs_f64() * 1000.).unwrap();
            }
            stats
        };
        stats
    }
}
