use crate::tests::*;

#[test]
fn method_arguments_convert_as_the_reflection_layer_does() {
    expect(
        r#"
        local filter = Instance.new("AudioFilter")
        print(filter:GetGainAt(true) == filter:GetGainAt(1), filter:GetGainAt(false) == filter:GetGainAt(0))
        print(pcall(function() Instance.new("ParticleEmitter"):Emit(true) end))
        print(pcall(function() return #Instance.new("AudioPlayer"):GetConnectedWires({}) end))
        print(pcall(function() Instance.new("WireframeHandleAdornment"):AddText(Vector3.zero, true) end))
        local description = Instance.new("HumanoidDescription")
        print(pcall(function() return #description:GetAccessories(1) end))
        print(pcall(function() return #description:GetAccessories("true") end))
        print(pcall(function() return #description:GetAccessories("x") end))
        print(pcall(function() game:GetService("TextService"):GetFamilyInfoAsync(5) end))
        "#,
        0,
        &[
            "true true",
            "true",
            "true 0",
            "true",
            "true 0",
            "true 0",
            "false Unable to cast string to bool",
            "false Unable to cast double to ContentId",
        ],
    );
}

#[test]
fn string_arguments_take_every_kind_as_text() {
    expect(
        r#"
        local kinds = {
            true, {}, { 1 }, { a = 1 }, function() end, coroutine.create(function() end),
            buffer.create(1), Vector3.new(1, 2, 3), CFrame.new(1, 2, 3), Color3.new(1, 0, 0),
            Instance.new("Folder"), Enum.Material.Wood,
        }
        for _, value in kinds do
            local curve = Instance.new("MarkerCurve")
            curve:InsertMarkerAtTime(1, value)
            print(curve:GetMarkerAtIndex(1).Value)
        end
        "#,
        0,
        &[
            "true",
            "{}",
            "{}",
            "{}",
            "function",
            "nil",
            "buffer { Size = 1 }",
            "1, 2, 3",
            "1, 2, 3, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "1, 0, 0",
            "Instance",
            "Wood",
        ],
    );
}

#[test]
fn conversions_studio_accepts_run() {
    expect(
        r#"
        local thread = coroutine.create(print)
        print(pcall(function() Instance.new("UIDragDetector"):SetDragStyleFunction(thread) end))
        print(#Instance.new("HumanoidDescription"):GetAccessories("True"))
        print(game:GetService("Players"):GetPlayerByUserId(true))
        print(pcall(function() Instance.new("WrapDeformer"):SetCageMeshContent(5, CFrame.identity) end))
        print(Color3.new():Lerp(Color3.new(1, 1, 1), true))
        "#,
        0,
        &["true", "0", "nil", "true", "1, 1, 1"],
    );
}

#[test]
fn a_bare_userdata_is_null_to_the_casts_written_outside_the_argument_reader() {
    expect(
        r#"
        local tweens = game:GetService("TweenService")
        print(select(2, pcall(tweens.GetValue, tweens, newproxy(), Enum.EasingStyle.Linear, Enum.EasingDirection.In)))
        local camera = workspace.CurrentCamera or Instance.new("Camera")
        print(select(2, pcall(camera.GetPartsObscuringTarget, camera, newproxy(), {})))
        local frame = Instance.new("Frame")
        print(select(2, pcall(frame.TweenPosition, frame, newproxy())))
        "#,
        0,
        &[
            "Unable to cast null to float",
            "Unable to cast null to Array",
            "Unable to cast null to UDim2",
        ],
    );
}
