//! Reuse direct draws between frames without baking changing transforms,
//! uniforms or pixels. Records own GPU handles, so replacing a buffer or a
//! texture binding invalidates the block even when the scene IDs stay put.

use super::*;

#[derive(Debug, PartialEq, Eq)]
struct Bindings {
    pipeline: wgpu::RenderPipeline,
    instances: wgpu::Buffer,
    positions: wgpu::Buffer,
    attributes: wgpu::Buffer,
    indices: wgpu::Buffer,
    images: Option<wgpu::BindGroup>,
    end: usize,
}

#[derive(Debug, PartialEq, Eq)]
struct Block {
    globals: wgpu::BindGroup,
    main: Option<[wgpu::BindGroup; 2]>,
    bindings: Vec<Bindings>,
}

type Bundles = FxHashMap<Vec<DrawArgs>, (Block, wgpu::RenderBundle)>;

#[derive(Debug, Default)]
pub(crate) struct Cache {
    shadow: [Bundles; CASCADES],
    main: Bundles,
    pub(super) counts: (usize, usize),
}

// Anchor boundaries to mesh and slot, so a visibility change doesn't
// invalidate every following block. Bound the worst case for repeated draws.
fn block_len(draws: &[DrawArgs]) -> usize {
    draws
        .iter()
        .take(96)
        .position(|a| {
            let key = (a.base_vertex as u32).rotate_left(13) ^ a.first_instance;
            key.wrapping_mul(0x9e37_79b9) >> 27 == 0
        })
        .map_or(draws.len().min(96), |i| i + 1)
}

impl Block {
    fn encode(&self, renderer: &Renderer, args: &[DrawArgs]) -> wgpu::RenderBundle {
        let scene = renderer.scene_target;
        let main = self.main.is_some();
        let colors = [Some(scene.color)];
        let mut encoder =
            renderer
                .device
                .create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some("rook direct draws"),
                    color_formats: if main { &colors } else { &[] },
                    depth_stencil: Some(wgpu::RenderBundleDepthStencil {
                        format: if main { scene.depth } else { DEPTH_FORMAT },
                        depth_read_only: false,
                        stencil_read_only: !main || !scene.depth.has_stencil_aspect(),
                    }),
                    sample_count: if main { scene.samples } else { 1 },
                    multiview: None,
                });
        encoder.set_bind_group(0, &self.globals, &[]);
        if let Some([world, lights]) = &self.main {
            encoder.set_bind_group(1, world, &[]);
            encoder.set_bind_group(3, lights, &[]);
        }
        let mut start = 0;
        for state in &self.bindings {
            encoder.set_pipeline(&state.pipeline);
            encoder.set_vertex_buffer(0, state.positions.slice(..));
            encoder.set_vertex_buffer(1, state.attributes.slice(..));
            encoder.set_vertex_buffer(2, state.instances.slice(..));
            encoder.set_index_buffer(state.indices.slice(..), wgpu::IndexFormat::Uint32);
            if let Some(images) = &state.images {
                encoder.set_bind_group(2, images, &[]);
            }
            for a in &args[start..state.end] {
                encoder.draw_indexed(
                    a.first_index..a.first_index + a.index_count,
                    a.base_vertex,
                    a.first_instance..a.first_instance + a.instance_count,
                );
            }
            start = state.end;
        }
        encoder.finish(&wgpu::RenderBundleDescriptor::default())
    }
}

