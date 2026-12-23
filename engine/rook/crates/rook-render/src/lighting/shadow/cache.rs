//! Reuse the stored depth only while every input to vs_shadow is stable.
//! Instance and mesh writes invalidate the key before their dirty lists
//! are drained. Compare the actual draw arguments, including LOD and
//! instance ranges, without a lossy digest or a GPU readback.

use super::cascades::{CASCADES, Cascades};

#[derive(Debug, Default)]
pub(crate) struct ShadowCache {
    fitted: Option<([[u32; 16]; CASCADES], u32)>,
    draws: Vec<u8>,
    pub(crate) hits: u64,
    pub(crate) misses: u64,
}

impl ShadowCache {
    pub(crate) fn invalidate(&mut self) {
        self.fitted = None;
    }

    pub(crate) fn redraw(&mut self, views: Option<Cascades>, margin: f32, draws: &[&[u8]]) -> bool {
        let Some(views) = views else {
            self.invalidate();
            return false;
        };
        // The compute culler also uses the margin, even when the CPU
        // selected identical batches. Bias and filtering affect receivers.
        let key = (
            views.map(|view| view.view_proj.to_cols_array().map(f32::to_bits)),
            margin.to_bits(),
        );
        let lengths = draws.iter().flat_map(|d| (d.len() as u64).to_le_bytes());
        let bytes = lengths.chain(draws.iter().flat_map(|d| d.iter().copied()));
        if self.fitted == Some(key) && self.draws.iter().copied().eq(bytes.clone()) {
            self.hits += 1;
            return false;
        }
        self.misses += 1;
        self.fitted = Some(key);
        self.draws.clear();
        self.draws.extend(bytes);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::shadow::cascades::{self, CASCADES};
    use crate::{Camera, DrawShape, Lighting, Mesh, PartInstance, Renderer, Scene};
    use glam::{Mat3, Vec3};
    use rook_content::decode::mesh::TerrainMapping;

    #[test]
    fn only_reuses_matching_light_space_culling_and_draws() {
        let camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
        let mut sun = cascades::fit(&camera, 1., Vec3::Y);
        let mut cache = ShadowCache::default();
        let draw: &[&[u8]] = &[&[4, 3], &[2, 1], &[]];
        assert!(cache.redraw(Some(sun), 4., draw));
        assert!(!cache.redraw(Some(sun), 4., draw));
        sun[2].view_proj.w_axis.x += 0.001;
        assert!(cache.redraw(Some(sun), 4., draw));
        assert!(cache.redraw(Some(sun), 5., draw));
        assert!(cache.redraw(Some(sun), 5., &[&[4], &[3, 2, 1], &[]]));
        assert!(cache.redraw(Some(sun), 5., &[&[], &[], &[]]));
        assert!(!cache.redraw(Some(sun), 5., &[&[], &[], &[]]));
        cache.invalidate();
        assert!(cache.redraw(Some(sun), 5., &[&[], &[], &[]]));
        assert!(!cache.redraw(None, 5., &[&[], &[], &[]]));
        assert!(cache.redraw(Some(sun), 5., &[&[], &[], &[]]));
        assert_eq!((cache.hits, cache.misses), (2, 7));
    }

    #[test]
    fn shadow_map_is_reused_until_casters_move_or_change() {
        let Ok(mut renderer) = Renderer::headless() else {
            return;
        };
        let mut scene = Scene {
            parts: vec![PartInstance::plain(
                DrawShape::Head,
                Vec3::ZERO,
                Mat3::IDENTITY,
                Vec3::splat(4.0),
            )],
            lighting: Lighting {
                global_shadows: true,
                sun_shadow_maps: true,
                sun_direction: Vec3::Y,
                ..Lighting::default()
            },
            ..Scene::default()
        };
        let mut mesh = Mesh {
            positions: vec![[-1., 0., -1.], [0., 0., 1.], [1., 0., -1.]],
            normals: vec![[0., 1., 0.]; 3],
            uvs: vec![[0., 0.]; 3],
            indices: vec![0, 1, 2],
            ..Mesh::default()
        };
        renderer.set_head_mesh(&mesh);
        renderer.set_scene(&scene);
        let camera = Camera::look_at(Vec3::new(0., 6., 12.), Vec3::ZERO);
        let frame = |r: &mut Renderer| r.render_to_image(64, 64, &camera).unwrap();
        let first = frame(&mut renderer);
        assert_eq!(renderer.draw_counts().shadow.triangles, CASCADES as u64);
        assert!(first == frame(&mut renderer));
        assert_eq!(renderer.draw_counts().shadow.triangles, 0);
        assert_eq!(renderer.shadow_cache_counts(), (1, 1));

        scene.parts[0].position.x += 0.5;
        renderer.move_parts(&scene, &[0]);
        frame(&mut renderer);
        assert_eq!(renderer.shadow_cache_counts(), (1, 2));

        // Two replacements can reuse the original pool ranges while
        // changing the geometry behind otherwise identical arguments.
        renderer.set_head_mesh(&mesh);
        mesh.positions[1][1] = 0.5;
        renderer.set_head_mesh(&mesh);
        frame(&mut renderer);
        frame(&mut renderer);
        assert_eq!(renderer.shadow_cache_counts(), (2, 3));

        for terrain in [TerrainMapping::Water, TerrainMapping::Blades] {
            mesh.terrain = Some(terrain);
            renderer.set_head_mesh(&mesh);
            renderer.set_time(0.);
            frame(&mut renderer);
            renderer.set_time(1.);
            frame(&mut renderer);
            assert_eq!(renderer.draw_counts().shadow.triangles, CASCADES as u64);
        }
        assert_eq!(renderer.shadow_cache_counts(), (2, 7));
    }
}
