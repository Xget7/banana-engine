use crate::tests::*;

const RIG: &str = r#"
local function part(parent, name, size, at)
    local p = Instance.new("Part")
    p.Name = name
    p.Size = size
    p.CFrame = CFrame.new(at)
    p.Parent = parent
    return p
end
local function attach(parent, name, at)
    local a = Instance.new("Attachment")
    a.Name = name
    a.Position = at
    a.Parent = parent
    return a
end
local function body(rigType)
    local m = Instance.new("Model")
    local h = Instance.new("Humanoid")
    h.RigType = rigType or Enum.HumanoidRigType.R15
    h.Parent = m
    part(m, "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 10, 0))
    local torso = part(m, rigType == Enum.HumanoidRigType.R6 and "Torso" or "UpperTorso",
        Vector3.new(4, 4, 2), Vector3.new(0, 10, 0))
    attach(torso, "BodyFrontAttachment", Vector3.new(0, 0, -1))
    attach(torso, "BodyBackAttachment", Vector3.new(0, 0, 1))
    m.Parent = workspace
    return m, h, torso
end
local function wear(h, name, kind, size, own, slot)
    local a = Instance.new("Accessory")
    a.Name = name
    a.AccessoryType = kind
    local handle = part(a, "Handle", size, Vector3.zero)
    attach(handle, slot or "BodyFrontAttachment", own or Vector3.zero)
    h:AddAccessory(a)
    return a, handle
end
local function apply(h, categories)
    local ok, err = pcall(h.ApplyAvatarRulesAsync, h, {AvatarRules = categories})
    return ok, tostring(err)
end
local function tree(class, properties)
    local root = Instance.new("AvatarRules")
    local category = Instance.new(class)
    for name, value in properties do
        category[name] = value
    end
    category.Parent = root
    return root, category
end
"#;

#[track_caller]
fn expect_rules(source: &str, lines: &[&str]) {
    expect(&format!("{RIG}{source}"), 2, lines);
}

#[test]
fn collision_rules_expose_documented_properties_with_defaults() {
    expect_rules(
        r#"
        local c = Instance.new("AvatarCollisionRules")
        print(c.BodyPartsCollidableOnDeath, c.HitboxSize, c.TouchAndQueryDetectionMode)
        local changed = {}
        c.Changed:Connect(function(name) table.insert(changed, name) end)
        c.BodyPartsCollidableOnDeath = false
        c.HitboxSize = Vector3.new(3, 6, 2)
        c.TouchAndQueryDetectionMode = "UseHitbox"
        print(c.BodyPartsCollidableOnDeath, c.HitboxSize, c.TouchAndQueryDetectionMode)
        local copy = c:Clone()
        print(copy.BodyPartsCollidableOnDeath, copy.HitboxSize, copy.TouchAndQueryDetectionMode)
        for _, item in Enum.AvatarSettingsTouchAndQueryDetectionMode:GetEnumItems() do
            print(item.Name, item.Value)
        end
        print((pcall(function() c.HitboxSize = 5 end)),
            (pcall(function() c.TouchAndQueryDetectionMode = "Nope" end)),
            (pcall(function() return c.NotARule end)))
        task.wait()
        print(table.concat(changed, ","))
        "#,
        &[
            "true 2, 5.5, 1 Enum.AvatarSettingsTouchAndQueryDetectionMode.UseParts",
            "false 3, 6, 2 Enum.AvatarSettingsTouchAndQueryDetectionMode.UseHitbox",
            "false 3, 6, 2 Enum.AvatarSettingsTouchAndQueryDetectionMode.UseHitbox",
            "UseParts 0",
            "UseCollider 1",
            "UseHitbox 2",
            "false false false",
            "BodyPartsCollidableOnDeath,HitboxSize,TouchAndQueryDetectionMode",
        ],
    );
}

#[test]
fn collision_rule_trees_apply_every_documented_property() {
    expect_rules(
        r#"
        local m, h, torso = body()
        local root, c = tree("AvatarCollisionRules", {
            CollisionMode = "SingleCollider",
            SingleColliderSize = Vector3.new(2, 4, 1),
            TouchAndQueryDetectionMode = "UseHitbox",
            HitboxSize = Vector3.new(3, 4, 2),
            BodyPartsCollidableOnDeath = false,
        })
        h:ApplyAvatarRulesAsync(root)
        print(m.CollisionPart.Size, m.HitboxPart.Size, m.HitboxPart.CanTouch, m.CollisionPart.CanTouch)
        print(h:GetCanCollideOnDeath(torso, true))
        c.TouchAndQueryDetectionMode = "UseCollider"
        c.BodyPartsCollidableOnDeath = true
        print(m.HitboxPart.Size)
        h:ApplyAvatarRulesAsync(root)
        print(m:FindFirstChild("HitboxPart"), m.CollisionPart.CanTouch, torso.CanTouch,
            h:GetCanCollideOnDeath(torso, false))
        c.HitboxSize = Vector3.new(-1, 1, 1)
        print(pcall(h.ApplyAvatarRulesAsync, h, root))
        c.HitboxSize = Vector3.new(1, 1, 1)
        c.CollisionMode = "Legacy"
        print(pcall(h.ApplyAvatarRulesAsync, h, root))
        "#,
        &[
            "2, 4, 1 3, 4, 2 true false",
            "false",
            "3, 4, 2",
            "nil true false true",
            "true",
            "true",
        ],
    );
}

#[test]
fn legacy_collision_keeps_every_body_part_colliding() {
    expect_rules(
        r#"
        local m, h, torso = body()
        print(apply(h, {AvatarCollisionRules = {CollisionMode = "Legacy", TouchAndQueryDetectionMode = "UseHitbox"}}))
        print(m:FindFirstChild("CollisionPart"), m:FindFirstChild("HitboxPart"), torso.CanCollide, torso.CanTouch)
        print(h.UsesAvatarCollider, h:GetCanCollideOnDeath(torso, true))
        print(apply(h, {AvatarCollisionRules = {CollisionMode = Enum.AvatarSettingsCollisionMode.Legacy, BodyPartsCollidableOnDeath = false}}))
        print(h:GetCanCollideOnDeath(torso, true))
        "#,
        &[
            "true nil",
            "nil nil true true",
            "false true",
            "true nil",
            "false",
        ],
    );
}

#[test]
fn a_humanoid_reports_whether_a_collider_does_its_colliding() {
    expect_rules(
        r#"
        local m, h = body()
        print(h.UsesAvatarCollider, pcall(function() h.UsesAvatarCollider = true end))
        local changes = 0
        h:GetPropertyChangedSignal("UsesAvatarCollider"):Connect(function() changes += 1 end)
        h:ApplyAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {CollisionMode = "SingleCollider"}}})
        print(h.UsesAvatarCollider, m:Clone().Humanoid.UsesAvatarCollider)
        h:ApplyAvatarRulesAsync()
        print(h.UsesAvatarCollider, changes)
        "#,
        &[
            "false false The current thread cannot write 'UsesAvatarCollider' (lacking capability NotAccessible)",
            "true false",
            "false 2",
        ],
    );
}

