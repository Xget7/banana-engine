use super::*;

impl SceneCache {
    pub(super) fn mesh_part(
        &mut self,
        dom: &Dom,
        id: InstanceId,
        size: Vec3,
        mut out: PartInstance,
    ) -> (PartInstance, Decals) {
        // Its own mesh file, scaled by Size / InitialSize; with an empty
        // MeshId, its Size box (observed).
        let url = mesh_id(dom, id);
        if url.is_empty() {
            self.settle(id, id, Settled::Empty);
            return (out, Decals::Faces);
        }
        let initial = dom
            .vector3_property(id, "InitialSize")
            .unwrap_or(Vec3::ZERO);
        let drawn = if url.starts_with(rook_dom::OPAQUE_CONTENT_PREFIX)
            || rook_dom::generated_content_id(&url).is_some()
        {
            self.use_held_mesh(dom, id, &url)
                .map_or(FileDraw::Nothing, FileDraw::Mesh)
        } else {
            #[cfg(feature = "spatial-loading-lab")]
            if self.defer_mesh(dom, id, &url, size, initial) {
                out.transparency = 1.0;
                return (out, Decals::None);
            }
            self.file(id, id, &url)
        };
        let scale = mesh_part_scale(size, initial);
        match drawn {
            FileDraw::Mesh(hash) => {
                out.shape = DrawShape::File(hash);
                out.size = scale;
                out.double_sided = dom.bool_property(id, "DoubleSided").unwrap_or(false);
                out.fidelity = match dom.enum_property(id, "RenderFidelity") {
                    Some(1) => Fidelity::Precise,
                    Some(2) => Fidelity::Performance,
                    _ => Fidelity::Automatic,
                };
                self.mesh_texture(dom, id, id, &mut out, [1.0; 3]);
            }
            FileDraw::Empty => {}
            FileDraw::Nothing => {
                if is_fallback_head(self, dom, id, &url)
                    && let MeshLook::Head { scale } = MeshKind::Head.look(size, Vec3::ONE)
                {
                    // Rook's choice: Roblox's own heads always load, so a
                    // character whose head can't be had (a refused asset)
                    // keeps the classic head, fitted to its box as a Head
                    // SpecialMesh of Scale 1 is, its face drawn through
                    // the head's UVs.
                    out.shape = DrawShape::Head;
                    out.size = scale;
                    return (out, Decals::MeshUv);
                }
                out.transparency = 1.0;
                return (out, Decals::None);
            }
        }
        // Decals on a MeshPart are projected onto its faces (observed).
        (out, Decals::Faces)
    }

    /// A mesh's texture (`TextureId` of `mesh`, a MeshPart's `TextureID`),
    /// observed in Studio 0.742 (2026-10-13): once loaded it replaces the
    /// part's color, times `tint` (the mesh's `VertexColor`); while it
    /// loads the mesh is black; if it fails, or there is none, the mesh
    /// keeps the part's color.
    pub(super) fn mesh_texture(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        mesh: InstanceId,
        out: &mut PartInstance,
        tint: [f32; 3],
    ) {
        let url = texture_id(dom, mesh);
        if url.is_empty() {
            return;
        }
        match self.file_state(part, &url, Want::Texture(0)) {
            FileState::Loaded(hash) => {
                out.texture = Some(ImageHash(hash));
                out.color = tint;
            }
            FileState::Loading => out.color = [0.0; 3],
            FileState::Failed => {}
        }
    }
}

/// Whether `part` is a character's head (named Head, in a model with a
/// Humanoid) whose mesh file `url` failed: it draws the classic head.
pub(super) fn is_fallback_head(
    cache: &mut SceneCache,
    dom: &Dom,
    part: InstanceId,
    url: &str,
) -> bool {
    dom.name(part) == "Head"
        && dom
            .parent(part)
            .is_some_and(|m| dom.find_first_child_of_class(m, "Humanoid").is_some())
        && matches!(cache.file_state(part, url, Want::Mesh), FileState::Failed)
}
