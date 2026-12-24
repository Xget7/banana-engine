use super::*;

impl SceneCache {
    /// A part's Decals and Textures, in child order, each drawn over `part`
    /// once its image has loaded. While an image loads, or after it fails,
    /// it draws nothing: a Decal whose `Texture` changes doesn't keep its
    /// old image (observed in Studio 0.742, 2026-10-13).
    pub(super) fn images(
        &mut self,
        dom: &Dom,
        id: InstanceId,
        part: &PartInstance,
        decals: Decals,
    ) -> Vec<PartInstance> {
        let mut out = Vec::new();
        if let Some(url) = default_face(dom, id, part)
            && let FileState::Loaded(hash) = self.file_state(id, url, Want::Texture(0))
        {
            out.push(PartInstance {
                color: [1.0; 3],
                texture: None,
                surfaces: [None; 6],
                material: Material::SmoothPlastic,
                maps: MaterialMaps::NONE,
                double_sided: false,
                layer: Layer::Image {
                    image: ImageHash(hash),
                    placement: ImagePlacement::MeshUv,
                    z: 1,
                    on_transparent: part.transparency > 0.0,
                },
                ..*part
            });
        }
        for &child in dom.children(id) {
            let class = dom.class_name(child);
            if class != "Decal" && class != "Texture" {
                continue;
            }
            let Some(source) = image_source(
                dom,
                child,
                &["TextureContent", "Texture", "ColorMapContent", "ColorMap"],
            ) else {
                continue;
            };
            let hash = match source {
                ImageSource::Url(url) => {
                    let FileState::Loaded(hash) = self.file_state(id, &url, Want::Texture(0))
                    else {
                        continue;
                    };
                    ImageHash(hash)
                }
                ImageSource::Editable(image_id) => {
                    let Some(hash) = self.editable_image_layer(dom, id, image_id) else {
                        continue;
                    };
                    hash
                }
            };
            let face = dom
                .enum_property(child, "Face")
                .and_then(NormalId::from_u32)
                .unwrap_or(NormalId::Front);
            let placement = match (decals, class) {
                (Decals::MeshUv | Decals::Character(_), _) => ImagePlacement::MeshUv,
                (Decals::Faces, "Texture") => ImagePlacement::Tiled(
                    face,
                    Tiling {
                        studs_per_tile: Vec2::new(
                            dom.float_property(child, "StudsPerTileU").unwrap_or(2.0),
                            dom.float_property(child, "StudsPerTileV").unwrap_or(2.0),
                        ),
                        offset: Vec2::new(
                            dom.float_property(child, "OffsetStudsU").unwrap_or(0.0),
                            dom.float_property(child, "OffsetStudsV").unwrap_or(0.0),
                        ),
                    },
                ),
                _ => ImagePlacement::Face(face),
            };
            out.push(PartInstance {
                color: dom
                    .color3_property(child, "Color3")
                    .map(Color3::to_array)
                    .unwrap_or([1.0; 3]),
                transparency: super::transparency(dom, child),
                texture: None,
                surfaces: [None; 6],
                material: match part.material {
                    Material::SmoothPlastic => Material::SmoothPlastic,
                    _ => Material::Plastic,
                },
                maps: MaterialMaps::NONE,
                double_sided: false,
                layer: Layer::Image {
                    image: hash,
                    placement,
                    z: dom.float_property(child, "ZIndex").unwrap_or(1.0) as i32,
                    // On an invisible part too (measured: Studio hides a
                    // decal on a Transparency 1 part under water, where one
                    // on an opaque part shows through it).
                    on_transparent: part.transparency > 0.0,
                },
                ..*part
            });
        }
        out
    }
}

/// Roblox's default face, which a character's head drawn as the classic
/// head in place of its own mesh file ([`super::meshes::is_fallback_head`])
/// wears when it has no face Decal: such heads (dynamic heads) draw their
/// face in their own texture, which can't be had either (Rook's choice;
/// Observed: user 1's dynamic head shows this face in Roblox's thumbnail).
pub(super) fn default_face(dom: &Dom, id: InstanceId, part: &PartInstance) -> Option<&'static str> {
    // Only a fallback draws the classic head from a MeshPart or a file
    // mesh; a Head SpecialMesh without a face shows none.
    let file = dom.class_name(id) == "MeshPart"
        || part_mesh(dom, id).is_some_and(|(kind, ..)| kind == MeshKind::File);
    let fallback = part.shape == DrawShape::Head && file;
    let has_face = dom
        .children(id)
        .iter()
        .any(|&c| dom.is_a(c, "Decal") && dom.name(c).eq_ignore_ascii_case("face"));
    (fallback && !has_face).then_some("rbxasset://textures/face.png")
}