#[test]
fn a_refused_rule_is_named_as_scripts_write_it() {
    expect_rules(
        r#"
        local _, h = body()
        local root = tree("AvatarClothingRules", {LeftShoeAccessoryOverride = -7, LimitBounds = Vector3.new(-1, 0, 0)})
        print(pcall(h.ApplyAvatarRulesAsync, h, root))
        "#,
        &["false Invalid or unsupported AvatarClothingRules.LimitBounds"],
    );
}

#[test]
fn accessory_rules_strip_sound_effects_and_emissives() {
    expect_rules(
        r#"
        local m, h, torso = body()
        local rules = Instance.new("AvatarAccessoryRules")
        print(rules.EnableSpawnEffects)
        rules.EnableSpawnEffects = false
        print(rules.EnableSpawnEffects)
        local skin = Instance.new("SurfaceAppearance")
        skin.EmissiveStrength = 3
        skin.Parent = torso
        local hat, handle = wear(h, "Fancy", Enum.AccessoryType.Front, Vector3.one)
        for _, class in {"Sound", "Script", "LocalScript", "ModuleScript", "ParticleEmitter",
            "Sparkles", "PointLight", "SpotLight", "Smoke", "Trail", "Fire", "Beam"} do
            Instance.new(class, handle)
        end
        Instance.new("Sound", torso)
        Instance.new("Fire", torso)
        local function classes(p)
            local names = {}
            for _, c in p:GetChildren() do table.insert(names, c.ClassName) end
            return table.concat(names, " ")
        end
        print(apply(h, {AvatarAccessoryRules = {EnableSound = false, EnableSpawnEffects = false}}))
        print(classes(handle), skin.EmissiveStrength)
        print(apply(h, {AvatarAccessoryRules = {EnableVFX = false, EnableEmissives = false}}))
        print(classes(handle), skin.EmissiveStrength)
        print(classes(torso))
        local late = wear(h, "Late", Enum.AccessoryType.Back, Vector3.one)
        Instance.new("Sound", late.Handle)
        print(classes(late.Handle))
        "#,
        &[
            "true",
            "false",
            "true nil",
            "Attachment Vector3Value Weld ModuleScript ParticleEmitter Sparkles PointLight SpotLight Smoke Trail Fire Beam 3",
            "true nil",
            "Attachment Vector3Value Weld ModuleScript Beam 0",
            "Attachment Attachment SurfaceAppearance Sound Fire",
            "Attachment Vector3Value Weld Sound",
        ],
    );
}

