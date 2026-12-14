//! Refine the CPU's opaque chunks on the GPU after scatter uploads, before
//! the first render pass. Each invocation may shrink exactly one indexed
//! indirect command, preserving order and leaving the source pool intact.

use super::*;
use wesl_core::include_wesl;

const GROUP: u32 = 64;
const LABEL: &str = "rook indirect visibility";

// WGSL storage array strides in shaders/visibility.wgsl.
const _: () = assert!(size_of::<Instance>() == 148 && size_of::<runs::DrawArgs>() == 20);

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Views {
    sun: [[f32; 4]; 6],
    camera: [[f32; 4]; 6],
    camera_start: u32,
    end: u32,
    margin: f32,
    padding: u32,
}

#[derive(Debug)]
pub(crate) struct Visibility {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    views: wgpu::Buffer,
    max_binding: u64,
    max_groups: u32,
    pub(super) dispatched: u32,
}

impl Visibility {
    pub(crate) fn new(adapter: &wgpu::Adapter, device: &wgpu::Device) -> Option<Self> {
        let limits = device.limits();
        let caps = adapter.get_downlevel_capabilities();
        if !runs::multi_draw(device)
            || !caps.flags.contains(
                wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::INDIRECT_EXECUTION,
            )
            || limits.max_storage_buffers_per_shader_stage < 2
            || limits.max_uniform_buffer_binding_size < size_of::<Views>() as u64
            || limits.max_compute_invocations_per_workgroup < GROUP
            || limits.max_compute_workgroup_size_x < GROUP
        {
            return None;
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(LABEL),
            source: wgpu::ShaderSource::Wgsl(include_wesl!("visibility").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(LABEL),
            layout: None,
            module: &module,
            entry_point: Some("trim"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("CHUNK", f64::from(CULL_SLOTS))],
                ..Default::default()
            },
            cache: None,
        });
        let views = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(LABEL),
            size: size_of::<Views>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Some(Self {
            layout: pipeline.get_bind_group_layout(0),
            pipeline,
            views,
            max_binding: limits.max_storage_buffer_binding_size,
            max_groups: limits.max_compute_workgroups_per_dimension,
            dispatched: 0,
        })
    }

    fn dispatch(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        slots: &wgpu::Buffer,
        args: &wgpu::Buffer,
        views: Views,
    ) {
        let groups = views.end.div_ceil(GROUP);
        if groups == 0
            || groups > self.max_groups
            || slots.size().max(args.size()) > self.max_binding
        {
            return;
        }
        queue.write_buffer(&self.views, 0, bytemuck::bytes_of(&views));
        fn binding(index: u32, buf: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry {
                binding: index,
                resource: buf.as_entire_binding(),
            }
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(LABEL),
            layout: &self.layout,
            entries: &[binding(0, &self.views), binding(1, slots), binding(2, args)],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(LABEL),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
        self.dispatched = views.end;
    }
}

impl Renderer {
    pub(crate) fn filter_draws(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        main: &runs::Runs,
        camera_start: usize,
        view: &Frustum,
        shadow: Option<ShadowView>,
        margin: f32,
    ) {
        let Some(filter) = &mut self.visibility else {
            return;
        };
        filter.dispatched = 0;
        if !self.multi_draw {
            return;
        }
        let (Some((args, _)), Some(slots)) = (&self.indirect, self.world.opaque.buffer()) else {
            return;
        };
        let Ok(end) = u32::try_from(camera_start + main.opaque_len()) else {
            return;
        };
        let planes = |v: &Frustum| v.planes.map(|plane| plane.to_array());
        let views = Views {
            sun: shadow.map_or([[0.; 4]; 6], |sun| planes(&Frustum::of(sun.view_proj))),
            camera: planes(view),
            camera_start: camera_start as u32,
            end,
            margin,
            padding: 0,
        };
        filter.dispatch((&self.device, &self.queue), encoder, slots, args, views);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat3, Mat4};

    #[test]
    fn filtered_frame_matches_direct_drawing() {
        let Ok(mut renderer) = Renderer::headless() else {
            return;
        };
        renderer.set_scene(&Scene {
            parts: [-100., 0., 100.]
                .map(|x| {
                    PartInstance::plain(
                        DrawShape::Part(PartShape::Ball),
                        Vec3::X * x,
                        Mat3::IDENTITY,
                        Vec3::splat(3.),
                    )
                })
                .into(),
            lighting: Lighting {
                global_shadows: true,
                prioritize_quality: true,
                sun_direction: Vec3::Y,
                ..Lighting::default()
            },
            ..Scene::default()
        });
        let camera = Camera::look_at(Vec3::Z * 8., Vec3::ZERO);
        let frame = |r: &mut Renderer| r.render_to_image(64, 64, &camera).unwrap();
        let image = frame(&mut renderer);
        assert_ne!(&image[..4], &image[32 * 65 * 4..][..4]);
        assert_eq!(
            renderer.gpu_driven_draws() > 0,
            renderer.visibility.is_some()
        );
        renderer.multi_draw = false;
        assert!(frame(&mut renderer) == image);
        assert_eq!(renderer.gpu_driven_draws(), 0);
    }

    #[test]
    fn trims_end_slots_in_each_view_and_leaves_unrelated_draws_alone() {
        let Ok(mut renderer) = Renderer::headless() else {
            return;
        };
        let Some(filter) = &mut renderer.visibility else {
            return;
        };
        let (device, queue) = (&renderer.device, &renderer.queue);
        let slot = |x, cast_shadow, faces_camera| {
            let mut part = PartInstance::plain(
                DrawShape::Part(PartShape::Block),
                Vec3::new(x, 0., 0.5),
                Mat3::IDENTITY,
                Vec3::ONE,
            );
            part.cast_shadow = cast_shadow;
            part.faces_camera = faces_camera;
            Instance::new(&part, (Vec3::splat(-0.5), Vec3::splat(0.5)), [0; 3])
        };
        let slots = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[
                Instance::zeroed(),
                slot(8., false, false),
                slot(8., true, false),
                slot(0., true, false),
                slot(20., true, false),
                slot(20., true, true),
            ]),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let draw = |first: u32, count: u32| [900, count, 7, 8, first];
        let small = [3, 5, 7, 8, 0];
        let src = [
            draw(0, 5),
            draw(0, 5),
            draw(0, 3),
            small,
            draw(4, 2),
            draw(0, 5),
        ];
        let args = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&src),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_SRC,
        });
        let camera = Frustum::of(Mat4::IDENTITY);
        let sun = Frustum::of(Mat4::from_translation(Vec3::NEG_X * 8.));
        let views = Views {
            camera: camera.planes.map(|v| v.to_array()),
            sun: sun.planes.map(|v| v.to_array()),
            camera_start: 1,
            end: 5,
            margin: 0.,
            padding: 0,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let max = filter.max_binding;
        filter.max_binding = 0;
        filter.dispatch((device, queue), &mut encoder, &slots, &args, views);
        assert_eq!(filter.dispatched, 0);
        filter.max_binding = max;
        filter.dispatch((device, queue), &mut encoder, &slots, &args, views);
        assert_eq!(filter.dispatched, 5);
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: args.size(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(&args, 0, &read, 0, args.size());
        queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = read.slice(..).get_mapped_range().unwrap();
        assert_eq!(
            bytemuck::cast_slice::<_, [u32; 5]>(&data),
            &[
                draw(2, 1),
                draw(3, 1),
                draw(0, 0),
                small,
                draw(5, 1),
                draw(0, 5)
            ]
        );
    }
}
