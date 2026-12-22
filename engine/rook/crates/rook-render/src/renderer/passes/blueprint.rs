use std::collections::BTreeMap;

use wesl_core::include_wesl;

use super::*;
use crate::blueprint::{BlueprintLook, Edge, Face, Geometry};

#[derive(Debug)]
struct Drawing {
    look: wgpu::Buffer,
    group: wgpu::BindGroup,
    visible: bool,
    faces: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    edges: wgpu::Buffer,
    edge_count: u32,
}

#[derive(Debug)]
struct Pipelines {
    nearest_layout: wgpu::BindGroupLayout,
    look_layout: wgpu::BindGroupLayout,
    depth: wgpu::RenderPipeline,
    faces: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
}

#[derive(Debug)]
struct Nearest {
    size: (u32, u32),
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

#[derive(Debug, Default)]
pub(crate) struct Blueprints {
    pipelines: Option<Pipelines>,
    nearest: Option<Nearest>,
    drawings: BTreeMap<u32, Drawing>,
    changed: bool,
}

impl Blueprints {
    fn shown(&self) -> impl Iterator<Item = &Drawing> {
        self.drawings
            .values()
            .filter(|d| d.visible && d.index_count > 0 && d.edge_count > 0)
    }

    pub(crate) fn record_depth(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        globals: &wgpu::BindGroup,
        (width, height): (u32, u32),
    ) {
        self.changed = false;
        if self.shown().next().is_none() {
            self.nearest = None;
            return;
        }
        let Some(pipelines) = &self.pipelines else {
            return;
        };
        if self
            .nearest
            .as_ref()
            .is_none_or(|n| n.size != (width, height))
        {
            let view = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("rook blueprint depth"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: DEPTH_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rook blueprint depth"),
                layout: &pipelines.nearest_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            self.nearest = Some(Nearest {
                size: (width, height),
                view,
                group,
            });
        }
        let Some(nearest) = &self.nearest else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rook blueprint depth"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &nearest.view,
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
        pass.set_bind_group(0, globals, &[]);
        pass.set_pipeline(&pipelines.depth);
        for drawing in self.shown() {
            drawing.record_faces(&mut pass);
        }
    }

    pub(crate) fn record(&self, pass: &mut wgpu::RenderPass<'_>) {
        let (Some(pipelines), Some(nearest)) = (&self.pipelines, &self.nearest) else {
            return;
        };
        pass.set_bind_group(1, &nearest.group, &[]);
        pass.set_pipeline(&pipelines.faces);
        for drawing in self.shown() {
            pass.set_bind_group(2, &drawing.group, &[]);
            drawing.record_faces(pass);
        }
        pass.set_pipeline(&pipelines.lines);
        for drawing in self.shown() {
            pass.set_bind_group(2, &drawing.group, &[]);
            pass.set_vertex_buffer(0, drawing.edges.slice(..));
            pass.draw(0..6, 0..drawing.edge_count);
        }
    }
}

impl Drawing {
    fn record_faces(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.faces.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
}

fn look_values(look: BlueprintLook) -> [f32; 4] {
    [look.lines, look.faces, look.opacity, 0.0]
}

impl Renderer {
    pub fn set_blueprint(
        &mut self,
        key: u32,
        parts: &[PartInstance],
        meshes: &FxHashMap<MeshHash, Arc<Mesh>>,
        look: BlueprintLook,
    ) {
        let geometry = Geometry::of(parts, meshes);
        let pipelines = self.blueprints.pipelines.get_or_insert_with(|| {
            Pipelines::new(&self.device, &self.globals_layout, self.scene_target)
        });
        let buffer = |label, contents: &[u8], usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                })
        };
        let uniform = buffer(
            "rook blueprint look",
            bytemuck::bytes_of(&look_values(look)),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rook blueprint look"),
            layout: &pipelines.look_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let drawing = Drawing {
            look: uniform,
            group,
            visible: look.opacity > 0.0,
            faces: buffer(
                "rook blueprint faces",
                bytemuck::cast_slice(&geometry.faces),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "rook blueprint indices",
                bytemuck::cast_slice(&geometry.indices),
                wgpu::BufferUsages::INDEX,
            ),
            index_count: geometry.indices.len() as u32,
            edges: buffer(
                "rook blueprint edges",
                bytemuck::cast_slice(&geometry.edges),
                wgpu::BufferUsages::VERTEX,
            ),
            edge_count: geometry.edges.len() as u32,
        };
        self.blueprints.drawings.insert(key, drawing);
        self.blueprints.changed = true;
    }

    pub fn look_blueprint(&mut self, key: u32, look: BlueprintLook) {
        if let Some(drawing) = self.blueprints.drawings.get_mut(&key) {
            drawing.visible = look.opacity > 0.0;
            self.queue
                .write_buffer(&drawing.look, 0, bytemuck::bytes_of(&look_values(look)));
            self.blueprints.changed = true;
        }
    }

    pub fn remove_blueprint(&mut self, key: u32) {
        self.blueprints.changed |= self.blueprints.drawings.remove(&key).is_some();
    }

    pub fn blueprints_changed(&self) -> bool {
        self.blueprints.changed
    }

    pub fn blueprint_counts(&self) -> (u32, u32) {
        self.blueprints.shown().fold((0, 0), |(faces, edges), d| {
            (faces + d.index_count / 3, edges + d.edge_count)
        })
    }
}

impl Pipelines {
    fn new(device: &wgpu::Device, globals: &wgpu::BindGroupLayout, target: SceneTarget) -> Self {
        let layout = |label, visibility, ty| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility,
                    ty,
                    count: None,
                }],
            })
        };
        let nearest_layout = layout(
            "rook blueprint depth",
            wgpu::ShaderStages::FRAGMENT,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        );
        let look_layout = layout(
            "rook blueprint look",
            wgpu::ShaderStages::VERTEX_FRAGMENT,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rook blueprint"),
            source: wgpu::ShaderSource::Wgsl(include_wesl!("blueprint").into()),
        });
        let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("rook blueprint"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let depth_layout = pipeline_layout(&[Some(globals)]);
        let layout = pipeline_layout(&[Some(globals), Some(&nearest_layout), Some(&look_layout)]);
        let corners = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32];
        let ends = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x3];
        let face = wgpu::VertexBufferLayout {
            array_stride: size_of::<Face>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &corners,
        };
        let edge = wgpu::VertexBufferLayout {
            array_stride: size_of::<Edge>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &ends,
        };
        let colors = [Some(wgpu::ColorTargetState {
            format: target.color,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let pipeline = |name, vertex, buffer: &wgpu::VertexBufferLayout<'_>, fragment| {
            let drawn = !str::is_empty(fragment);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(if drawn { &layout } else { &depth_layout }),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(buffer.clone())],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: (vertex == "vs_face").then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: if drawn { target.depth } else { DEPTH_FORMAT },
                    depth_write_enabled: Some(!drawn),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: if drawn {
                    target.multisample()
                } else {
                    Default::default()
                },
                fragment: drawn.then(|| wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &colors,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            depth: pipeline("rook blueprint depth", "vs_face", &face, ""),
            faces: pipeline("rook blueprint faces", "vs_face", &face, "fs_face"),
            lines: pipeline("rook blueprint lines", "vs_line", &edge, "fs_line"),
            nearest_layout,
            look_layout,
        }
    }
}
