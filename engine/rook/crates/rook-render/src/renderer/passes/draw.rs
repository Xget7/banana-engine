//! Drawing a frame: the shadow pass, the sky, then parts and images.

use super::effects::particles::ParticleRun;
use super::effects::ribbons::RibbonRun;
use super::*;
use crate::batch::CULL_SLOTS;
use crate::batch::cull::{seen_runs, visible_spans};
use crate::batch::occlusion::Coverage;
use crate::lighting::local::Face;
use crate::renderer::draws::detail::DetailView;
use crate::renderer::draws::runs::{Pipe, Runs, Source};
use crate::renderer::passes::highlights::HighlightRun;
use crate::renderer::passes::tonemap::FrameViews;
use crate::renderer::passes::transparent::TransparentRun;

/// The smallest render scale ([`Renderer::set_render_scale`]): a quarter
/// of the target's width and height.
pub(crate) const MIN_RENDER_SCALE: f32 = 0.25;

// Amortize the coverage grid and extra per-slot work on large worlds.
const LARGE_WORLD_ENTRIES: usize = 10_000;

impl Renderer {
    /// Use screen-space mesh and material detail in the main world. The
    /// setting is separate from render scale and never changes viewport UI.
    #[cfg(feature = "web-detail")]
    pub fn set_web_detail(&mut self, active: bool) {
        self.web_detail = active;
    }

    #[cfg(feature = "projected-size-lab")]
    pub(in crate::renderer) fn distance_detail(&self) -> bool {
        #[cfg(feature = "web-detail")]
        return self.web_detail && self.world.entries > LARGE_WORLD_ENTRIES;
        #[cfg(not(feature = "web-detail"))]
        true
    }

    /// Cumulative (reused, redrawn) shadow maps in the cache experiment.
    /// Frames without a shadow map contribute to neither counter.
    pub fn shadow_cache_counts(&self) -> (u64, u64) {
        #[cfg(feature = "shadow-cache-lab")]
        {
            (self.shadow_cache.hits, self.shadow_cache.misses)
        }
        #[cfg(not(feature = "shadow-cache-lab"))]
        {
            (0, 0)
        }
    }

    /// Upload the instances changed since the last frame (scattered into
    /// place by `encoder`'s commands), and the transparent ones `view`
    /// reaches sorted back to front for `camera`. Returns the transparent
    /// draws.
    fn upload_instances(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        camera: &Camera,
        view: &Frustum,
        margin: f32,
    ) -> Vec<TransparentRun> {
        {
            profiling::scope!("opaque and layers");
            let world = &mut self.world;
            #[cfg(feature = "spatial-chunks-lab")]
            world.opaque.index_space();
            (world.opaque).upload(&self.device, &self.queue, encoder, &self.scatter);
            (world.layers).upload(&self.device, &self.queue, encoder, &self.scatter);
            rook_types::gauge!(RenderSlots, world.opaque.slots() + world.layers.slots());
        }
        (self.world.transparent).upload(&self.device, &self.queue, camera, view, margin)
    }

    /// Make the targets a `width` × `height` frame draws into, as a
    /// surface is configured: a frame at a new size otherwise makes them
    /// itself, and a driver can take a long time over the first ones.
    pub fn size_targets(&mut self, width: u32, height: u32) {
        let scene = self.scene_size_for(width, height);
        self.depth_view(scene.0, scene.1);
        self.tonemap.frame(&self.device, (width, height), scene);
    }

