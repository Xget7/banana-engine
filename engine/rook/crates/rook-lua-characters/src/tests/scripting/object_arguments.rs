//! `Object` parameters given an explicit nil: Roblox casts it to the null
//! object and each method decides what that means, where only a missing
//! argument is `Argument 1 missing or nil` (measured in Studio).

use crate::tests::*;

#[test]
fn null_objects_follow_each_method() {
    expect(
        r#"
        local function try(f) local ok, e = pcall(f) print(ok, e) end
        local cs = game:GetService("CollectionService")
        local ps = game:GetService("PhysicsService")
        local part = Instance.new("Part")
        local folder = Instance.new("Folder")
        print(workspace:IsDescendantOf(nil), workspace:IsAncestorOf(nil))
        try(function() workspace:IsDescendantOf() end)
        try(function() cs:AddTag(nil, "x") end)
        try(function() cs:RemoveTag(nil, "x") end)
        try(function() return cs:HasTag(nil, "x") end)
        print(#cs:GetTags(nil))
        try(function() cs:AddTag(nil) end)
        try(function() cs:HasTag() end)
        try(function() ps:SetPartCollisionGroup(nil, "Default") end)
        try(function() ps:SetPartCollisionGroup(folder, "Default") end)
        try(function() ps:CollisionGroupContainsPart("Default", nil) end)
        try(function() part:CanCollideWith(nil) end)
        try(function() workspace:GetPartsInPart(nil) end)
        local hum = Instance.new("Humanoid", Instance.new("Model"))
        try(function() hum:EquipTool(nil) end)
        try(function() return Instance.new("AudioEmitter"):GetAudibilityFor(nil) end)
        local ss = game:GetService("SoundService")
        try(function() ss:SetListener(Enum.ListenerType.ObjectPosition, nil) end)
        try(function() ss:SetListener(Enum.ListenerType.ObjectPosition) end)
        "#,
        2,
        &[
            "true false",
            "false Argument 1 missing or nil",
            "true nil",
            "true nil",
            "true false",
            "0",
            "false Argument 2 missing or nil",
            "false Argument 1 missing or nil",
            "false Parameter 1 must be BasePart in SetPartCollisionGroup.",
            "false Parameter 1 must be BasePart in SetPartCollisionGroup.",
            "false Parameter 2 must be BasePart in CollisionGroupContainsPart.",
            "false CanCollideWith expects a BasePart argument.",
            "false Part parameter must be BasePart",
            "true nil",
            "true 0",
            "false SoundService:SetListener value given is not a valid instance",
            "false SoundService:SetListener called with an incorrect argument.",
        ],
    );
}
