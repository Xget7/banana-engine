use crate::tests::*;

const FIND: &str = r#"
local function find(node, name)
    for _, child in node.Children or {} do
        if child.Name == name then return child end
    end
end
"#;

#[test]
fn scene_analysis_animation_memory_dedupes_clips_and_lists_owners() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        r#"
        local animator = Instance.new("Animator")
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = workspace
        animator.Parent = humanoid
        local animation = Instance.new("Animation")
        animation.AnimationId = "rbxassetid://42"
        animator:LoadAnimation(animation)
        animator:LoadAnimation(animation)
        animation.AnimationId = game:GetService("KeyframeSequenceProvider")
            :RegisterKeyframeSequence(Instance.new("KeyframeSequence"))
        animator:LoadAnimation(animation)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(rt.take_animation_requests(), [42]);
    let clip = crate::read_animation(
        br#"<roblox version="4"><Item class="KeyframeSequence"><Properties/></Item></roblox>"#,
    );
    rt.deliver_animation(42, clip.as_deref());
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        {FIND}
        local result = service:GetAnimationMemoryAsync()
        print(result.Name, result.Size > 0, #result.Children)
        local clip = find(result, "rbxassetid://42")
        print(clip.AssetId == clip.Name, clip.Size == result.Size, #clip.Owners)
        print(clip.Owners[1].ClassName, clip.Owners[1].Name)

        workspace.Humanoid.Parent = nil
        local after = service:GetAnimationMemoryAsync()
        print(after.Size == result.Size, #after.Children, find(after, "rbxassetid://42") == nil)
        local group = find(after, "Not In DataModel")
        print(group.Size == after.Size, group.Children[1].Owners[1].Name)
        "#
    );
    rt.run_source("Workspace.Script", &source, None).unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "AnimationMemory true 1",
            "true true 1",
            "Animator Workspace.Humanoid.Animator",
            "true 1 true",
            "true Animator",
        ]
    );
}

#[test]
fn scene_analysis_lists_a_registered_clip_only_while_a_track_of_it_runs() {
    let source = format!(
        r#"
        {FIND}
        local service = game:GetService("SceneAnalysisService")
        local model = Instance.new("Model")
        model.Name = "Animated"
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = model
        local animator = Instance.new("Animator")
        animator.Parent = humanoid
        model.Parent = workspace
        local sequence = Instance.new("KeyframeSequence")
        for _, time in {{ 0, 1 }} do
            local key = Instance.new("Keyframe")
            key.Time = time
            local pose = Instance.new("Pose")
            pose.Name = "UpperTorso"
            pose.Parent = key
            key.Parent = sequence
        end
        local id = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
        local function show(label)
            local entry = find(service:GetAnimationMemoryAsync(), id)
            print(label, entry and #entry.Owners, entry and entry.Owners[1].Name)
        end
        local function frames(count)
            for _ = 1, count do
                game:GetService("RunService").Heartbeat:Wait()
            end
        end
        show("registered")
        local animation = Instance.new("Animation")
        animation.AnimationId = id
        local track = animator:LoadAnimation(animation)
        show("loaded")
        frames(5)
        show("ready")
        track:Play()
        show("playing")
        frames(5)
        show("later")
        track:Stop(0)
        show("stopped")
        frames(5)
        show("rested")
        "#
    );
    expect(
        &source,
        30,
        &[
            "registered nil nil",
            "loaded nil nil",
            "ready nil nil",
            "playing 1 Workspace.Animated.Humanoid.Animator",
            "later 1 Workspace.Animated.Humanoid.Animator",
            "stopped 1 Workspace.Animated.Humanoid.Animator",
            "rested nil nil",
        ],
    );
}