    /// Draw the scene at `scale` of the target's width and height from
    /// the next frame on, stretched over the target by the tone pass, the
    /// GUI still at the target's own size: from a quarter to one, where
    /// the scene is drawn at the target's size as without a scale.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.render_scale = if scale.is_nan() {
            1.0
        } else {
            scale.clamp(MIN_RENDER_SCALE, 1.0)
        };
    }

    /// Lay the GUI out at `size` pixels from the next frame on, whatever
    /// the target's size, as a page lays it out in CSS pixels over a
    /// canvas of the display's: every length the GUI and the game give in
    /// pixels is one of these, drawn at the target's pixels. `None` (as
    /// at first) lays it out at the target's own size.
    pub fn set_gui_size(&mut self, size: Option<(u32, u32)>) {
        self.gui_size = size.map(|(w, h)| (w.max(1), h.max(1)));
    }

    /// The size the scene is drawn at for a `width` × `height` target.
    fn scene_size_for(&self, width: u32, height: u32) -> (u32, u32) {
        let scale = self.render_scale;
        if scale == 1.0 {
            return (width, height);
        }
        let side = |v: u32| ((v as f32 * scale).round() as u32).max(1);
        (side(width), side(height))
    }

    /// The depth target's view, and a depth-only view of it to read.
    fn depth_view(&mut self, width: u32, height: u32) -> (wgpu::TextureView, wgpu::TextureView) {
        if let Some((_, view, read, w, h)) = &self.depth
            && *w == width
            && *h == height
        {
            return (view.clone(), read.clone());
        }
        let scene = self.scene_target;
        let texture = scene.texture(
            &self.device,
            "rook depth",
            scene.depth,
            (width, height),
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let view = texture.create_view(&Default::default());
        let read = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("rook depth read"),
            aspect: wgpu::TextureAspect::DepthOnly,
            ..Default::default()
        });
        self.depth = Some((texture, view.clone(), read.clone(), width, height));
        (view, read)
    }

    /// Draw the scene into `target` (a view of a `color_format` texture):
    /// into the frame, then through the tone curve onto `target`. Mesh
    /// files and images queued for upload go up first, within a per-frame
    /// budget.
    pub fn render(&mut self, target: &wgpu::TextureView, width: u32, height: u32, camera: &Camera) {
        profiling::scope!("Renderer::render");
        let start = crate::Instant::now();
        self.upload_files(UploadBudget::frame());
        let mut times = StageTimes::default();
        let mut lap = start;
        let mut stage = |time: &mut std::time::Duration| {
            let now = crate::Instant::now();
            *time = now - lap;
            lap = now;
        };
        stage(&mut times.uploads);
        let l = self.lighting;
        let aspect = width as f32 / height.max(1) as f32;
        // Every length given in pixels is one of the GUI's.
        let gui_size = self.gui_size.unwrap_or((width.max(1), height.max(1)));
        self.gui
            .set_density(&self.device, height.max(1) as f32 / gui_size.1 as f32);
        let sun = l.sun_direction.normalize_or(Vec3::Y);
        let shadow =
            (l.global_shadows && l.sun_shadow_maps).then(|| cascades::fit(camera, aspect, sun));
        if shadow.is_some() {
            self.allocate_shadow_map();
        }
        let voxel_sun = (l.sun_in_voxels() && sun.y > 0.0).then_some(sun);
        // What each pass can see; batches wholly outside draw nothing.
        let view_proj = camera.view_projection(aspect);
        let view = Frustum::of(view_proj);
        let margin = MOTION_STUDS.max(self.terrain.wave_size.abs());
        let globals = self.write_globals(camera, (aspect, gui_size.1), sun, shadow);
        let lamp_faces =
            self.lights
                .prepare_maps(&self.device, &self.queue, camera.position, l.pixel_lights);
        for face in &lamp_faces {
            let globals = Globals {
                shadow_view_proj: face.view_proj.to_cols_array_2d(),
                ..globals
            };
            let (buffer, _) = &self.lamp_globals[face.layer];
            self.queue
                .write_buffer(buffer, 0, bytemuck::bytes_of(&globals));
        }

        stage(&mut times.setup);
        // One command buffer for the whole frame, uploads' copies first.
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rook frame"),
            });
        if let Some(clock) = &mut self.frame_clock {
            clock.begin(&mut encoder);
        }
        #[cfg(feature = "shadow-cache-lab")]
        if std::mem::take(&mut self.pool.shadow_dirty) || self.world.opaque.has_changes() {
            self.shadow_cache.invalidate();
        }
        #[cfg(feature = "distance-proxy-lab")]
        {
            let screen = self
                .distance_detail()
                .then(|| crate::batch::cull::Footprint::new(view_proj, height));
            self.world.transparent.set_screen(screen);
        }
        let transparent_runs = {
            profiling::scope!("upload instances");
            self.upload_instances(&mut encoder, camera, &view, margin)
        };
        // The ViewportFrames' pictures out of date, before the GUI binds
        // the images it draws.
        let mut viewport_runs = self.viewport_draws(&mut encoder);
        if let Some(views) = self.take_viewport_views() {
            self.gui.set_viewports(views);
        }

        stage(&mut times.instances);
        let ribbon_runs = self.upload_ribbons(camera, &view);
        let particle_runs = self.upload_particles(camera, &view);
        let world_gui_runs = (self.gui).upload(
            &self.device,
            &self.queue,
            &self.images,
            &self.lights,
            (camera, &view),
            gui_size,
        );
        stage(&mut times.effects);

        let (highlight_runs, looks) = self.highlights.upload(&self.device, &self.queue);
        // Each pass's draws, joined into runs that share what's bound.
        let (mut shadow_runs, [mut main_runs, mut mask_runs], starts, draw_shadow, mut lamp_runs) =
            self.build_draws(
                (shadow, camera),
                &view,
                (margin, view_proj, height),
                (transparent_runs, &world_gui_runs),
                highlight_runs,
                (&viewport_runs, &lamp_faces),
            );

        #[cfg(feature = "gpu-driven-lab")]
        {
            let whole = shadow.map(|_| cascades::whole(camera, aspect, sun));
            self.filter_draws(
                &mut encoder,
                &main_runs,
                starts[CASCADES],
                &view,
                whole,
                margin,
            );
        }
        stage(&mut times.draws);
        let scene_size = self.scene_size_for(width, height);
        let (depth, depth_read) = self.depth_view(scene_size.0, scene_size.1);
        let views = self
            .tonemap
            .frame(&self.device, (width, height), scene_size);
        let highlighted = !mask_runs.runs.is_empty();
        // The depth is kept past the main pass only for a pass that reads
        // it: on a tiled GPU, and with samples, storing it costs most.
        let keep_depth = highlighted || self.post.reads_depth(sun);
        self.lights.fill(
            &self.queue,
            &mut encoder,
            camera,
            l.environment_diffuse > 0.0,
            voxel_sun,
            l.pixel_lights,
        );
        stage(&mut times.lights);
        self.update_sky_cube(&mut encoder);
        // A ViewportFrame can sit in a CanvasGroup: its picture first.
        self.record_viewports(&mut encoder, &mut viewport_runs, &starts[CASCADES + 2..]);
        self.gui.record_groups(&self.queue, &mut encoder);
        if draw_shadow {
            self.shadow_passes(&mut encoder, &mut shadow_runs, &starts[..CASCADES]);
        }
        let lamp_starts = &starts[CASCADES + 2 + viewport_runs.len()..];
        self.lamp_passes(&mut encoder, &lamp_faces, &mut lamp_runs, lamp_starts);
        self.blueprints
            .record_depth(&self.device, &mut encoder, &self.bind_group, scene_size);
        self.main_pass(
            &mut encoder,
            (&views, &depth, keep_depth),
            &mut main_runs,
            starts[CASCADES],
            (&ribbon_runs, &particle_runs, &world_gui_runs),
        );
        if highlighted {
            self.highlight_pass(
                &mut encoder,
                [&views.mask, &depth],
                &mut mask_runs,
                starts[CASCADES + 1],
            );
        }
        let looks = highlighted.then_some(&looks);
        let sizes = (gui_size, (width, height));
        let gui = (self.gui).record(&self.queue, &mut encoder, &views.gui, sizes);
        let post = self.post.record(
            (&self.device, &self.queue),
            &mut encoder,
            (&views.frame, &depth_read),
            (camera, aspect, sun),
            (scene_size, scene_size.1 as f32 / gui_size.1 as f32),
        );
        let post_views = &self.post;
        self.tonemap.bind(
            &self.device,
            || post_views.tone_views(),
            post_views.views_changed,
        );
        self.tonemap.record(
            &self.queue,
            &mut encoder,
            target,
            (l.tonemapper, post, self.post.color()),
            (looks, gui),
            self.frame_clock.as_ref().and_then(FrameClock::end_writes),
        );
        if let Some(timer) = &mut self.timer {
            timer.shadowed = draw_shadow;
        }
        let shadow_counts = shadow_runs
            .iter()
            .fold(PassCounts::default(), |sum, runs| sum + runs.counts);
        rook_types::count!(ShadowDraws, shadow_counts.draws);
        rook_types::count!(
            ShadowRuns,
            shadow_runs.iter().map(|r| r.runs.len()).sum::<usize>()
        );
        rook_types::count!(MainDraws, main_runs.counts.draws);
        rook_types::count!(MainRuns, main_runs.runs.len());
        rook_types::count!(MainCuts, main_runs.cuts.len());
        self.draw_counts = DrawCounts {
            shadow: shadow_counts,
            main: main_runs.counts,
        };
        let commands = {
            profiling::scope!("finish");
            encoder.finish()
        };
        self.queue.submit([commands]);
        if let Some(clock) = &mut self.frame_clock {
            clock.submitted(&self.queue);
        }
        stage(&mut times.passes);
        self.stage_times = times;
        self.scene_size = scene_size;
        self.record_time = start.elapsed();
    }

    /// End a frame that draws nothing (the window has no image to draw
    /// into, as when it's minimized): the scene's changes taken since the
    /// last frame still go to the GPU. wgpu holds every write, and every
    /// buffer it was written to, until something is submitted, so frames
    /// that never submit would hold more GPU memory every frame.
    pub fn submit_undrawn(&mut self) {
        profiling::scope!("Renderer::submit_undrawn");
        self.queue.submit([]);
    }

    /// The lighting, camera and sky the shaders read this frame.
    fn write_globals(
        &mut self,
        camera: &Camera,
        (aspect, height): (f32, u32),
        sun: Vec3,
        shadow: Option<Cascades>,
    ) -> Globals {
        let l = self.lighting;
        let discs = (l.sun_disc.map(|d| d.0).into_iter()).chain(l.moon.map(|moon| moon.image));
        for hash in (l.skybox.into_iter().flatten()).chain(discs) {
            if self.images.contains(&hash) {
                self.ensure_group(lone_image(Some(hash)));
            }
        }
        self.update_table();
        let mut sky_images = [[0; 4]; 2];
        for (i, hash) in l.skybox.iter().flatten().enumerate() {
            sky_images[i / 4][i % 4] = self.image_slots(&lone_image(Some(*hash)))[0];
        }
        let mut sun_half_width = 0.0;
        if let Some((hash, degrees)) = l.sun_disc {
            sky_images[1][2] = self.image_slots(&lone_image(Some(hash)))[0];
            sun_half_width = (degrees.to_radians() * 0.5).tan();
        }
        let rgb = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        let mut moon = [0.0; 4];
        if let Some(m) = l.moon {
            sky_images[1][3] = self.image_slots(&lone_image(Some(m.image)))[0];
            moon = rgb(m.direction.to_array(), (m.degrees.to_radians() * 0.5).tan());
        }
        let globals = Globals {
            sun_dir: rgb(sun.to_array(), sun_half_width),
            sun_color: rgb(l.sun_color, if l.air.is_some() { SUN_IN_AIR } else { SUN }),
            fill_color: if l.sun_shadow_maps {
                [0.0; 4]
            } else {
                rgb(l.fill_color, 0.0)
            },
            ambient: rgb(l.ambient, 0.0),
            outdoor_ambient: rgb(l.outdoor_ambient, 0.0),
            moon,
            night: [
                l.moon.map_or(0.0, |moon| moon.brightness),
                l.stars.opacity,
                0.0,
                0.0,
            ],
            fog_color: l.air.map_or_else(
                || rgb(l.fog_color, 0.0),
                |air| rgb(air.color.map(|c| c * c), air.extinction()),
            ),
            fog_range: [
                l.air.map_or(l.fog_start, |air| air.start),
                l.air.map_or(l.fog_end, |air| air.offset.max(0.0)),
                l.exposure,
                crate::renderer::passes::viewports::pixel_studs(camera, height),
            ],
            shadow: shadow.map_or([0.0; 4], |_| cascades::split_uniform()),
            cascade_view_proj: shadow.map_or([[[0.0; 4]; 4]; CASCADES], |views| {
                views.map(|view| view.view_proj.to_cols_array_2d())
            }),
            cascade: shadow.map_or([[0.0; 4]; CASCADES], |views| {
                views.map(|view| Filter::uniform(l.shadow_softness, view))
            }),
            sky_top: rgb(l.sky_top, l.environment_diffuse),
            sky_horizon: rgb(l.sky_horizon, l.environment_specular),
            sky_bottom: rgb(l.sky_bottom, f32::from(u8::from(l.own_sky))),
            sky_tint: rgb(
                l.sky_tint.low,
                match l.tonemapper {
                    Tonemapper::Default => l.sky_haze,
                    Tonemapper::Retro => -1.0,
                },
            ),
            sky_tint_high: rgb(l.sky_tint.high, 0.0),
            sky_irradiance: {
                let mut light = l
                    .sky_irradiance
                    .unwrap_or_else(|| flat_irradiance(l.sky_top, l.sky_horizon, l.sky_bottom))
                    .map(|c| rgb(c, 0.0));
                light[0][3] = l.air.map_or(0.0, |air| air.sky_extinction());
                light[1][3] = l.air.map_or(0.0, |air| air.glare);
                let falloff = l.air.map_or([0.0; 3], |air| air.glare_falloff());
                for (side, power) in light[2..].iter_mut().zip(falloff) {
                    side[3] = power;
                }
                light[5][3] = l.air.map_or(1.0, |air| air.sky_falloff());
                light
            },
            sky_images,
            ..self.view_globals(camera, aspect)
        };
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        for (view, (buffer, _)) in shadow.iter().flatten().zip(&self.shadow_globals) {
            let globals = Globals {
                shadow_view_proj: view.view_proj.to_cols_array_2d(),
                ..globals
            };
            self.queue
                .write_buffer(buffer, 0, bytemuck::bytes_of(&globals));
        }
        globals
    }

    /// What every world's globals share: `camera`'s view, the faces' image
    /// axes, the clock and wind. Unlit: no sun, ambient, sky or fog, no
    /// shadows, exposure 0; each world sets its own.
    pub(crate) fn view_globals(&self, camera: &Camera, aspect: f32) -> Globals {
        let rgb = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        let mut faces = [[0.0; 4]; 12];
        for face in NormalId::ALL {
            let (right, up) = face.image_axes();
            faces[face.index() * 2] = rgb(right.to_array(), rook_types::SURFACE_TILE_STUDS);
            faces[face.index() * 2 + 1] = rgb(up.to_array(), 0.0);
        }
        let mut sky_faces = [[0.0; 4]; 18];
        for (i, (dir, right, up)) in SKYBOX_FACES.iter().enumerate() {
            sky_faces[i * 3] = rgb(dir.to_array(), 0.0);
            sky_faces[i * 3 + 1] = rgb(right.to_array(), 0.0);
            sky_faces[i * 3 + 2] = rgb(up.to_array(), 0.0);
        }
        Globals {
            view_proj: camera.view_projection(aspect).to_cols_array_2d(),
            camera_pos: rgb(camera.position.to_array(), 1.0),
            shadow_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            faces,
            sky_from_clip: camera.sky_from_clip(aspect).to_cols_array_2d(),
            sky_faces,
            terrain: [
                self.time,
                self.terrain.wave_size,
                self.terrain.wave_speed,
                self.terrain.grass_reach,
            ],
            wind: rgb(self.terrain.wind.to_array(), self.water_phase as f32),
            ..bytemuck::Zeroable::zeroed()
        }
    }

    /// Depth from the sun into the shadow map.
    fn shadow_passes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        runs: &mut [Runs; CASCADES],
        starts: &[usize],
    ) {
        profiling::scope!("shadow passes");
        for (i, (runs, &start)) in runs.iter_mut().zip(starts).enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rook shadow map"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_layers[i],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: self
                    .timer
                    .as_ref()
                    .and_then(|t| t.shadow_writes(i == 0, i == CASCADES - 1)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.shadow_globals[i].1, &[]);
            self.record(&self.world, &mut pass, runs, start, |_, _| {});
        }
    }

    fn lamp_passes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        faces: &[Face],
        runs: &mut [Runs],
        starts: &[usize],
    ) {
        profiling::scope!("lamp map passes");
        for ((face, runs), &start) in faces.iter().zip(runs).zip(starts) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rook lamp map"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.lights.map_layer(face.layer),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.lamp_globals[face.layer].1, &[]);
            self.record(&self.world, &mut pass, runs, start, |_, _| {});
        }
    }

    /// The sky, the parts, the effects and the world GUI into the frame
    /// (through its samples, with them), the depth kept after if
    /// `keep_depth`.
    fn main_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (views, depth, keep_depth): (&FrameViews, &wgpu::TextureView, bool),
        runs: &mut Runs,
        start: usize,
        (ribbons, particles, world_gui): (&[RibbonRun], &[ParticleRun], &WorldRuns),
    ) {
        profiling::scope!("main pass");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rook parts"),
            // The sky covers every pixel first.
            color_attachments: &[Some(SceneTarget::color_attachment(
                &views.frame,
                views.samples.as_ref(),
                wgpu::Color::BLACK,
            ))],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: if keep_depth {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                }),
                stencil_ops: (self.scene_target.depth).has_stencil_aspect().then_some(
                    wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Discard,
                    },
                ),
            }),
            timestamp_writes: self.timer.as_ref().map(|t| t.writes(0)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_bind_group(1, &self.main_bind_group, &[]);
        pass.set_bind_group(3, &self.lights.bind_group, &[]);
        // The table, or the defaults' set until a run binds its own: the
        // world GUI's canvases share this group, so one is bound before
        // any of them draws.
        pass.set_bind_group(2, self.group(&lone_image(None)), &[]);
        self.record_sky(&mut pass);
        self.record_stars(&mut pass);
        self.record_disc(&mut pass, self.lighting.sun_disc.map(|sun| sun.0), 6);
        self.record_disc(&mut pass, self.lighting.moon.map(|moon| moon.image), 7);
        let mut drawn = 0;
        self.record(&self.world, &mut pass, runs, start, |pass, canvases| {
            self.gui.record_world(pass, &world_gui[drawn..canvases]);
            // The canvases bind their own group 3; the parts' groups 0 to
            // 2 stay (`WorldGui::group_layout`).
            pass.set_bind_group(3, &self.lights.bind_group, &[]);
            drawn = canvases;
        });
        self.record_ribbons(&mut pass, ribbons);
        self.record_particles(&mut pass, particles);
        self.blueprints.record(&mut pass);
        pass.set_bind_group(1, &self.main_bind_group, &[]);
        pass.set_bind_group(2, self.group(&lone_image(None)), &[]);
        // Canvases nearer than every transparent part, and those on top.
        self.gui
            .record_world(&mut pass, &world_gui[runs.canvases_cut()..]);
    }

    /// Each pass's draws, joined into runs that share what's bound, with
    /// their arguments uploaded: (the shadow, main and Highlight mask
    /// passes, where each pass's arguments start, then each of
    /// `viewports`' after them, whether to redraw the shadow map).
    /// The world GUI's canvases cut into the
    /// transparent draws where they sort among them.
    fn build_draws(
        &mut self,
        (shadow, camera): (Option<Cascades>, &Camera),
        view: &Frustum,
        (margin, view_proj, _height): (f32, glam::Mat4, u32),
        (transparent_runs, world_gui): (Vec<TransparentRun>, &WorldRuns),
        highlight_runs: Vec<HighlightRun>,
        (viewports, lamps): (&[(u64, Runs)], &[Face]),
    ) -> ([Runs; CASCADES], [Runs; 2], Vec<usize>, bool, Vec<Runs>) {
        profiling::scope!("build draws");
        let detail = DetailView::of(camera);
        let mut shadow_runs: [Runs; CASCADES] = std::array::from_fn(|i| {
            let mut runs = Runs::seen_from(detail);
            runs.cascade = i;
            runs
        });
        let mut main_runs = Runs::seen_from(detail);
        #[cfg(feature = "projected-size-lab")]
        if self.distance_detail() {
            #[cfg(feature = "distance-proxy-lab")]
            {
                main_runs.enable_proxies(super::viewports::pixel_studs(camera, _height));
            }
            main_runs.footprint = Some(crate::batch::cull::Footprint::new(view_proj, _height));
        }
        let world = &self.world;
        // The sun's whole view, not just the camera's: a part off screen
        // still shadows what's on it.
        let sun_views = shadow.map(|views| views.map(|s| Frustum::of(s.view_proj)));
        let workers = &rook_platform::get().workers;
        let cascade_seen = |i: usize| {
            sun_views
                .as_ref()
                .map(|suns| world.opaque.seen(&suns[i], margin))
        };
        let ((seen, shadowed), layers_seen) = workers.join(
            || {
                workers.join(
                    || world.opaque.seen(view, margin),
                    || {
                        let (near, (middle, far)) = workers.join(
                            || cascade_seen(0),
                            || workers.join(|| cascade_seen(1), || cascade_seen(2)),
                        );
                        [near, middle, far]
                    },
                )
            },
            || world.layers.seen(view, margin),
        );
        for (i, shadowed) in shadowed.iter().enumerate() {
            let (Some(suns), Some(shadowed)) = (&sun_views, shadowed) else {
                continue;
            };
            let sun = &suns[i];
            let visible = world.opaque.opaque_view(sun, margin);
            #[cfg(feature = "prepared-visibility-lab")]
            let visible = visible.for_shadow(camera, &self.lighting, i, shadow.unwrap()[i]);
            for k in (0..shadowed.len()).filter(|&k| shadowed[k]) {
                self.push_opaque(
                    world,
                    &mut shadow_runs[i],
                    Pipe::Shadow,
                    (sun, margin, None),
                    &visible,
                    k,
                );
            }
        }
        // A canvas farther than a transparent part it overlaps on the
        // screen is drawn before it, so the part covers it; those nearer
        // than every part are drawn after the effects (`main_pass`).
        let distances = world.transparent.distances();
        let nearest = distances.last().copied().unwrap_or(f32::INFINITY);
        let among = (world_gui.iter())
            .take_while(|d| !d.on_top && d.distance.powi(2) > nearest)
            .map(|d| {
                (
                    crate::renderer::passes::cuts::Rect::of(view_proj, d.corners),
                    d.distance.powi(2),
                )
            })
            .collect::<Vec<_>>();
        let instances =
            (world.transparent.picks().iter().zip(distances)).map(|(&(_, w), &d)| (w, d));
        let places = (self.cuts).places(view_proj, margin, instances, &among);
        let coverage = (cfg!(feature = "visibility-lab") && world.entries > LARGE_WORLD_ENTRIES)
            .then(|| {
                // Never use a block the camera's size filter can omit.
                #[cfg(feature = "projected-size-lab")]
                let draws = |bounds| {
                    !main_runs
                        .footprint
                        .is_some_and(|screen| screen.tiny(bounds))
                };
                #[cfg(not(feature = "projected-size-lab"))]
                let draws = |_| true;
                Coverage::build(&world.opaque, &seen, view_proj, draws)
            });
        let seen = (seen, layers_seen);
        self.push_world(
            world,
            &mut main_runs,
            (view, margin, coverage.as_ref()),
            seen,
            transparent_runs,
            &places,
        );
        #[cfg(feature = "gpu-driven-lab")]
        {
            main_runs.coverage = coverage;
        }
        let mut mask_runs = Runs::seen_from(detail);
        for (key, on_top, instances) in highlight_runs {
            let Some(mesh) = self.meshes.get(&key.shape) else {
                continue;
            };
            let pipe = if on_top {
                Pipe::HighlightOnTop
            } else {
                Pipe::HighlightOccluded
            };
            let source = Source::Highlights;
            let picked = |at: u32| self.highlights.picks()[at as usize];
            self.push_draws(
                &mut mask_runs,
                pipe,
                source,
                mesh,
                &key,
                instances,
                None,
                None,
                picked,
            );
        }
        #[cfg(feature = "shadow-cache-lab")]
        let draw_shadow = {
            if shadow_runs.iter().any(|runs| runs.animated_shadow) {
                self.shadow_cache.invalidate();
            }
            let args: Vec<&[u8]> = shadow_runs
                .iter()
                .map(|runs| bytemuck::cast_slice(&runs.args))
                .collect();
            let redraw = self.shadow_cache.redraw(shadow, margin, &args);
            if !redraw {
                // Omit cached draws from argument upload, GPU culling and statistics.
                shadow_runs = std::array::from_fn(|_| Runs::seen_from(detail));
            }
            redraw
        };
        #[cfg(not(feature = "shadow-cache-lab"))]
        let draw_shadow = shadow.is_some();
        let lamp_runs: Vec<Runs> = lamps
            .iter()
            .map(|face| self.lamp_casters(face, margin, detail))
            .collect();
        let mut passes: Vec<&Runs> = shadow_runs.iter().collect();
        passes.extend([&main_runs, &mask_runs]);
        passes.extend(viewports.iter().map(|(_, runs)| runs));
        passes.extend(&lamp_runs);
        let starts = self.upload_args(&passes);
        (
            shadow_runs,
            [main_runs, mask_runs],
            starts,
            draw_shadow,
            lamp_runs,
        )
    }

    fn lamp_casters(&self, face: &Face, margin: f32, detail: DetailView) -> Runs {
        let world = &self.world;
        let view = Frustum::of(face.view_proj);
        let mut runs = Runs::seen_from(detail);
        let seen = world.opaque.seen(&view, margin);
        let visible = world.opaque.opaque_view(&view, margin);
        for k in (0..seen.len()).filter(|&k| seen[k]) {
            let (key, ..) = world.opaque.draw(k);
            if self.meshes.get(&key.shape).is_some_and(|mesh| mesh.terrain) {
                continue;
            }
            self.push_opaque(
                world,
                &mut runs,
                Pipe::Shadow,
                (&view, margin, None),
                &visible,
                k,
            );
        }
        runs
    }

    /// Add `world`'s draws seen by `view` to `runs`: its opaque batches
    /// `seen.0` says are in view, then images on opaque parts (before
    /// transparent parts, so a window in front of a decal covers it),
    /// then transparent parts back to front (`transparent_runs`), cut
    /// before each instance `places` names for the world GUI's canvases.
    pub(crate) fn push_world(
        &self,
        world: &World,
        runs: &mut Runs,
        (view, margin, coverage): (&Frustum, f32, Option<&Coverage>),
        (opaque_seen, layers_seen): (Vec<bool>, Vec<bool>),
        transparent_runs: Vec<TransparentRun>,
        places: &[u32],
    ) {
        let visible = world.opaque.opaque_view(view, margin);
        for k in (0..opaque_seen.len()).filter(|&k| opaque_seen[k]) {
            self.push_opaque(
                world,
                runs,
                Pipe::Opaque,
                (view, margin, coverage),
                &visible,
                k,
            );
        }
        #[cfg(feature = "distance-proxy-lab")]
        let layers = world.layers.opaque_view(view, margin);
        for k in (0..layers_seen.len()).filter(|&k| layers_seen[k]) {
            let (key, instances, chunks, z) = world.layers.draw(k);
            let Some(mesh) = self.meshes.get(&key.shape) else {
                continue;
            };
            let pipe = if z == crate::renderer::draws::placement::OVER_Z {
                Pipe::Over
            } else {
                Pipe::Layer
            };
            let source = Source::Layers;
            let picked = |at| world.layers.picked(k, at);
            #[cfg(feature = "distance-proxy-lab")]
            if runs.footprint.is_some() && coverage.is_none() {
                layers.selected(k, runs.footprint.filter(|_| !mesh.terrain), |span| {
                    self.push_draws(runs, pipe, source, mesh, key, span, None, None, picked);
                });
                continue;
            }
            for run in seen_runs(view, chunks, CULL_SLOTS, margin, instances) {
                self.push_visible(
                    runs,
                    (pipe, source),
                    mesh,
                    key,
                    run,
                    world.layers.group_source(k),
                    picked,
                    (view, margin, coverage),
                );
            }
        }
        let picked = |at: u32| world.transparent.picks()[at as usize];
        let mut cut = 0;
        for (key, pass, instances) in transparent_runs {
            let Some(mesh) = self.meshes.get(&key.shape) else {
                continue;
            };
            let (pipe, source) = (pass.pipe(mesh.terrain), Source::Transparent);
            let (mut start, end) = (instances.start, instances.end);
            // The canvases placed before each instance of this run, but
            // its first (cut before the run).
            while let Some(&at) = places.get(cut).filter(|&&at| at < end) {
                let upto = cut + places[cut..].partition_point(|&p| p == at);
                if at > start {
                    let run = start..at;
                    self.push_visible(
                        runs,
                        (pipe, source),
                        mesh,
                        &key,
                        run,
                        None,
                        picked,
                        (view, margin, coverage),
                    );
                    start = at;
                }
                runs.cut(upto);
                cut = upto;
            }
            self.push_visible(
                runs,
                (pipe, source),
                mesh,
                &key,
                start..end,
                None,
                picked,
                (view, margin, coverage),
            );
        }
        // Those placed after every part, still before the effects.
        if cut < places.len() {
            runs.cut(places.len());
        }
    }

    /// Add opaque batch `k` of `world`'s draws to `runs` for `pipe`, its
    /// chunks `view` reaches.
    fn push_opaque(
        &self,
        world: &World,
        runs: &mut Runs,
        pipe: Pipe,
        (view, margin, coverage): (&Frustum, f32, Option<&Coverage>),
        visible: &OpaqueView<'_>,
        k: usize,
    ) {
        let (key, ..) = world.opaque.draw(k);
        let Some(mesh) = self.meshes.get(&key.shape) else {
            return;
        };
        // Imported geometry can include terrain. Keep all files and
        // shadows on their original pipelines.
        let pipe = if cfg!(feature = "opaque-part-lab")
            && pipe == Pipe::Opaque
            && !mesh.terrain
            && !matches!(key.shape, DrawShape::File(_))
        {
            Pipe::OpaquePart
        } else {
            pipe
        };
        let picked = |at| world.opaque.picked(k, at);
        #[cfg(feature = "distance-proxy-lab")]
        if (runs.footprint.is_some() || pipe == Pipe::Shadow) && coverage.is_none() {
            visible.selected(k, runs.footprint.filter(|_| !mesh.terrain), |span| {
                #[cfg(feature = "shadow-cache-lab")]
                if pipe == Pipe::Shadow && mesh.animated_shadow {
                    runs.animated_shadow = true;
                }
                self.push_draws(
                    runs,
                    pipe,
                    Source::Opaque,
                    mesh,
                    key,
                    span,
                    None,
                    None,
                    picked,
                );
            });
            return;
        }
        let spans = visible.runs(k);
        #[cfg(feature = "prepared-visibility-lab")]
        let spans = spans.flat_map(|run| visible.prepare(k, run));
        for run in spans {
            #[cfg(feature = "shadow-cache-lab")]
            if pipe == Pipe::Shadow && mesh.animated_shadow {
                runs.animated_shadow = true;
            }
            self.push_visible(
                runs,
                (pipe, Source::Opaque),
                mesh,
                key,
                run,
                world.opaque.group_source(k),
                picked,
                (view, margin, coverage),
            );
        }
    }

    /// Filter only within the original run. This keeps sorted blending and
    /// intervening world UI in order. On-top and mask passes ignore depth.
    #[expect(
        clippy::too_many_arguments,
        reason = "draw bindings and pass visibility"
    )]
    fn push_visible(
        &self,
        runs: &mut Runs,
        (pipe, source): (Pipe, Source),
        mesh: &GpuMesh,
        key: &BatchKey,
        run: std::ops::Range<u32>,
        groups: Option<&crate::batch::Batch>,
        picked: impl Fn(u32) -> (u32, Aabb),
        (view, margin, coverage): (&Frustum, f32, Option<&Coverage>),
    ) {
        #[cfg(feature = "distance-proxy-lab")]
        if source == Source::Transparent && runs.footprint.is_some() && coverage.is_none() {
            self.push_draws(runs, pipe, source, mesh, key, run, groups, None, picked);
            return;
        }
        let prepared = cfg!(feature = "prepared-visibility-lab") && source != Source::Opaque;
        let projected =
            cfg!(feature = "projected-size-lab") && pipe != Pipe::Shadow && !mesh.terrain;
        let dense = cfg!(feature = "visibility-lab") && mesh.level(0).len() >= 3 * 256;
        if !(prepared || dense || projected) || pipe == Pipe::OnTop {
            self.push_draws(runs, pipe, source, mesh, key, run, groups, None, picked);
            return;
        }
        #[cfg(feature = "projected-size-lab")]
        let footprint = runs.footprint.filter(|_| projected);
        // A decal's slope-dependent depth bias can pull it through a surface.
        // Terrain can move in the shader. Static meshes need no wave padding.
        let occlusion = coverage
            .filter(|_| dense && pipe != Pipe::Layer)
            .map(|grid| (grid, if mesh.terrain { margin } else { 0. }));
        for span in visible_spans(run, |at| {
            let b = picked(at).1;
            #[cfg(feature = "projected-size-lab")]
            if footprint.is_some_and(|screen| screen.tiny(b)) {
                return false;
            }
            view.sees(b, margin)
        }) {
            self.push_draws(
                runs, pipe, source, mesh, key, span, groups, occlusion, &picked,
            );
        }
    }

    /// Build the sky's reflection cube again if the sky changed: from the
    /// skybox once all six images are up, else from the plain sky.
    fn update_sky_cube(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let l = self.lighting;
        let images = l.skybox.and_then(|hashes| {
            let views = hashes.map(|h| self.images.get(&h).map(|i| &i.linear));
            views
                .iter()
                .all(Option::is_some)
                .then(|| (hashes, views.map(|v| v.unwrap())))
        });
        self.sky_cube.update(
            &self.device,
            &self.queue,
            encoder,
            images,
            l.sky_top,
            l.sky_horizon,
        );
    }

    fn record_stars(&self, pass: &mut wgpu::RenderPass<'_>) {
        let stars = self.lighting.stars;
        if stars.count == 0 || stars.opacity <= 0.0 {
            return;
        }
        if let ImageBinding::Sets(_) = &self.image_binding {
            pass.set_bind_group(2, self.group(&lone_image(None)), &[]);
        }
        pass.set_pipeline(&self.pipelines.stars);
        pass.draw(0..4, 0..stars.count);
    }

    fn record_disc(&self, pass: &mut wgpu::RenderPass<'_>, image: Option<ImageHash>, slot: u32) {
        let Some(hash) = image else {
            return;
        };
        if !self.images.contains(&hash) {
            return;
        }
        if let ImageBinding::Sets(groups) = &self.image_binding {
            let Some(group) = groups.get(&lone_image(Some(hash))) else {
                return;
            };
            pass.set_bind_group(2, group, &[]);
        }
        pass.set_pipeline(&self.pipelines.disc);
        pass.draw(0..3, slot..slot + 1);
    }

    /// The skybox, once all six images are up; otherwise the plain sky
    /// color stands for it. With a table, one draw of six faces; else a
    /// draw per face with its image bound.
    fn record_sky(&self, pass: &mut wgpu::RenderPass<'_>) {
        let faces = self
            .lighting
            .skybox
            .filter(|faces| faces.iter().all(|h| self.images.contains(h)));
        let Some(faces) = faces else {
            pass.set_pipeline(&self.pipelines.plain_sky);
            // It reads no image, but its layout has the image group.
            if let ImageBinding::Sets(_) = &self.image_binding {
                pass.set_bind_group(2, self.group(&lone_image(None)), &[]);
            }
            pass.draw(0..3, 0..1);
            return;
        };
        pass.set_pipeline(&self.pipelines.sky);
        match &self.image_binding {
            ImageBinding::Table(_) => pass.draw(0..3, 0..6),
            ImageBinding::Sets(groups) => {
                for (face, hash) in faces.iter().enumerate() {
                    let Some(group) = groups.get(&lone_image(Some(*hash))) else {
                        continue;
                    };
                    pass.set_bind_group(2, group, &[]);
                    pass.draw(0..3, face as u32..face as u32 + 1);
                }
            }
        }
    }
}

const SUN: f32 = 0.395;
const SUN_IN_AIR: f32 = 2.75;

fn flat_irradiance(top: [f32; 3], horizon: [f32; 3], bottom: [f32; 3]) -> [[f32; 3]; 6] {
    let mix = |t: f32, h: f32, b: f32| {
        std::array::from_fn(|i| {
            t * top[i] * top[i] + h * horizon[i] * horizon[i] + b * bottom[i] * bottom[i]
        })
    };
    let side = mix(0.125, 0.75, 0.125);
    [
        side,
        side,
        mix(0.58, 0.42, 0.0),
        mix(0.0, 0.42, 0.58),
        side,
        side,
    ]
}
