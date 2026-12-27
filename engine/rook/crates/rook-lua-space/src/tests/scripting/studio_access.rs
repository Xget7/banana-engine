use crate::tests::*;

#[test]
fn a_newproxy_names_the_collision_group_nil() {
    expect(
        r#"
        local physics = game:GetService("PhysicsService")
        physics:RegisterCollisionGroup(newproxy())
        print(physics:IsCollisionGroupRegistered("nil"), physics:IsCollisionGroupRegistered(newproxy()))
        physics:UnregisterCollisionGroup("nil")
        physics:CreateCollisionGroup(newproxy())
        print(physics:IsCollisionGroupRegistered("nil"))
        "#,
        0,
        &["true true", "true"],
    );
}
