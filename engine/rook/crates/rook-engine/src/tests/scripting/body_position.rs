use crate::tests::*;

#[test]
fn a_body_position_reports_reaching_its_target_once_per_position() {
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(
        &s,
        "ServerScriptService",
        "Script",
        r##"
        local part = Instance.new("Part")
        part.Size = Vector3.one * 2
        part.Position = Vector3.new(0, 600, 0)
        local hold = Instance.new("BodyPosition")
        hold.P = 10000
        hold.D = 1250
        hold.MaxForce = Vector3.one * 1e6
        hold.Position = part.Position + Vector3.new(0, 0, 10)
        hold.Parent = part
        part.Parent = workspace
        local reached, near = 0, math.huge
        hold.ReachedTarget:Connect(function(...)
            reached += 1
            near = (part.Position - hold.Position).Magnitude
            assert(select("#", ...) == 0)
        end)
        task.wait(0.05)
        print("on the way", reached)
        task.wait(3)
        print("arrived", reached, near <= 0.1)
        part.Position += Vector3.new(0, 0, -5)
        task.wait(3)
        print("knocked away", reached)
        hold.Position += Vector3.new(0, 0, 5)
        task.wait(3)
        print("new position", reached)
        hold.Parent = nil
        task.wait(0.1)
        hold.Parent = part
        task.wait(1)
        print("same position", reached)
        hold.Position += Vector3.new(0, 0, 0.01)
        task.wait(1)
        print("nudged", reached)
        "##,
    );
    s.start();
    s.run_for(12.0);
    assert_eq!(
        lines(&s),
        [
            "on the way 0",
            "arrived 1 true",
            "knocked away 1",
            "new position 2",
            "same position 2",
            "nudged 3",
        ]
    );
}
