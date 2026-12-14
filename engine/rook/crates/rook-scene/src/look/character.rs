//! R6 package geometry lives on the character model rather than the part.
//! Keep the ordinary limb (including its clothes) until its mesh is ready.
use super::*;

pub(super) fn asset(dom: &Dom, mesh: InstanceId, content: &str, legacy: &str) -> Option<String> {
    let url = content_url(dom, mesh, &[content, legacy]);
    if !url.trim().is_empty() {
        return Some(url.trim().to_owned());
    }
    let id = dom.number_property(mesh, legacy)?;
    (id > 0.0 && id.fract() == 0.0).then(|| format!("rbxassetid://{id:.0}"))
}

impl SceneCache {
    pub(super) fn character_mesh(
        &mut self,
        dom: &Dom,
        id: InstanceId,
        out: &mut PartInstance,
    ) -> Option<InstanceId> {
        let (body, standard) = match dom.name(id) {
            "Head" => (0, Vec3::new(2., 1., 1.)),
            "Torso" => (1, Vec3::new(2., 2., 1.)),
            "Left Arm" => (2, Vec3::new(1., 2., 1.)),
            "Right Arm" => (3, Vec3::new(1., 2., 1.)),
            "Left Leg" => (4, Vec3::new(1., 2., 1.)),
            "Right Leg" => (5, Vec3::new(1., 2., 1.)),
            _ => return None,
        };
        let model = dom.parent(id)?;
        let human = dom.find_first_child_of_class(model, "Humanoid")?;
        if dom.enum_property(human, "RigType") == Some(1) {
            return None;
        }
        let mesh = dom.children(model).iter().rev().copied().find(|&m| {
            dom.class_name(m) == "CharacterMesh" && dom.enum_property(m, "BodyPart") == Some(body)
        })?;
        let url = asset(dom, mesh, "MeshContent", "MeshId")?;
        let FileState::Loaded(hash) = self.file_state(id, &url, Want::Mesh) else {
            return None;
        };
        out.shape = DrawShape::File(MeshHash(hash));
        out.size /= standard;
        out.material = Material::SmoothPlastic;
        Some(mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rook_types::{Content, Value};
    #[test]
    fn package_falls_back_until_loaded_and_only_replaces_matching_r6_limb() {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        let model = dom.create_by_name("Model").unwrap();
        dom.set_parent(model, Some(ws)).unwrap();
        let h = dom.create_by_name("Humanoid").unwrap();
        let p = dom.create_by_name("Part").unwrap();
        let m = dom.create_by_name("CharacterMesh").unwrap();
        for i in [h, p, m] {
            dom.set_parent(i, Some(model)).unwrap();
        }
        dom.set_name(p, "Torso".into()).unwrap();
        dom.set_property_by_name(h, "RigType", Value::Enum(0))
            .unwrap();
        dom.set_property_by_name(m, "BodyPart", Value::Enum(1))
            .unwrap();
        let url = "rbxassetid://123";
        for prop in ["MeshContent", "BaseTextureContent", "OverlayTextureContent"] {
            dom.set_property_by_name(m, prop, Value::Content(Content::from_uri(url.to_owned())))
                .unwrap();
        }
        let r = Arc::new(Resolver::new(rook_content::Config::empty()));
        let mut cache = SceneCache::new(&dom, Floors::default(), r, Vec3::ZERO);
        let shape = cache.part(&dom, p).unwrap().part.shape;
        assert!(matches!(shape, DrawShape::Part(_)));
        for want in [Want::Mesh, Want::Texture(0)] {
            cache
                .files
                .loaded_for_test((ContentRef::parse(url).unwrap(), want), [7; 32]);
        }
        let drawn = cache.part(&dom, p).unwrap();
        assert_eq!(drawn.part.shape, DrawShape::File(MeshHash([7; 32])));
        assert_eq!(drawn.images.len(), 2);
        dom.set_property_by_name(m, "BodyPart", Value::Enum(3))
            .unwrap();
        assert_eq!(cache.part(&dom, p).unwrap().part.shape, shape);
        dom.set_property_by_name(m, "BodyPart", Value::Enum(1))
            .unwrap();
        dom.set_property_by_name(h, "RigType", Value::Enum(1))
            .unwrap();
        assert_eq!(cache.part(&dom, p).unwrap().part.shape, shape);
    }
}
