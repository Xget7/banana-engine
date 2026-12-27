use crate::tests::api::*;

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