impl Renderer {
    // Leave transparent sorting, stencil changes, GUI cuts, viewport cameras
    // and GPU-written indirect arguments to the ordinary recorder.
    pub(super) fn bundle_prefix(
        &self,
        world: &World,
        pass: &mut wgpu::RenderPass<'_>,
        runs: &mut Runs,
    ) -> usize {
        if self.multi_draw || !std::ptr::eq(world, &self.world) {
            return 0;
        }
        let shadow = match runs.runs.first().map(|r| r.pipe) {
            Some(Pipe::Shadow) => true,
            Some(Pipe::Opaque | Pipe::OpaquePart | Pipe::Layer) => false,
            _ => return 0,
        };
        let limit = runs.cuts.first().map_or(runs.runs.len(), |c| c.0);
        let count = runs.runs[..limit]
            .iter()
            .take_while(|r| {
                (if shadow {
                    r.pipe == Pipe::Shadow
                } else {
                    matches!(r.pipe, Pipe::Opaque | Pipe::OpaquePart | Pipe::Layer)
                }) && self.instance_buffer(world, r.source).is_some()
            })
            .count();
        let Ok(mut cache) = self.bundles.lock() else {
            return 0;
        };
        let previous = if shadow {
            &mut cache.shadow[runs.cascade]
        } else {
            &mut cache.main
        };
        let mut next = Bundles::default();
        let mut commands = Vec::new();
        let total = runs.runs[..count].last().map_or(0, |r| r.args.end);
        let mut reused = 0;
        let mut run = 0;
        let mut start = 0;
        while start < total {
            let end = start + block_len(&runs.args[start..total]);
            let mut block = Block {
                globals: if shadow {
                    self.shadow_globals[runs.cascade].1.clone()
                } else {
                    self.bind_group.clone()
                },
                main: (!shadow)
                    .then(|| [self.main_bind_group.clone(), self.lights.bind_group.clone()]),
                bindings: vec![],
            };
            while run < count && runs.runs[run].args.start < end {
                let r = &runs.runs[run];
                let page = &self.pool.pages[r.page];
                block.bindings.push(Bindings {
                    pipeline: self.pipeline((r.pipe, r.double_sided)).clone(),
                    instances: self
                        .instance_buffer(world, r.source)
                        .expect("checked prefix")
                        .clone(),
                    positions: page.positions.clone(),
                    attributes: page.attributes.clone(),
                    indices: page.indices.clone(),
                    images: (!shadow).then(|| {
                        self.group(&r.images.unwrap_or_else(|| lone_image(None)))
                            .clone()
                    }),
                    end: r.args.end.min(end) - start,
                });
                if r.args.end > end {
                    break;
                }
                run += 1;
            }
            // Compare bindings separately. Two ranges can have identical
            // arguments but different images, buffers or pipelines.
            let args = &runs.args[start..end];
            let (key, bundle) = match previous.remove_entry(args) {
                Some((key, (old, hit))) if old == block => {
                    reused += args.len();
                    (key, hit)
                }
                _ => (args.to_vec(), block.encode(self, args)),
            };
            commands.push(bundle.clone());
            next.insert(key, (block, bundle));
            start = end;
        }
        *previous = next;
        if !shadow {
            cache.counts = (reused, total - reused);
        }
        if !commands.is_empty() {
            pass.execute_bundles(&commands);
            // A bundle still contains one draw_indexed per argument.
            runs.counts.calls += total as u32;
            // executeBundles clears the pass state, including shared bindings
            // used by the HUD and effects even if no ordinary runs follow.
            if !shadow {
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_bind_group(1, &self.main_bind_group, &[]);
                pass.set_bind_group(2, self.group(&lone_image(None)), &[]);
                pass.set_bind_group(3, &self.lights.bind_group, &[]);
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partitions_are_bounded_and_resynchronize_after_a_removed_draw() {
        let args: Vec<_> = (1..500)
            .map(|first_instance| DrawArgs {
                first_instance,
                ..DrawArgs::zeroed()
            })
            .collect();
        assert_eq!(block_len(&[]), 0);
        assert_eq!(block_len(&[args[0]; 200]), 96);
        assert_eq!(block_len(&args), 1 + block_len(&args[1..]));
        let mut rest = &args[..];
        while !rest.is_empty() {
            let n = block_len(rest);
            assert!((1..=96).contains(&n));
            rest = &rest[n..];
        }
    }
}
