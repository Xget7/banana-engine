//! `Object` parameters given an explicit nil: Roblox casts it to the null
//! object and each method decides what that means, where only a missing
//! argument is `Argument 1 missing or nil` (measured in Studio).

use crate::tests::*;

/// A handler that hands `Debris` a nil item runs on to its next line, as
/// a server that drops an item and then tells the client does.
#[test]
fn debris_accepts_a_nil_item() {
    expect(
        r#"
        local Debris = game:GetService("Debris")
        local item
        Debris:AddItem(item, 360)
        print("after")
        print(pcall(function() Debris:AddItem(nil) end))
        print(pcall(function() Debris:AddItem() end))
        print(pcall(function() Debris:AddItem(5, 1) end))
        "#,
        2,
        &[
            "after",
            "true",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
        ],
    );
}

#[test]
fn a_tween_of_nil_plays_with_nothing_to_change() {
    expect(
        r#"
        local TweenService = game:GetService("TweenService")
        local t = TweenService:Create(nil, TweenInfo.new(0.1), {})
        print(t.ClassName, t.Instance)
        t:Play()
        print(t.PlaybackState)
        t:Cancel()
        print(t.PlaybackState)
        print(pcall(function() TweenService:Create(nil, TweenInfo.new(), { Transparency = 1 }) end))
        print(pcall(function() TweenService:Create() end))
        print(pcall(function() TweenService:Create(nil, TweenInfo.new()) end))
        "#,
        2,
        &[
            "Tween nil",
            "Enum.PlaybackState.Playing",
            "Enum.PlaybackState.Cancelled",
            "false TweenService:Create failed because Instance is null",
            "false Argument 1 missing or nil",
            "false Argument 3 missing or nil",
        ],
    );
}
