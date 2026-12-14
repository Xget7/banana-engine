//! Groups' textures (CanvasGroups): each group's quads drawn into a
//! texture of its own every frame, inner groups first, at the target's
//! pixels, which the quads showing the group then draw through like an
//! image.

use std::sync::Arc;

use rook_types::{GuiGroup, GuiQuad, Paint};

use super::super::*;
use super::{GUI_FORMAT, GuiSizes, Held, Packed, Target};

/// The groups `lists` hold, nested ones before the groups holding them,
/// each once, and the ViewportFrames in them.
pub(super) fn held(lists: &[&[GuiQuad]]) -> Held {
    fn walk(quads: &[GuiQuad], out: &mut Held) {
        for q in quads {
            match &q.paint {
                Paint::Group(group) if !out.groups.iter().any(|g| g.key == group.key) => {
                    walk(&group.quads, out);
                    out.groups.push(group.clone());
                }
                Paint::Viewport(viewport) => out.viewports.push(*viewport),
                _ => {}
            }
        }
    }
    let mut out = Held::default();
    for quads in lists {
        walk(quads, &mut out);
    }
    out
}

#[derive(Debug)]
struct Drawn {
    /// The group as last given, whose quads `target` holds.
    source: Arc<GuiGroup>,
    /// Its texture's size, in the target's pixels.
    size: [u32; 2],
    view: wgpu::TextureView,
    target: Target,
}

#[derive(Debug)]
pub(super) struct Groups {
    drawn: Vec<Drawn>,
    /// The target's pixels to each of the GUI's.
    density: f32,
}

impl Default for Groups {
    fn default() -> Self {
        Self {
            drawn: Vec::new(),
            density: 1.0,
        }
    }
}

/// A texture for a group `size` pixels big, in GUI pixels.
fn texture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rook gui group"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: GUI_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

impl Groups {
    /// Whether `group` is drawn as given (the same `Arc`).
    pub(super) fn has(&self, group: &Arc<GuiGroup>) -> bool {
        self.drawn.iter().any(|d| Arc::ptr_eq(&d.source, group))
    }

    /// Whether no group is drawn.
    pub(super) fn is_empty(&self) -> bool {
        self.drawn.is_empty()
    }

    /// Drop every group's quads, so each is given again.
    pub(super) fn forget(&mut self) {
        self.drawn.clear();
    }

    /// The size of a group `size` GUI pixels big, in the target's.
    fn scaled(&self, size: [u32; 2]) -> [u32; 2] {
        size.map(|v| ((v.max(1) as f32 * self.density).ceil() as u32).max(1))
    }

    /// The target's pixels to each of the GUI's.
    pub(super) fn density(&self) -> f32 {
        self.density
    }

    /// Draw the groups at `density` of the target's pixels to each of the
    /// GUI's from now on, their textures made again at it. The textures'
    /// views by group key, when any was made again.
    pub(super) fn set_density(
        &mut self,
        device: &wgpu::Device,
        density: f32,
    ) -> Option<FxHashMap<u64, wgpu::TextureView>> {
        if density == self.density || !density.is_finite() || density <= 0.0 {
            return None;
        }
        self.density = density;
        let mut changed = false;
        for i in 0..self.drawn.len() {
            let size = self.scaled(self.drawn[i].source.size);
            let drawn = &mut self.drawn[i];
            if drawn.size != size {
                drawn.size = size;
                drawn.view = texture(device, size);
                changed = true;
            }
        }
        changed.then(|| self.views())
    }

    fn views(&self) -> FxHashMap<u64, wgpu::TextureView> {
        (self.drawn.iter())
            .map(|d| (d.source.key, d.view.clone()))
            .collect()
    }

    /// Draw `shown` from now on, inner groups first; `fresh` holds the
    /// quads, as the shader reads them, of those not drawn as given. A
    /// group's texture is kept while its key and size are. The textures'
    /// views by group key, when which are drawn changed.
    pub(super) fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shown: &[Arc<GuiGroup>],
        fresh: &[(Arc<GuiGroup>, Packed)],
        target: impl Fn(&wgpu::Device) -> Target,
    ) -> Option<FxHashMap<u64, wgpu::TextureView>> {
        let mut old = std::mem::take(&mut self.drawn);
        let changed = !fresh.is_empty() || old.len() != shown.len();
        for group in shown {
            if let Some(i) = old.iter().position(|d| Arc::ptr_eq(&d.source, group)) {
                self.drawn.push(old.swap_remove(i));
                continue;
            }
            let Some((_, quads)) = fresh.iter().find(|(g, _)| Arc::ptr_eq(g, group)) else {
                continue;
            };
            let size = self.scaled(group.size);
            let kept = (old.iter()).position(|d| d.source.key == group.key && d.size == size);
            let mut drawn = match kept {
                Some(i) => old.swap_remove(i),
                None => Drawn {
                    source: group.clone(),
                    size,
                    view: texture(device, size),
                    target: target(device),
                },
            };
            drawn.source = group.clone();
            drawn.target.set(device, queue, quads);
            self.drawn.push(drawn);
        }
        changed.then(|| self.views())
    }

    /// Each group's quads, its texture, and its size in GUI pixels and in
    /// the texture's, inner groups first.
    pub(super) fn drawn(&self) -> impl Iterator<Item = (&Target, &wgpu::TextureView, GuiSizes)> {
        (self.drawn.iter()).map(|d| {
            let gui = d.source.size.map(|v| v.max(1));
            (
                &d.target,
                &d.view,
                ((gui[0], gui[1]), (d.size[0], d.size[1])),
            )
        })
    }
}
