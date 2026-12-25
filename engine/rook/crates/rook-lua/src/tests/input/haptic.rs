//! HapticEffect's waveform storage and offline playback lifecycle,
//! against creator-docs HapticEffect and FloatCurveKey
//! (docs/behavior/input/input-actions.md).

use crate::tests::*;

#[test]
fn haptic_effect_waveforms_and_permissions() {
    expect(
        r#"
        local effect = Instance.new("HapticEffect")
        effect.Name = "Haptic"
        effect.Parent = workspace
        print("defaults", effect.Type, effect.Looped)
        local function report(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        report("waveform-data-read", function() return effect.WaveformData end)
        report("waveform-data-write", function() effect.WaveformData = "x" end)

        effect.Type = Enum.HapticEffectType.Custom
        print("empty", #effect:GetWaveformKeys())
        effect:SetWaveformKeys({
            FloatCurveKey.new(300, 0.8),
            FloatCurveKey.new(100, 0.2, Enum.KeyInterpolationMode.Linear),
            FloatCurveKey.new(100, 0.1),
        })
        local keys = effect:GetWaveformKeys()
        print("keys", #keys)
        for i, key in keys do print(i, key.Time, key.Value, key.Interpolation) end
        keys[1] = FloatCurveKey.new(0, 1)
        local again = effect:GetWaveformKeys()
        print("copy", again[1].Time, again[1].Value)

        effect.Type = Enum.HapticEffectType.GameplayCollision
        report("not-custom", function() return effect:GetWaveformKeys() end)
        report("set-nil", function() effect:SetWaveformKeys(nil) end)
        report("set-number", function() effect:SetWaveformKeys(5) end)
        report("set-entry", function() effect:SetWaveformKeys({1}) end)
        report("set-mixed", function() effect:SetWaveformKeys({
            FloatCurveKey.new(0, 0), "x"}) end)
        report("set-empty", function() effect:SetWaveformKeys({}) end)
        report("set-valid", function() effect:SetWaveformKeys({FloatCurveKey.new(0, 0)}) end)
        effect.Type = Enum.HapticEffectType.Custom
        report("custom-entry", function() effect:SetWaveformKeys({1}) end)
        print("kept", #effect:GetWaveformKeys())
        report("part-play", function() Instance.new("Part"):Play() end)
        "#,
        2,
        &[
            "defaults Enum.HapticEffectType.UIClick false",
            "waveform-data-read false WaveformData is not a valid member of HapticEffect \"Workspace.Haptic\"",
            "waveform-data-write false WaveformData is not a valid member of HapticEffect \"Workspace.Haptic\"",
            "empty 0",
            "keys 3",
            "1 100 0.2 Enum.KeyInterpolationMode.Linear",
            "2 100 0.1 Enum.KeyInterpolationMode.Cubic",
            "3 300 0.8 Enum.KeyInterpolationMode.Cubic",
            "copy 100 0.2",
            "not-custom false HapticEffect.Type is not Custom",
            "set-nil false Argument 1 missing or nil",
            "set-number false Unable to cast double to Array",
            "set-entry false Cannot modify non-custom haptic effect!",
            "set-mixed false Cannot modify non-custom haptic effect!",
            "set-empty false Cannot modify non-custom haptic effect!",
            "set-valid false Cannot modify non-custom haptic effect!",
            "custom-entry false Unable to cast value to FloatCurveKey",
            "kept 3",
            "part-play false Play is not a valid member of Part \"Part\"",
        ],
    );
}

#[test]
fn a_haptic_playback_never_ends_without_haptic_hardware() {
    expect(
        r#"
        local effect = Instance.new("HapticEffect", workspace)
        effect.Type = Enum.HapticEffectType.Custom
        local ended = 0
        effect.Ended:Connect(function() ended += 1 end)
        for _, length in { 0.3, 400 } do
            effect:SetWaveformKeys({FloatCurveKey.new(0, 0), FloatCurveKey.new(length, 1)})
            effect:Play()
            task.wait(0.6)
            print(length, ended)
            effect:Stop()
        end
        "#,
        90,
        &["0.3 0", "400 0"],
    );
}

#[test]
fn haptic_service_returns_the_values_a_script_set() {
    expect(
        r#"
        local service = game:GetService("HapticService")
        local pad, large = Enum.UserInputType.Gamepad1, Enum.VibrationMotor.Large
        local function motor(label)
            local values = table.pack(service:GetMotor(pad, large))
            print(label, values.n, typeof(values[1]), values[1])
        end
        motor("before")
        print("no value", pcall(function() return service:SetMotor(pad, large) end))
        motor("after no value")
        print("zero", pcall(function() return service:SetMotor(pad, large, 0) end))
        motor("after zero")
        print("string", pcall(function() return service:SetMotor(pad, large, "strong") end))
        motor("after string")
        "#,
        0,
        &[
            "before 0 nil nil",
            "no value true",
            "after no value 0 nil nil",
            "zero true",
            "after zero 1 number 0",
            "string true",
            "after string 1 string strong",
        ],
    );
}