#[test]
fn accessory_limits_remove_or_shrink_rigid_accessories() {
    expect_rules(
        r#"
        local m, h, torso = body()
        local fits = wear(h, "Fits", Enum.AccessoryType.Front, Vector3.new(1, 1, 1), Vector3.new(0, 0, -0.5))
        local wide = wear(h, "Wide", Enum.AccessoryType.Front, Vector3.new(6, 1, 1), Vector3.new(0, 0, -0.5))
        local cloth, handle = wear(h, "Cloth", Enum.AccessoryType.Jacket, Vector3.new(9, 9, 9))
        local mesh = Instance.new("MeshPart")
        mesh.Name, mesh.Size, mesh.CFrame = "Handle", handle.Size, handle.CFrame
        for _, child in handle:GetChildren() do
            child.Parent = mesh
        end
        handle:Destroy()
        mesh.Parent = cloth
        Instance.new("WrapLayer", mesh)
        print(apply(h, {AvatarAccessoryRules = {LimitBounds = Vector3.new(0, 0, 0)}}))
        print(wide.Parent == m)
        print(apply(h, {AvatarAccessoryRules = {AccessoryMode = "CustomLimit", LimitBounds = Vector3.new(50, 0, 0)}}))
        print(fits.Parent == m, wide.Parent == m, cloth.Parent == m)
        print(apply(h, {AvatarAccessoryRules = {AccessoryMode = "CustomLimit"}}))
        print(fits.Parent == m, wide.Parent, cloth.Parent == m)

        local big = wear(h, "Big", Enum.AccessoryType.Front, Vector3.new(8, 2, 1), Vector3.new(0, 0, -0.5))
        local tiny = wear(h, "Tiny", Enum.AccessoryType.Front, Vector3.new(100, 1, 1), Vector3.new(0, 0, -0.5))
        local outside = wear(h, "Outside", Enum.AccessoryType.Back, Vector3.new(1, 1, 1))
        torso.BodyBackAttachment.Position = Vector3.new(0, 0, 3)
        h:AddAccessory(outside)
        outside.Handle.BodyFrontAttachment.Name = "BodyBackAttachment"
        h:AddAccessory(outside)
        print(apply(h, {AvatarAccessoryRules = {AccessoryMode = 1, LimitMethod = "Scale"}}))
        print(big.Handle.Size, big.Handle.BodyFrontAttachment.Position, big.Handle.AccessoryWeld.C0.Position)
        print(big.Handle.Position, tiny.Parent, outside.Parent, fits.Handle.Size)
        print(apply(h, {AvatarAccessoryRules = {AccessoryMode = 1, LimitMethod = "Scale"}}))
        print(big.Handle.Size)
        "#,
        &[
            "true nil",
            "true",
            "true nil",
            "true true true",
            "true nil",
            "true nil true",
            "true nil",
            "4, 1, 0.5 0, 0, -0.25 0, 0, -0.25",
            "0, 10, -0.75 nil nil 1, 1, 1",
            "true nil",
            "4, 1, 0.5",
        ],
    );
}

#[test]
fn shrinking_an_accessory_whose_weld_has_no_position_keeps_the_handle_in_the_world() {
    expect_rules(
        r#"
        local m, h = body()
        local big = wear(h, "Big", Enum.AccessoryType.Front, Vector3.new(8, 2, 1), Vector3.new(0, 0, -0.5))
        big.Handle.AccessoryWeld.C0 = CFrame.new(0/0, 0, 0)
        local x = big.Handle.AccessoryWeld.C0.X
        print(x ~= x)
        print(apply(h, {AvatarAccessoryRules = {AccessoryMode = 1, LimitMethod = "Scale"}}))
        local at = big.Handle.Position
        print(at == at, big.Handle.Size.X < 8)
        "#,
        &["false", "true nil", "true true"],
    );
}

