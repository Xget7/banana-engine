use rook_dom::Dom;
use rook_formats::{Format, copy_into_dom, from_dom, load, save};
use rook_types::{Value, Vector3};

#[test]
fn documented_avatar_rules_round_trip_in_both_formats() {
    let mut dom = Dom::new();
    let root = dom.root();
    let rules = dom.create_by_name("AvatarRules").unwrap();
    dom.set_parent(rules, Some(root)).unwrap();
    let hitbox = Value::Vector3(Vector3::new(3.0, 6.0, 2.0));
    for (class, name, value) in [
        (
            "AvatarAccessoryRules",
            "EnableSpawnEffects",
            Value::Bool(false),
        ),
        (
            "AvatarCollisionRules",
            "BodyPartsCollidableOnDeath",
            Value::Bool(false),
        ),
        ("AvatarCollisionRules", "HitboxSize", hitbox.clone()),
        (
            "AvatarCollisionRules",
            "TouchAndQueryDetectionMode",
            Value::Enum(2),
        ),
    ] {
        let category = dom
            .find_first_child_of_class(rules, class)
            .unwrap_or_else(|| {
                let category = dom.create_by_name(class).unwrap();
                dom.set_parent(category, Some(rules)).unwrap();
                category
            });
        dom.set_property_by_name(category, name, value).unwrap();
    }
    for format in [Format::Binary, Format::Xml] {
        let bytes = save(&from_dom(&dom, &[rules]), format).unwrap();
        let mut again = Dom::new();
        let root = again.root();
        copy_into_dom(&load(&bytes).unwrap().dom, &mut again, root);
        let rules = again
            .find_first_child_of_class(root, "AvatarRules")
            .unwrap();
        let accessory = again
            .find_first_child_of_class(rules, "AvatarAccessoryRules")
            .unwrap();
        let collision = again
            .find_first_child_of_class(rules, "AvatarCollisionRules")
            .unwrap();
        let read = |id, name| again.property(id, again.property_id(id, name).unwrap());
        assert_eq!(
            [
                read(accessory, "EnableSpawnEffects"),
                read(accessory, "HeadAccessoryOverride"),
                read(collision, "BodyPartsCollidableOnDeath"),
                read(collision, "HitboxSize"),
                read(collision, "TouchAndQueryDetectionMode"),
            ],
            [
                Some(Value::Bool(false)),
                Some(Value::Int64(-1)),
                Some(Value::Bool(false)),
                Some(hitbox.clone()),
                Some(Value::Enum(2)),
            ],
            "{format:?}"
        );
    }
}
