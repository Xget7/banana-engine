use rook_dom::{Dom, InstanceId};
use rook_types::{UserInputState, UserInputType, Value, Vector3};

use crate::runtime::world::InputState;

const MODIFIER_KEYS: [&[&str]; 4] = [
    &["LeftShift", "RightShift"],
    &["LeftControl", "RightControl"],
    &["LeftAlt", "RightAlt"],
    &["LeftMeta", "RightMeta", "LeftSuper", "RightSuper"],
];

fn key_value(name: &str) -> Option<u32> {
    rook_reflection::database()
        .enum_by_name("KeyCode")?
        .item_value(name)
}

impl InputState {
    pub fn held_modifiers(&self) -> u8 {
        MODIFIER_KEYS
            .iter()
            .enumerate()
            .filter(|(_, names)| {
                names
                    .iter()
                    .filter_map(|name| key_value(name))
                    .any(|key| self.keys.contains(&key))
            })
            .fold(0, |held, (item, _)| held | 1 << item)
    }

    pub fn note_modifiers(&mut self, input: InstanceId) {
        let held = self.held_modifiers();
        self.modifiers.insert(input, held);
    }
}

pub fn input_object(
    dom: &mut Dom,
    key_code: u32,
    input_type: UserInputType,
    state: UserInputState,
    position: (f32, f32),
    delta: (f32, f32),
) -> Option<InstanceId> {
    let id = dom.create_by_name("InputObject").ok()?;
    let class = dom.get(id)?.class;
    let db = dom.database();
    let set = |dom: &mut Dom, name: &str, value: Value| {
        if let Some(p) = db.find_property(class, name) {
            dom.load_property(id, p.id, value);
        }
    };
    set(dom, "KeyCode", Value::Enum(key_code));
    set(dom, "UserInputType", input_type.into());
    set(dom, "UserInputState", state.into());
    set(
        dom,
        "Position",
        Value::Vector3(Vector3::new(position.0, position.1, 0.0)),
    );
    set(
        dom,
        "Delta",
        Value::Vector3(Vector3::new(delta.0, delta.1, 0.0)),
    );
    Some(id)
}