#[test]
fn a_clothing_override_of_zero_keeps_all_and_an_asset_strips_the_rest() {
    expect_rules(
        r#"
        local function dressed(rigType)
            local m, h = body(rigType)
            for _, class in {"Shirt", "Pants", "ShirtGraphic"} do Instance.new(class, m) end
            wear(h, "Hat", Enum.AccessoryType.Hat, Vector3.one)
            wear(h, "Hair", Enum.AccessoryType.Hair, Vector3.one)
            wear(h, "Jacket", Enum.AccessoryType.Jacket, Vector3.one)
            wear(h, "Shoe", Enum.AccessoryType.LeftShoe, Vector3.one)
            return m, h
        end
        local function worn(m)
            local names = {}
            for _, c in m:GetChildren() do
                if not c:IsA("BasePart") and not c:IsA("Humanoid") then table.insert(names, c:IsA("Accessory") and c.Name or c.ClassName) end
            end
            return table.concat(names, " ")
        end
        local rules = {
            AvatarAccessoryRules = {HeadAccessoryOverride = 0, HairAccessoryOverride = -1},
            AvatarClothingRules = {ClassicShirtOverride = 0, LeftShoeAccessoryOverride = 0},
        }
        local m, h = dressed()
        print(apply(h, rules))
        print(worn(m))
        local r6, h6 = dressed(Enum.HumanoidRigType.R6)
        print(apply(h6, rules))
        print(worn(r6))
        local n, k = dressed()
        local root = tree("AvatarClothingRules", {ClassicPantsOverride = 0, ClassicTShirtOverride = 0, JacketAccessoryOverride = 0})
        k:ApplyAvatarRulesAsync(root)
        print(worn(n))
        k:ApplyAvatarRulesAsync()
        print(worn(n))
        for _, field in {"ClassicPantsOverride", "LeftShoeAccessoryOverride"} do
            local o, p = dressed()
            task.spawn(p.ApplyAvatarRulesAsync, p, tree("AvatarClothingRules", {[field] = 123}))
            print(worn(o))
        end
        "#,
        &[
            "true nil",
            "Shirt Pants ShirtGraphic Hair Jacket Shoe",
            "true nil",
            "Shirt Pants ShirtGraphic Hat Hair Jacket Shoe",
            "Shirt Pants ShirtGraphic Hat Hair Jacket Shoe",
            "Shirt Pants ShirtGraphic Hat Hair Jacket Shoe",
            "Pants Hat Hair",
            "Hat Hair",
        ],
    );
}

#[test]
fn clothing_rules_accept_current_and_pinned_property_names() {
    expect_rules(
        r#"
        local c = Instance.new("AvatarClothingRules")
        for current, pinned in {
            ClassicPantsOverride = "ClassicPantsAccessoryOverride",
            ClassicShirtOverride = "ClassicShirtsAccessoryOverride",
            ClassicTShirtOverride = "ClassicTShirtsAccessoryOverride",
            LeftShoeAccessoryOverride = "LeftShoesAccessoryOverride",
            RightShoeAccessoryOverride = "RightShoesAccessoryOverride",
        } do
            assert(c[current] == -1 and c[pinned] == -1, current)
            c[current] = 12
            assert(c[pinned] == 12, pinned)
            c[pinned] = 0
            assert(c[current] == 0, current)
            c[current] = 12
            c[current] = {}
            assert(c[current] == 0, current)
        end
        print("ok")
        "#,
        &["ok"],
    );
}

