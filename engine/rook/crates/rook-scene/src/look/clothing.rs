//! Classic clothing (Shirt, Pants, ShirtGraphic) on characters' bodies:
//! each body part of a character wearing them draws them as images over
//! itself, painted on the CPU from the templates ([`composite`]). An R15
//! body MeshPart draws one image through its mesh's UVs ([`r15`]); an R6
//! body part one on each face of its box ([`r6`]). The part's own color
//! shows wherever the clothing is clear, as under a Decal.
//! See `docs/behavior/characters/looks.md#classic-clothing`.

mod composite;
mod r15;
mod r6;
#[cfg(test)]
mod tests;

use super::*;
use composite::{Canvas, Paint, Template};
use rook_content::decode::image::{Image, ImageFormat};
use rook_content::decode::mesh::Mesh;

/// The images clothing is painted from and into.
#[derive(Debug, Default)]
pub(crate) struct Wardrobe {
    /// The template files asked for, and their pixels once loaded: the
    /// scene keeps no other image's pixels (`LoadedImages`).
    kept: FxHashMap<FileRef, Option<Arc<Image>>>,
    /// The paintings made, by hash.
    painted: FxHashSet<ImageHash>,
}

impl Wardrobe {
    /// Keep `image`'s pixels if it's a template.
    pub(crate) fn keep(&mut self, key: &FileRef, image: &Arc<Image>) {
        if let Some(slot) = self.kept.get_mut(key) {
            *slot = Some(image.clone());
        }
    }
}

/// The image layers' z: below any Decal's `ZIndex` (Inference: Roblox
/// paints clothing into the body's own texture), above `i32::MIN`, which
/// `rook-render` keeps for entries drawn over everything.
pub(crate) const CLOTHING_Z: i32 = i32::MIN + 1;

/// The template's size in pixels (creator-docs classic-clothing).
const TEMPLATE: [f32; 2] = [585.0, 559.0];

/// The template's torso FRONT square (128 × 128 at 231, 74; creator-docs
/// classic-clothing), 0 to 1 across and down: where a T-shirt goes.
const FRONT: ([f32; 2], [f32; 2]) = (
    [231.0 / TEMPLATE[0], 74.0 / TEMPLATE[1]],
    [359.0 / TEMPLATE[0], 202.0 / TEMPLATE[1]],
);

/// Which of a character's clothing a body part shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shows {
    shirt: bool,
    pants: bool,
    /// The T-shirt, on its front.
    graphic: bool,
}

const TORSO: Shows = Shows {
    shirt: true,
    pants: true,
    graphic: true,
};
const ARM: Shows = Shows {
    shirt: true,
    pants: false,
    graphic: false,
};
const LEG: Shows = Shows {
    shirt: false,
    pants: true,
    graphic: false,
};

/// A template as worn: its pixels, its clothing's `Color3`, and whether
/// it's a T-shirt.
type Worn = (Arc<Image>, [f32; 3], bool);

/// The first of `class` in `character`, by the property its image is in:
/// its URL and `Color3`.
fn worn_item(
    dom: &Dom,
    character: InstanceId,
    class: &str,
    names: &[&str],
) -> Option<(String, [f32; 3])> {
    let item = dom.find_first_child_of_class(character, class)?;
    // Trimmed: the avatar API gives some templates with a space after.
    let url = content_url(dom, item, names).trim().to_owned();
    let tint = (dom.color3_property(item, "Color3")).map_or([1.0; 3], Color3::to_array);
    (!url.is_empty()).then_some((url, tint))
}

