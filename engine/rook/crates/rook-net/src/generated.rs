use super::*;

#[derive(Debug, Default)]
pub(super) struct Generated {
    drawn: FxHashMap<InstanceId, u64>,
    sent: FxHashMap<u64, usize>,
    added: Vec<u64>,
    dropped: Vec<u64>,
}

fn mesh_content() -> PropertyId {
    static KEY: std::sync::LazyLock<PropertyId> = std::sync::LazyLock::new(|| {
        let db = rook_reflection::database();
        let class = db.class_by_name("MeshPart").expect("MeshPart class").id;
        db.find_property(class, "MeshContent")
            .expect("MeshContent")
            .id
    });
    *KEY
}

fn generated_in(value: &Value) -> Option<u64> {
    match value {
        Value::Content(content) => rook_dom::generated_content_id(content.as_uri()?),
        _ => None,
    }
}

impl Generated {
    pub(super) fn idle(&self, server: &Dom) -> bool {
        self.drawn.is_empty() && !server.has_generated_meshes()
    }

    pub(super) fn node(&mut self, node: &Node) {
        let key = mesh_content();
        let drawn = node
            .properties
            .iter()
            .find(|(property, _)| *property == key)
            .and_then(|(_, value)| generated_in(value));
        self.draw(node.id, drawn);
        for child in &node.children {
            self.node(child);
        }
    }

    pub(super) fn update(&mut self, update: &Update) {
        match update {
            Update::Place { tree, .. } => self.node(tree),
            Update::Property {
                id,
                property,
                value,
            } if *property == mesh_content() => self.draw(*id, generated_in(value)),
            Update::Destroying(id) => self.draw(*id, None),
            _ => {}
        }
    }

    fn draw(&mut self, part: InstanceId, mesh: Option<u64>) {
        let before = match mesh {
            Some(mesh) => self.drawn.insert(part, mesh),
            None => self.drawn.remove(&part),
        };
        if before == mesh {
            return;
        }
        if let Some(mesh) = mesh {
            let added = &mut self.added;
            *self.sent.entry(mesh).or_insert_with(|| {
                added.push(mesh);
                0
            }) += 1;
        }
        if let Some(before) = before
            && let Some(count) = self.sent.get_mut(&before)
        {
            *count -= 1;
            self.dropped.push(before);
        }
    }

    pub(super) fn added(&mut self, server: &Dom) -> Vec<(u64, GeneratedMesh)> {
        self.added
            .drain(..)
            .filter_map(|id| Some((id, server.shared_generated_mesh(id)?)))
            .collect()
    }

    pub(super) fn released(&mut self) -> Vec<u64> {
        let mut released = Vec::new();
        for id in self.dropped.drain(..) {
            if self.sent.get(&id) == Some(&0) {
                self.sent.remove(&id);
                released.push(id);
            }
        }
        released
    }
}