#[test]
fn invalid_rules_report_every_problem_and_change_nothing() {
    expect_rules(
        r#"
        local m, h = body()
        wear(h, "Hat", Enum.AccessoryType.Hat, Vector3.one)
        Instance.new("Shirt", m)
        print(apply(h, {
            AvatarAccessoryRules = {HeadAccessoryOverride = 0, LimitMethod = "PreviewScale",
                EnableSound = 1, LimitBounds = Vector3.new(0 / 0, 0, 0), HairAccessoryOverride = -2},
            AvatarClothingRules = {ClassicShirtOverride = 0, ClothingMode = "CustomLimit", JacketAccessoryOverride = 1.5},
        }))
        print(m:FindFirstChild("Hat") ~= nil, m:FindFirstChildOfClass("Shirt") ~= nil)
        print(apply(h, {AvatarAnimationRules = {}}))
        print(apply(h, {}))
        print(apply(h, {AvatarBodyRules = {AvatarType = "R6"}}), h.RigType)
        local root = tree("AvatarClothingRules", {ClothingMode = "CustomLimit"})
        print(pcall(h.ApplyAvatarRulesAsync, h, root))
        local nested, category = tree("AvatarAccessoryRules", {HeadAccessoryOverride = 0})
        Instance.new("Folder", category)
        print(pcall(h.ApplyAvatarRulesAsync, h, nested))
        print(m:FindFirstChild("Hat") ~= nil)
        "#,
        &[
            "false Invalid or unsupported AvatarAccessoryRules.EnableSound, Invalid or unsupported AvatarAccessoryRules.HairAccessoryOverride, Invalid or unsupported AvatarAccessoryRules.LimitBounds, Invalid or unsupported AvatarAccessoryRules.LimitMethod, Invalid or unsupported AvatarClothingRules.JacketAccessoryOverride",
            "true true",
            "false Unsupported AvatarRules category AvatarAnimationRules",
            "false Humanoid::ApplyAvatarRulesAsync(): avatarRules table 'AvatarRules' must be a table naming at least one rules category",
            "true Enum.HumanoidRigType.R15",
            "true",
            "false AvatarRules category AvatarAccessoryRules cannot have children",
            "true",
        ],
    );
}

#[test]
fn a_single_collider_silences_the_body_parts_and_a_reset_gives_each_its_own_flags() {
    expect_rules(
        r#"
        local m, h, torso = body()
        for i, name in {"Head", "LowerTorso", "LeftUpperArm", "RightFoot", "Extra"} do
            part(m, name, Vector3.one, Vector3.new(0, 10 + i, 0))
        end
        m.LeftUpperArm.CanQuery = false
        local function show(label)
            local seen = {}
            for i, name in {"HumanoidRootPart", "Head", "UpperTorso", "LowerTorso", "LeftUpperArm", "RightFoot", "Extra"} do
                local p = m[name]
                seen[i] = (p.CanCollide and "1" or "0") .. (p.CanTouch and "1" or "0") .. (p.CanQuery and "1" or "0")
            end
            print(label, table.concat(seen, " "))
        end
        apply(h, {AvatarCollisionRules = {CollisionMode = "SingleCollider", TouchAndQueryDetectionMode = "UseCollider"}})
        show("collider")
        h:ApplyAvatarRulesAsync()
        show("reset")
        apply(h, {AvatarCollisionRules = {CollisionMode = "SingleCollider", TouchAndQueryDetectionMode = "UseParts"}})
        show("parts")
        h:ApplyAvatarRulesAsync()
        show("reset again")
        "#,
        &[
            "collider 000 000 000 000 000 000 111",
            "reset 111 011 111 111 011 011 111",
            "parts 000 011 011 011 011 011 111",
            "reset again 111 011 111 111 011 011 111",
        ],
    );
}

#[test]
fn the_single_collider_stands_hip_height_under_the_root_whatever_the_parts_reach() {
    expect_rules(
        r#"
        for _, hip in {0, 2} do
            local m, h = body()
            h.HipHeight = hip
            local top = part(m, "Head", Vector3.one, Vector3.new(0, 18, 0))
            h:ApplyAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {
                CollisionMode = "SingleCollider", SingleColliderSize = Vector3.new(2, 3, 1)}}})
            print(m.CollisionPart.Position.Y - m.HumanoidRootPart.Position.Y)
            m:Destroy()
        end
        "#,
        &["0.5", "-1.5"],
    );
}

#[test]
fn a_client_character_keeps_its_accessory_handle_collidable_until_rules_apply() {
    let source = format!(
        "{RIG}{}",
        r#"
        local m = Instance.new("Model")
        local h = Instance.new("Humanoid")
        h.RigType = Enum.HumanoidRigType.R15
        h.RequiresNeck = false
        h.Parent = m
        part(m, "HumanoidRootPart", Vector3.one, Vector3.new(0, 800, 0)).Anchored = true
        local hand = part(m, "LeftHand", Vector3.one, Vector3.new(0, 802, 0))
        local hat = Instance.new("Accessory")
        local handle = part(hat, "Handle", Vector3.one, Vector3.new(0, 804, 0))
        hat.Parent = m
        m.Parent = workspace
        print(handle.CanCollide, hand.CanCollide)
        "#
    );
    for (is_client, line) in [(true, "true false"), (false, "false false")] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = is_client;
        rt.run_source("Workspace.Script", &source, None).unwrap();
        let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
        assert_eq!(out, [line]);
    }
}
