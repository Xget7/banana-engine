//! Recording the GUI's draws: groups into their textures, world canvases
//! into the world, and the screen's quads into the GUI layer.

use super::*;

impl GuiPass {
    /// Lay some of the world GUI's canvases in the world.
    pub(crate) fn record_world(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[WorldDraw]) {
        self.world.record(pass, runs);
    }

    /// Draw the groups into their textures, inner ones first, before
    /// anything that shows them.
    pub(crate) fn record_groups(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
        for (target, view, sizes) in self.groups.drawn() {
            self.draw(queue, encoder, target, view, sizes, true);
        }
    }

    /// Draw the GUI layer into `target`, if there's any GUI: the untoned
    /// world canvases, then the screen's, then the cursor, laid out at
    /// `gui` pixels over the target's `size`. Whether there was.
    pub(crate) fn record(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        sizes: GuiSizes,
    ) -> bool {
        let under = self.draw(queue, encoder, &self.overlay, target, sizes, true);
        let over = self.draw(queue, encoder, &self.screen, target, sizes, !under);
        let cursor = self.draw(queue, encoder, &self.cursor, target, sizes, !under && !over);
        under || over || cursor
    }

    /// Draw `quads`, laid out at `gui` pixels, into `view`, `size` pixels,
    /// cleared first when `clear`. Whether there were any.
    pub(super) fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quads: &Target,
        view: &wgpu::TextureView,
        (gui, (width, height)): GuiSizes,
        clear: bool,
    ) -> bool {
        let Some((buffer, count)) = &quads.quads else {
            return false;
        };
        let (gui_width, gui_height) = (gui.0.max(1) as f32, gui.1.max(1) as f32);
        let size = [
            gui_width,
            gui_height,
            width as f32 / gui_width,
            height as f32 / gui_height,
        ];
        queue.write_buffer(&quads.size, 0, bytemuck::bytes_of(&size));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rook gui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: match clear {
                        true => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        false => wgpu::LoadOp::Load,
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &quads.group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        // Quads whose image isn't up yet draw nothing.
        for run in quads.runs.iter().filter(|r| r.quads.end <= *count) {
            if let Some(group) = self.images.group(run.image) {
                pass.set_bind_group(1, group, &[]);
                pass.draw(0..6, run.quads.clone());
            }
        }
        true
    }
}
