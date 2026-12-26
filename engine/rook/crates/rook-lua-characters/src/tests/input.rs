use crate::Clock;
use crate::tests::*;
use rook_dom::Dom;
use rook_types::Value;

#[test]
fn a_jump_request_is_the_local_humanoid_being_told_to_jump() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        w.is_client = true;
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        w.dom
            .set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
            .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r##"
        local function humanoid()
            local model = Instance.new("Model")
            local humanoid = Instance.new("Humanoid")
            humanoid.Parent = model
            model.Parent = workspace
            return model, humanoid
        end
        local mine, me = humanoid()
        local _, other = humanoid()
        game:GetService("Players").LocalPlayer.Character = mine
        local requests = 0
        game:GetService("UserInputService").JumpRequest:Connect(function(...)
            requests += 1
            print("request", requests, select("#", ...))
        end)
        other.Jump = true
        me.Jump = false
        me.Jump = true
        me.Jump = true
        me.Jump = false
        me.Jump = true
        "##,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 1), ["request 1 0", "request 2 0"]);
}
