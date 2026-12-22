use crate::tests::*;

#[test]
fn a_tween_keeps_the_tween_info_it_was_made_with() {
    expect(
        r#"
        local info = TweenInfo.new(2, Enum.EasingStyle.Sine, Enum.EasingDirection.In, 3, true, 0.5)
        local tween = game:GetService("TweenService"):Create(Instance.new("Part"), info, { Transparency = 1 })
        print(typeof(tween.TweenInfo), tween.TweenInfo == info, tween.TweenInfo.RepeatCount)
        print(pcall(function() tween.TweenInfo = TweenInfo.new(1) end))
        print(pcall(function() tween.TweenInfo = nil end))
        print(tween.TweenInfo.Time)
        "#,
        0,
        &[
            "TweenInfo true 3",
            "false Unable to assign property TweenInfo. Property is read only",
            "false Unable to assign property TweenInfo. Property is read only",
            "2",
        ],
    );
}

#[test]
fn atmosphere_start_distance_starts_at_zero_and_never_goes_below_it() {
    expect(
        r#"
        local a = Instance.new("Atmosphere")
        print(a.StartDistance, typeof(a.StartDistance))
        local seen = 0
        a:GetPropertyChangedSignal("StartDistance"):Connect(function() seen += 1 end)
        a.StartDistance = 250.5
        print(a.StartDistance, a:Clone().StartDistance)
        a.StartDistance = -20
        print(a.StartDistance)
        a.StartDistance = 250000
        print(a.StartDistance, a.Density)
        task.wait()
        print(seen)
        "#,
        3,
        &[
            "0 number",
            "250.5 250.5",
            "0",
            "250000 0.39500001072883606",
            "3",
        ],
    );
}

#[test]
fn an_animation_player_opens_its_documented_members() {
    expect(
        r#"
        local p = Instance.new("AnimationPlayer")
        print(p.AutoPlay, p.Enabled, p.IsPlaying, p.Loop, p.Speed, p.TimePosition)
        print(typeof(p.AnimationContent), p.AnimationContent == Content.none)
        p.AutoPlay, p.Loop, p.Speed, p.Enabled = false, false, 2, false
        print(p.AutoPlay, p.Loop, p.Speed, p.Enabled)
        print(pcall(function() p.IsPlaying = true end))
        print(typeof(p.Ended), typeof(p.Stopped))
        for _, name in { "CurrentFrame", "Track" } do
            print(pcall(function() return p[name] end))
        end
        "#,
        0,
        &[
            "true true false true 1 0",
            "Content true",
            "false false 2 false",
            "false Unable to assign property IsPlaying. Property is read only",
            "RBXScriptSignal RBXScriptSignal",
            "false The current thread cannot read 'CurrentFrame' (lacking capability RobloxScript)",
            "false The current thread cannot read 'Track' (lacking capability RobloxScript)",
        ],
    );
}

#[test]
fn an_animation_player_without_an_animation_plays_nothing() {
    expect(
        r#"
        local p = Instance.new("AnimationPlayer")
        p.Ended:Connect(function() print("ended") end)
        p.Stopped:Connect(function() print("stopped") end)
        p.Parent = workspace
        p:Play()
        print(p.IsPlaying, p.TimePosition)
        p:Pause()
        p:Stop()
        task.wait(0.2)
        print(p.IsPlaying, p.TimePosition)
        "#,
        20,
        &["false 0", "false 0"],
    );
}

#[test]
fn animation_player_parameters_are_overrides_of_one_player() {
    expect(
        r#"
        local p, other = Instance.new("AnimationPlayer"), Instance.new("AnimationPlayer")
        print(p:GetParameter("Clip"))
        p:SetParameter("Clip", "Walk")
        p:SetParameter("Weight", 0.5)
        print(p:GetParameter("Clip"), p:GetParameter("Weight"), other:GetParameter("Clip"))
        p:SetParameter("Clip", nil)
        print(p:GetParameter("Clip"), p:GetParameter("Weight"))
        print(pcall(function() p:GetParameter() end))
        print(pcall(function() p:SetParameter() end))
        "#,
        0,
        &[
            "nil",
            "Walk 0.5 nil",
            "nil 0.5",
            "false Argument 1 missing or nil",
            "false Argument 1 missing or nil",
        ],
    );
}

#[test]
fn a_text_chat_command_has_a_match_mode_and_a_delivery_choice() {
    expect(
        r#"
        local c = Instance.new("TextChatCommand")
        print(c.MatchMode, c.DeliverMessage)
        c.MatchMode = Enum.TextChatCommandMatchMode.WholeWord
        c.DeliverMessage = true
        print(c.MatchMode, c.DeliverMessage, c:Clone().MatchMode)
        for _, item in Enum.TextChatCommandMatchMode:GetEnumItems() do print(item.Name, item.Value) end
        "#,
        0,
        &[
            "Enum.TextChatCommandMatchMode.StartsWith false",
            "Enum.TextChatCommandMatchMode.WholeWord true Enum.TextChatCommandMatchMode.WholeWord",
            "StartsWith 0",
            "Exact 1",
            "WholeWord 2",
        ],
    );
}
