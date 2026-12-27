use crate::tests::*;

#[test]
fn legacy_lowercase_members() {
    expect(
        r#"
        local m = Instance.new("Model", workspace)
        local p = Instance.new("Part")
        p.Parent = m
        print(m:findFirstChild("Part") == p, #m:children(), #m:getChildren())
        local c = p:clone()
        print(c.Parent, c.Name)
        p:remove()
        print(p.Parent, #m:GetChildren())
        print(game:service("Workspace") == workspace)
        print(game.workspace == workspace, game.Workspace == workspace)
        print(m.className, p.className)
        local lighting = game:GetService("Lighting")
        print(game.lighting == lighting)
        local s = Instance.new("Sound")
        s.Playing = true
        local h = Instance.new("Humanoid")
        h.maxHealth = 50
        print(s.isPlaying, h.MaxHealth, h.maxHealth, p.brickColor == p.BrickColor)
        "#,
        0,
        &[
            "true 1 1",
            "nil Part",
            "nil 0",
            "true",
            "true true",
            "Model Part",
            "true",
            "true 50 50 true",
        ],
    );
}
