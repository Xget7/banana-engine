//! What the simulation worker posts to the page for each drawn frame, as
//! MessagePack. The two are separate WebAssembly modules (Luau needs
//! Emscripten, wgpu's WebGPU backend needs wasm-bindgen), so the page
//! keeps a scene of its own that each packet brings up to date.

use rook_content::decode::image::Image;
use rook_content::decode::mesh::Mesh;
use rook_render::remote::RemoteFrame;
use rook_render::{Camera, Renderer};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Packet {
    pub camera: Camera,
    /// With the first frame only.
    pub install: Option<Install>,
    pub frame: RemoteFrame,
}

/// What the renderer takes from Roblox's client packages
/// (`rook_scene::Installed`, which the page can't name: rook-scene needs
/// the engine).
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Install {
    pub head: Option<Mesh>,
    pub surfaces: Option<[Image; 2]>,
    pub water: Option<Vec<Image>>,
    /// The BRDF table's side, 0 for none, and its texels.
    pub brdf_size: u32,
    #[serde(with = "rook_types::byte_strings::buffer")]
    pub brdf: Vec<u8>,
}

impl Install {
    /// What the renderer refused, as `rook_scene::Installed::apply` warns.
    #[allow(dead_code)]
    pub fn apply(&self, renderer: &mut Renderer) -> Vec<&'static str> {
        let mut refused = Vec::new();
        if let Some(head) = &self.head {
            renderer.set_head_mesh(head);
        }
        if let Some([colors, normals]) = &self.surfaces
            && !renderer.set_surface_atlases(colors, normals)
        {
            refused.push("textures/plastic/diffuse.dds and normal.dds");
        }
        if self.brdf_size > 0 && !renderer.set_brdf_table(self.brdf_size, &self.brdf) {
            refused.push("textures/brdfLUT.dds");
        }
        if let Some(frames) = &self.water
            && !renderer.set_water_normals(frames)
        {
            refused.push("textures/water/normal_*.dds");
        }
        refused
    }
}
