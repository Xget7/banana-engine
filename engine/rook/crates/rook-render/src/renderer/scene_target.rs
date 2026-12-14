//! What the scene is drawn into: the frame and the depth that the main
//! pass and the ViewportFrames' pictures draw, with one sample a pixel or
//! four. With four, each pixel keeps four samples of what covers it and
//! the frame gets their mean (multisample antialiasing): an edge crosses
//! a pixel in steps of a quarter instead of all or nothing, while each
//! triangle is still shaded once a pixel.

use crate::main_depth_format;
use crate::renderer::passes::highlights::MASK_FORMAT;
use crate::renderer::passes::tonemap::FRAME_FORMAT;

/// How the scene's edges are smoothed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Antialiasing {
    /// One sample a pixel: an edge steps from one pixel to the next.
    #[default]
    Off,
    /// Four samples a pixel, resolved to their mean (MSAA 4x). WebGPU
    /// has no count between one and four.
    Msaa4,
}

impl Antialiasing {
    /// Samples a pixel.
    pub fn samples(self) -> u32 {
        match self {
            Self::Off => 1,
            Self::Msaa4 => 4,
        }
    }
}

/// The formats of the targets the scene's pipelines draw into, and the
/// samples a pixel they take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SceneTarget {
    pub(crate) color: wgpu::TextureFormat,
    pub(crate) depth: wgpu::TextureFormat,
    pub(crate) samples: u32,
}

impl SceneTarget {
    /// The frame and `device`'s depth at `antialiasing`'s samples, or at
    /// one where `adapter` can't draw the frame, the depth or the
    /// Highlight mask with that many.
    pub(crate) fn new(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        antialiasing: Antialiasing,
    ) -> Self {
        let depth = main_depth_format(device);
        let wanted = antialiasing.samples();
        let draws = |format| {
            (adapter.get_texture_format_features(format).flags).sample_count_supported(wanted)
        };
        let resolves = (adapter.get_texture_format_features(FRAME_FORMAT).flags)
            .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE);
        let samples = if [FRAME_FORMAT, depth, MASK_FORMAT].into_iter().all(draws) && resolves {
            wanted
        } else {
            1
        };
        Self {
            color: FRAME_FORMAT,
            depth,
            samples,
        }
    }

    /// What the pipelines drawing the scene take: every sample a triangle
    /// covers.
    pub(crate) fn multisample(self) -> wgpu::MultisampleState {
        wgpu::MultisampleState {
            count: self.samples,
            ..Default::default()
        }
    }

    pub(crate) fn multisampled(self) -> bool {
        self.samples > 1
    }

    pub(crate) fn antialiasing(self) -> Antialiasing {
        if self.multisampled() {
            Antialiasing::Msaa4
        } else {
            Antialiasing::Off
        }
    }

    /// A `width` × `height` texture of `format` with this target's
    /// samples: a target to draw into, and with `usage` besides.
    pub(crate) fn texture(
        self,
        device: &wgpu::Device,
        label: &str,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: self.samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
            view_formats: &[],
        })
    }

    /// The color attachment drawing the scene into `frame`: straight, or
    /// into `samples` (this target's samples, kept only until they're
    /// resolved into `frame`). Cleared to `clear`.
    pub(crate) fn color_attachment<'a>(
        frame: &'a wgpu::TextureView,
        samples: Option<&'a wgpu::TextureView>,
        clear: wgpu::Color,
    ) -> wgpu::RenderPassColorAttachment<'a> {
        let (view, resolve_target, store) = match samples {
            Some(samples) => (samples, Some(frame), wgpu::StoreOp::Discard),
            None => (frame, None, wgpu::StoreOp::Store),
        };
        wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store,
            },
        }
    }
}
