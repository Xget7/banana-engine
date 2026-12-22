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
fn haptic_effect_offline_lifecycle() {
    expect(
        r#"
        local effect = Instance.new("HapticEffect", workspace)
        effect.Type = Enum.HapticEffectType.Custom
        local ended = 0
        effect.Ended:Connect(function() ended += 1 end)
        effect:SetWaveformKeys({FloatCurveKey.new(0, 0), FloatCurveKey.new(400, 1)})

        effect:Play()
        task.wait(0.2)
        print("early", ended)
        task.wait(0.3)
        print("late", ended)

        effect:Play()
        task.wait(0.1)
        effect:Play()
        task.wait(0.35)
        print("restart early", ended)
        task.wait(0.1)
        print("restart late", ended)

        effect:Play()
        effect:Stop()
        task.wait(0.5)
        print("stopped", ended)

        effect.Looped = true
        effect:Play()
        task.wait(0.5)
        print("looped", ended)
        effect:Stop()
        effect.Looped = false

        local destroyed = Instance.new("HapticEffect", workspace)
        destroyed.Type = Enum.HapticEffectType.Custom
        destroyed:SetWaveformKeys({FloatCurveKey.new(0, 0), FloatCurveKey.new(200, 1)})
        destroyed.Ended:Connect(function() ended += 1 end)
        destroyed:Play()
        destroyed:Destroy()
        task.wait(0.3)
        print("destroyed", ended)

        effect.Type = Enum.HapticEffectType.GameplayCollision
        effect:Play()
        task.wait(0.2)
        print("built-in", ended)
        effect:Stop()
        "#,
        170,
        &[
            "early 0",
            "late 1",
            "restart early 1",
            "restart late 2",
            "stopped 2",
            "looped 2",
            "destroyed 2",
            "built-in 2",
        ],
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