impl SceneCache {
    /// The clothing a character's body part draws over itself as drawn in
    /// `part`, once what it's painted from has loaded (until then, none;
    /// a template that failed is left out).
    pub(super) fn clothing(
        &mut self,
        dom: &Dom,
        id: InstanceId,
        part: &PartInstance,
        decals: Decals,
    ) -> Vec<PartInstance> {
        let Some(character) = dom.parent(id) else {
            return Vec::new();
        };
        let package = match decals {
            Decals::Character(m) => Some(m),
            _ => None,
        };
        let name = dom.name(id);
        let body = package.is_some() || r15::region(name).is_some() || r6::limb(name).is_some();
        if !body
            || dom
                .find_first_child_of_class(character, "Humanoid")
                .is_none()
        {
            return Vec::new();
        }
        let painted = match part.shape {
            DrawShape::File(_) if package.is_some() => r15::package_region(dom.name(id))
                .and_then(|region| self.mesh_clothing(dom, id, character, region))
                .map(|image| vec![(image, ImagePlacement::MeshUv)]),
            DrawShape::File(_) if dom.class_name(id) == "MeshPart" => r15::region(dom.name(id))
                .and_then(|region| self.mesh_clothing(dom, id, character, region))
                .map(|image| vec![(image, ImagePlacement::MeshUv)]),
            DrawShape::Part(rook_types::PartShape::Block) => {
                r6::limb(dom.name(id)).and_then(|limb| self.r6_clothing(dom, id, character, limb))
            }
            _ => None,
        };
        let layer = |(image, placement), z| PartInstance {
            color: [1.0; 3],
            texture: None,
            surfaces: [None; 6],
            material: Material::SmoothPlastic,
            maps: MaterialMaps::NONE,
            double_sided: false,
            layer: Layer::Image {
                image,
                placement,
                z,
                on_transparent: part.transparency > 0.0,
            },
            ..*part
        };
        let mut layers = Vec::new();
        if let Some(mesh) = package {
            // Package textures use the same mesh atlas as the clothes.
            for (content, legacy, z) in [
                ("BaseTextureContent", "BaseTextureId", CLOTHING_Z),
                ("OverlayTextureContent", "OverlayTextureId", CLOTHING_Z + 2),
            ] {
                if let Some(url) = character::asset(dom, mesh, content, legacy)
                    && let FileState::Loaded(hash) = self.file_state(id, &url, Want::Texture(0))
                {
                    layers.push(layer((ImageHash(hash), ImagePlacement::MeshUv), z));
                }
            }
        }
        let z = CLOTHING_Z + i32::from(package.is_some());
        layers.extend(
            painted
                .unwrap_or_default()
                .into_iter()
                .map(|image| layer(image, z)),
        );
        layers
    }

    /// The templates `character` wears that `shows` covers, in the order
    /// they're painted: Pants under the Shirt (Inference: a shirt's hem
    /// covers the waistband), the T-shirt over both (creator-docs: on the
    /// front torso). `None` while any is loading, or if none is worn; also
    /// what they are, into `key`.
    fn worn(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        character: InstanceId,
        shows: Shows,
        key: &mut blake3::Hasher,
    ) -> Option<Vec<Worn>> {
        let items = [
            (
                shows.pants,
                "Pants",
                ["PantsTemplateContent", "PantsTemplate"],
                false,
            ),
            (
                shows.shirt,
                "Shirt",
                ["ShirtTemplateContent", "ShirtTemplate"],
                false,
            ),
            (
                shows.graphic,
                "ShirtGraphic",
                ["TextureContent", "Graphic"],
                true,
            ),
        ];
        let mut out = Vec::new();
        for (shown, class, names, graphic) in items {
            let Some((url, tint)) = shown
                .then(|| worn_item(dom, character, class, &names))
                .flatten()
            else {
                continue;
            };
            let Some(r) = ContentRef::parse(&url) else {
                continue;
            };
            let file = (r.clone(), Want::Image);
            self.wardrobe.kept.entry(file.clone()).or_insert(None);
            match self.file_state_of(part, r, Want::Image) {
                FileState::Loading => return None,
                FileState::Failed => {}
                FileState::Loaded(hash) => {
                    // Rook's choice: an image some GUI loaded before it was
                    // worn has no pixels kept, and is left out.
                    let Some(Some(image)) = self.wardrobe.kept.get(&file) else {
                        continue;
                    };
                    key.update(&hash);
                    key.update(&[u8::from(graphic)]);
                    for c in tint {
                        key.update(&c.to_le_bytes());
                    }
                    out.push((image.clone(), tint, graphic));
                }
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// `worn` painted through `mesh` onto a `width` × `height` image, kept
    /// as `hash` (once).
    fn painted(
        &mut self,
        worn: &[Worn],
        mesh: &Mesh,
        (width, height): (u32, u32),
        hash: ImageHash,
    ) -> Option<ImageHash> {
        if self.wardrobe.painted.contains(&hash) {
            return Some(hash);
        }
        let paints: Vec<Paint> = worn
            .iter()
            .filter_map(|(image, tint, graphic)| {
                let t = Template::of(image, *tint)?;
                Some(if *graphic {
                    Paint::Over(t, FRONT.0, FRONT.1)
                } else {
                    Paint::Template(t)
                })
            })
            .collect();
        let mut canvas = Canvas::new(width, height);
        canvas.paint(mesh, &paints);
        let rgba = ::image::RgbaImage::from_raw(width, height, canvas.pixels)?;
        let image = Image::from_rgba(rgba, ImageFormat::Png, width.max(height)).ok()?;
        self.images.add(hash, Arc::new(image));
        self.wardrobe.painted.insert(hash);
        Some(hash)
    }
}
