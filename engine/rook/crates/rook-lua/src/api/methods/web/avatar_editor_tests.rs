//! Isolated offline AvatarEditorService behavior tests: the local
//! AccessoryType mapping and HumanoidDescription transformations.

use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::{Clock, Queue};
use crate::runtime::world::MessageType;

fn step(rt: &Runtime) {
    rt.world_mut().scheduler.begin_frame();
    rt.resume_due(Queue::Legacy);
    rt.resume_due(Queue::Task);
    rt.drain_deferred();
}

fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
    for _ in 0..frames {
        step(rt);
    }
    rt.take_log()
        .into_iter()
        .map(|e| match e.kind {
            MessageType::Error => format!("ERR {}", e.message),
            MessageType::Warning => format!("WARN {}", e.message),
            _ => e.message,
        })
        .collect()
}

fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

#[track_caller]
fn expect(source: &str, frames: u32, lines: &[&str]) {
    let out = run(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn accessory_type_maps_accessories_and_rejects_bad_arguments() {
    expect(
        r#"
        local service = game:GetService("AvatarEditorService")
        print(service:GetAccessoryType(Enum.AvatarAssetType.HairAccessory).Name)
        print(service:GetAccessoryType(Enum.AvatarAssetType.ShirtAccessory).Name)
        print(service:GetAccessoryType(Enum.AvatarAssetType.Hat).Name)
        print(service:GetAccessoryType(Enum.AvatarAssetType.WalkAnimation).Name)
        print(pcall(function() return service:GetAccessoryType("Hair") end))
        print(pcall(function() return service:GetAccessoryType() end))
        "#,
        0,
        &[
            "Hair",
            "Shirt",
            "Hat",
            "Unknown",
            "false Unable to cast string to AvatarAssetType",
            "false Argument 1 missing or nil",
        ],
    );
}

#[test]
fn conform_rejects_missing_and_non_description_arguments() {
    expect(
        r#"
        local service = game:GetService("AvatarEditorService")
        print(pcall(function() return service:ConformToAvatarRulesAsync() end))
        print(pcall(function() return service:ConformToAvatarRulesAsync(nil) end))
        print(pcall(function() return service:ConformToAvatarRulesAsync(workspace) end))
        print(pcall(function() return service:ConformToAvatarRulesAsync("x") end))
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false Argument 1 missing or nil",
            "false Unable to cast Instance to HumanoidDescription",
            "false Unable to cast value to Object",
        ],
    );
}

#[test]
fn conform_copies_children() {
    expect(
        r#"
        local service = game:GetService("AvatarEditorService")
        local d = Instance.new("HumanoidDescription")
        local marker = Instance.new("StringValue")
        marker.Name = "Marker"
        marker.Value = "a"
        marker.Parent = d
        local c = service:ConformToAvatarRulesAsync(d)
        local copy = c:FindFirstChild("Marker")
        print(copy ~= nil, copy ~= marker, copy.Value)
        copy.Value = "b"
        print(marker.Value)
        "#,
        0,
        &["true true a", "a"],
    );
}

#[test]
fn default_clothing_is_nil_without_a_clothed_or_similar_description() {
    expect(
        r#"
        local service = game:GetService("AvatarEditorService")
        local d = Instance.new("HumanoidDescription")
        d.Shirt = 1
        print(service:CheckApplyDefaultClothingAsync(d))
        d.Shirt = 0
        for _, name in { "HeadColor", "TorsoColor", "LeftArmColor", "RightArmColor", "LeftLegColor", "RightLegColor" } do
            d[name] = Color3.new(0.5, 0.5, 0.5)
        end
        print(typeof(service:CheckApplyDefaultClothing(d)))
        print(pcall(function() return service:CheckApplyDefaultClothingAsync(workspace) end))
        "#,
        0,
        &[
            "nil",
            "Instance",
            "false Unable to cast Instance to HumanoidDescription",
        ],
    );
}

const CLOTHED: &str = r#"
local service = game:GetService("AvatarEditorService")
local d = Instance.new("HumanoidDescription")
for _, call in { service.ConformToAvatarRulesAsync, service.CheckApplyDefaultClothingAsync } do
    local c = call(service, d)
    print(c ~= d, c.Shirt, c.Pants, d.Shirt, d.Pants)
end
"#;

#[test]
fn default_clothing_depends_on_the_side() {
    expect(
        CLOTHED,
        0,
        &[
            "true 855776103 855783877 0 0",
            "true 855776103 855783877 0 0",
        ],
    );
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.Script", CLOTHED, None).unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "true 855766176 855781078 0 0",
            "true 855766176 855781078 0 0",
        ]
    );
}
