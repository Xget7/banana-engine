use crate::tests::*;

/// Motor6D.ChildName and ParentName derive from Part1.Name and Part0.Name
/// as Creator Hub documents: empty when unset, live after rename, and
/// assignment is accepted without changing the derived value. Other
/// engine-only Motor6D properties stay denied.
#[test]
fn motor6d_child_and_parent_names_follow_parts() {
    expect(
        r#"
        local m = Instance.new("Motor6D")
        print("[" .. m.ChildName .. "]", "[" .. m.ParentName .. "]")
        local p0 = Instance.new("Part")
        p0.Name = "Torso"
        local p1 = Instance.new("Part")
        p1.Name = "Head"
        m.Part0 = p0
        m.Part1 = p1
        print(m.ParentName, m.ChildName)
        p0.Name = "Torso2"
        p1.Name = "Head2"
        print(m.ParentName, m.ChildName)
        m.ChildName = "Ignored"
        m.ParentName = "Ignored"
        print(m.ParentName, m.ChildName)
        local ok = pcall(function() m.ChildName = {} end)
        print("bad write", ok)
        m.Part1 = nil
        print("[" .. m.ChildName .. "]", m.ParentName)
        local hidden = pcall(function() return m.EnableSkinning end)
        print("denied", hidden)
        "#,
        0,
        &[
            "[] []",
            "Torso Head",
            "Torso2 Head2",
            "Torso2 Head2",
            "bad write false",
            "[] Torso2",
            "denied false",
        ],
    );
}
