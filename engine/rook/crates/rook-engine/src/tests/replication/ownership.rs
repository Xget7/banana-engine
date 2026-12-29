//! Network ownership a server script sets: the owner's client simulates
//! the assembly, forces only it applies included, and the server takes
//! where it puts it.

use crate::tests::*;

const SETUP: &str = r#"
    local floor = Instance.new("Part")
    floor.Name = "Floor"
    floor.Anchored = true
    floor.Size = Vector3.new(200, 1, 200)
    floor.Position = Vector3.new(0, -0.5, 0)
    floor.Parent = workspace
    local crate = Instance.new("Part")
    crate.Name = "Crate"
    crate.Size = Vector3.new(2, 2, 2)
    crate.Position = Vector3.new(34, 1, 20)
    crate.Parent = workspace
"#;

fn crate_of(dm: &DataModel) -> InstanceId {
    let w = dm.runtime.world();
    let ws = w.dom.find_service("Workspace").unwrap();
    w.dom.find_first_child(ws, "Crate", false).unwrap()
}

/// A client drags a crate with a BodyPosition of its own, as games'
/// draggers do once the server makes it the crate's owner.
const DRAG: &str = r#"
    local mover = Instance.new("BodyPosition")
    mover.P = 25000
    mover.D = 1500
    mover.MaxForce = Vector3.new(math.huge, math.huge, math.huge)
    mover.Position = Vector3.new(30, 6, 20)
    mover.Parent = workspace.Crate
"#;

#[test]
fn the_owner_simulates_what_it_was_given() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local crate = workspace.Crate
            print(crate:GetNetworkOwner(), crate:GetNetworkOwnershipAuto())
            crate:SetNetworkOwner(game.Players.A)
            print(crate:GetNetworkOwner(), crate:GetNetworkOwnershipAuto())
            "#,
        )
        .unwrap();
    assert_eq!(lines(s.server()), ["nil true", "A false"]);
    s.run_for(0.2);
    s.client(0).unwrap().run_extra_script(DRAG).unwrap();
    s.run_for(2.0);
    let held = position(s.server(), crate_of(s.server()));
    assert!(
        held.distance(glam::Vec3::new(30.0, 6.0, 20.0)) < 0.5,
        "the server sees the client's drag: {held}"
    );

    // Back to automatic: the server simulates it, without the client's
    // mover, and it falls.
    s.server()
        .run_extra_script("workspace.Crate:SetNetworkOwnershipAuto()")
        .unwrap();
    s.run_for(1.5);
    let dropped = position(s.server(), crate_of(s.server()));
    assert!(dropped.y < 1.5, "the server lets it fall: {dropped}");
    let client = s.client(0).unwrap();
    let seen = position(client, crate_of(client));
    assert!(
        seen.distance(dropped) < 0.5,
        "the client follows the server again: {seen} vs {dropped}"
    );
}

#[test]
fn a_resting_owned_part_is_read_no_more_until_it_moves() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.server()
        .run_extra_script("workspace.Crate:SetNetworkOwner(game.Players.A)")
        .unwrap();
    s.run_for(4.0);
    let read = s.client_host_mut(0).owned_poses().1.len();
    assert_eq!(read, 0, "a resting assembly was read again");
    s.client(0)
        .unwrap()
        .run_extra_script("workspace.Crate.CFrame = CFrame.new(20, 1, 30)")
        .unwrap();
    s.run_for(0.5);
    let at = position(s.server(), crate_of(s.server()));
    assert!(at.distance(glam::Vec3::new(20.0, 1.0, 30.0)) < 0.1, "{at}");
}

#[test]
fn owners_are_worked_out_again_only_when_something_changes() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    let surveys = |s: &Session| s.server().runtime().world().owner_surveys();
    s.server()
        .run_extra_script("workspace.Crate:SetNetworkOwner(game.Players.A)")
        .unwrap();
    s.run_for(4.0);
    let before = surveys(&s);
    s.run_for(1.0);
    assert_eq!(surveys(&s), before, "nothing changed");
    s.server()
        .run_extra_script("workspace.Crate.Anchored = true")
        .unwrap();
    s.run_for(0.2);
    assert!(surveys(&s) > before);
}

#[test]
fn loose_parts_are_grouped_again_only_when_something_changes() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    let grouped = |s: &Session| s.server().runtime().world().physics.nearby_regroupings();
    s.run_for(2.0);
    let before = grouped(&s);
    s.server()
        .run_extra_script("workspace.Crate.Position += Vector3.new(1, 0, 0)")
        .unwrap();
    s.run_for(1.0);
    assert_eq!(grouped(&s), before, "a move regrouped the parts");
    s.server()
        .run_extra_script("workspace.Crate.Anchored = true")
        .unwrap();
    s.run_for(0.2);
    assert!(grouped(&s) > before);
}

#[test]
fn a_loose_part_by_a_character_is_its_players_to_simulate() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local root = game.Players.A.Character.HumanoidRootPart
            workspace.Crate.Position = Vector3.new(root.Position.X + 8, 1, root.Position.Z)
            "#,
        )
        .unwrap();
    s.run_for(0.2);
    s.server()
        .run_extra_script(
            "print(workspace.Crate:GetNetworkOwner(), workspace.Crate:GetNetworkOwnershipAuto())",
        )
        .unwrap();
    s.client(0)
        .unwrap()
        .run_extra_script(&DRAG.replace(
            "Vector3.new(30, 6, 20)",
            "game.Players.LocalPlayer.Character.HumanoidRootPart.Position + Vector3.new(0, 4, 8)",
        ))
        .unwrap();
    s.run_for(2.0);
    let held = position(s.server(), crate_of(s.server()));
    assert!(held.y > 4.0, "the server sees the client's drag: {held}");
    s.server()
        .run_extra_script(
            "workspace.Crate.CFrame = CFrame.new(5, 1, 5) print(workspace.Crate:GetNetworkOwner())",
        )
        .unwrap();
    assert_eq!(lines(s.server()), ["A true", "nil"]);
}

#[test]
fn an_npc_by_a_character_goes_to_its_player_and_lands_there() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local players = game:GetService("Players")
            local at = players.A.Character.HumanoidRootPart.Position
            local function add(offset)
                local rig = players:CreateHumanoidModelFromDescription(
                    Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
                rig:PivotTo(CFrame.new(at + offset))
                rig.Parent = workspace
                return rig
            end
            local standing, falling = add(Vector3.new(8, 0, 0)), add(Vector3.new(-8, 12, 0))
            local states = {}
            falling.Humanoid.StateChanged:Connect(function(_, state)
                table.insert(states, state.Name)
            end)
            task.wait(0.3)
            print(falling.HumanoidRootPart:GetNetworkOwner())
            task.wait(1.2)
            print(standing.HumanoidRootPart:GetNetworkOwner(), table.concat(states, " "))
            "#,
        )
        .unwrap();
    s.run_for(2.0);
    assert_eq!(
        lines(s.server()),
        ["A", "A Running Freefall Landed Running"]
    );
}

/// Nobody's mover but the owner's moves an assembly: a client's own
/// BodyPosition on a part the server simulates does nothing anywhere.
#[test]
fn a_client_cant_move_what_it_doesnt_own() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.client(0).unwrap().run_extra_script(DRAG).unwrap();
    s.run_for(1.0);
    let at = position(s.server(), crate_of(s.server()));
    assert!(at.distance(glam::Vec3::new(34.0, 1.0, 20.0)) < 0.1, "{at}");
}

/// The ownership API's answers and errors (measured in Studio 0.747).
#[test]
fn the_ownership_api_answers_as_studio_does() {
    let s = session_with(SETUP, &["A"], 0.5, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local function try(f) print(pcall(f)) end
            local crate, floor = workspace.Crate, workspace.Floor
            crate:SetNetworkOwner(workspace)
            print(crate:GetNetworkOwner(), crate:GetNetworkOwnershipAuto())
            crate:SetNetworkOwner()
            print(crate:GetNetworkOwner(), crate:GetNetworkOwnershipAuto())
            try(function() crate:SetNetworkOwner(5) end)
            try(function() floor:SetNetworkOwner(nil) end)
            try(function() return floor:GetNetworkOwner() end)
            print(floor:CanSetNetworkOwnership())
            print(crate:CanSetNetworkOwnership())
            local loose = Instance.new("Part")
            try(function() loose:SetNetworkOwner(nil) end)
            local root = game.Players.A.Character.HumanoidRootPart
            print(root:GetNetworkOwner(), root:GetNetworkOwnershipAuto())
            root:SetNetworkOwner(nil)
            print(root:GetNetworkOwner(), root:GetNetworkOwnershipAuto())
            root:SetNetworkOwnershipAuto()
            print(root:GetNetworkOwner(), root:GetNetworkOwnershipAuto())
            "#,
        )
        .unwrap();
    let anchored = "Network Ownership API cannot be called on Anchored parts or parts welded to Anchored parts.";
    assert_eq!(
        lines(s.server()),
        [
            "nil false".to_owned(),
            "nil false".to_owned(),
            "false Unable to cast value to Object".to_owned(),
            format!("false {anchored}"),
            format!("false {anchored}"),
            format!("false {anchored}"),
            "true".to_owned(),
            "false Can only call Network Ownership API on a part that is descendent of Workspace"
                .to_owned(),
            "A true".to_owned(),
            "nil false".to_owned(),
            "A true".to_owned(),
        ]
    );
    s.client(0)
        .unwrap()
        .run_extra_script(
            "print(pcall(function() return workspace.Crate:GetNetworkOwner() end))
            print(workspace.Crate:CanSetNetworkOwnership())",
        )
        .unwrap();
    let only = "Network Ownership API can only be called from the Server.";
    assert_eq!(
        lines(s.client(0).unwrap()),
        [format!("false {only}"), format!("false {only}")]
    );
}

/// A crate with parts joined to it every way that was measured, each
/// named for its joint.
const MECHANISM: &str = r#"
    local base = Vector3.new(0, 800, 0)
    parts = {}
    function add(name, x, anchored)
        local p = Instance.new("Part")
        p.Name = name
        p.Size = Vector3.new(2, 2, 2)
        p.Position = base + Vector3.new(x, 0, 0)
        p.Anchored = anchored or false
        p.Parent = workspace
        table.insert(parts, p)
        return p
    end
    function constraint(class, a, b)
        local c = Instance.new(class)
        local x, y = Instance.new("Attachment"), Instance.new("Attachment")
        x.Parent, y.Parent = a, b
        c.Attachment0, c.Attachment1 = x, y
        c.Parent = a
        return c
    end
    function joint(class, a, b)
        local j = Instance.new(class)
        j.Part0, j.Part1 = a, b
        j.Parent = a
        return j
    end
    function report(label)
        local line = { label }
        for _, p in parts do
            local ok, auto = pcall(p.GetNetworkOwnershipAuto, p)
            table.insert(line, p.Name .. "=" .. (ok and (auto and "auto" or "SET") or "err"))
        end
        print(table.concat(line, " "))
    end
    A = add("A", 0)
    joint("Weld", A, add("Welded", 4))
    hinged = add("Hinged", 8)
    hinge = constraint("HingeConstraint", A, hinged)
    constraint("HingeConstraint", hinged, add("HingedToHinged", 12))
    constraint("SpringConstraint", A, add("Sprung", 16))
    constraint("RopeConstraint", A, add("Roped", 20))
    joint("Rotate", A, add("Rotate", 24))
    joint("Motor", A, add("Motor", 28))
    local free = Instance.new("NoCollisionConstraint")
    free.Part0, free.Part1 = A, add("NoCollision", 36)
    free.Parent = A
    local ground = add("Anchored", 40, true)
    constraint("HingeConstraint", A, ground)
    constraint("HingeConstraint", ground, add("PastAnchored", 44))
    add("Lone", 48)
"#;

/// An owner set on one assembly is set on every assembly of its
/// mechanism, and so is automatic ownership; a constraint added puts the
/// mechanism back to automatic and one removed doesn't (measured on
/// Roblox's servers, docs/behavior/physics/ownership.md).
#[test]
fn an_owner_is_set_for_the_whole_mechanism() {
    let s = session_with(SETUP, &[], 0.2, &Options::default());
    let script = format!(
        r#"{MECHANISM}
        report("before")
        A:SetNetworkOwner(nil)
        report("set")
        hinged:SetNetworkOwnershipAuto()
        report("auto")
        A:SetNetworkOwner(nil)
        local late = add("Later", 52)
        local lateHinge = constraint("HingeConstraint", A, late)
        report("joined")
        A:SetNetworkOwner(nil)
        lateHinge:Destroy()
        hinge:Destroy()
        report("parted")
        "#
    );
    s.server().run_extra_script(&script).unwrap();
    let all = |state: &str, rest: &str| {
        let reached = [
            "A",
            "Welded",
            "Hinged",
            "HingedToHinged",
            "Sprung",
            "Roped",
            "Rotate",
            "Motor",
        ]
        .map(|n| format!("{n}={state}"))
        .join(" ");
        format!("{reached} NoCollision=auto Anchored=err PastAnchored=auto Lone=auto{rest}")
    };
    assert_eq!(
        lines(s.server()),
        [
            format!("before {}", all("auto", "")),
            format!("set {}", all("SET", "")),
            format!("auto {}", all("auto", "")),
            format!("joined {}", all("auto", " Later=auto")),
            format!("parted {}", all("SET", " Later=SET")),
        ]
    );
}

#[test]
fn a_new_tie_keeps_only_a_setting_both_sides_share() {
    let s = session_with(SETUP, &["A", "B"], 0.2, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local Players = game:GetService("Players")
            local who = { A = Players.A, B = Players.B }
            local function part(x)
                local p = Instance.new("Part")
                p.Size, p.Position = Vector3.new(2, 2, 2), Vector3.new(x, 1, -20)
                p.Parent = workspace
                return p
            end
            local function socket(a, b)
                local c = Instance.new("BallSocketConstraint")
                c.Attachment0 = Instance.new("Attachment", a)
                c.Attachment1 = Instance.new("Attachment", b)
                c.Parent = a
                return c
            end
            local function set(p, side)
                if side ~= "unset" then
                    p:SetNetworkOwner(who[side])
                end
            end
            local function read(p)
                return tostring(p:GetNetworkOwner()) .. (p:GetNetworkOwnershipAuto() and "*" or "")
            end
            local cases = {
                { "A", "A" }, { "server", "server" }, { "A", "server" },
                { "A", "unset" }, { "unset", "A" }, { "server", "unset" }, { "A", "B" },
            }
            for i, case in cases do
                local a, b = part(i * 8), part(i * 8 + 4)
                set(a, case[1])
                set(b, case[2])
                local c = socket(a, b)
                local made = read(a) .. " " .. read(b)
                c.Enabled = false
                c.Enabled = true
                local again = read(a) .. " " .. read(b)
                socket(a, part(-i * 8))
                print(made, again, read(a) .. " " .. read(b))
            end
            "#,
        )
        .unwrap();
    let kept = |who: &str| format!("{who} {who} {who} {who} nil* nil*");
    let reset = "nil* nil* nil* nil* nil* nil*".to_owned();
    assert_eq!(
        lines(s.server()),
        [
            kept("A"),
            kept("nil"),
            reset.clone(),
            reset.clone(),
            reset.clone(),
            reset.clone(),
            reset,
        ]
    );
}

#[test]
fn separated_parts_and_aligned_ones_keep_their_own_setting() {
    let s = session_with(SETUP, &["A", "B"], 0.2, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local Players = game:GetService("Players")
            local who = { A = Players.A, B = Players.B }
            local x = 0
            local function parts()
                local out = {}
                for n = 1, 3 do
                    x += 4
                    local p = Instance.new("Part")
                    p.Size, p.Position = Vector3.new(2, 2, 2), Vector3.new(x, 1, -30)
                    p.Parent = workspace
                    out[n] = p
                end
                return table.unpack(out)
            end
            local function link(class, a, b)
                local c = Instance.new(class)
                c.Attachment0 = Instance.new("Attachment", a)
                c.Attachment1 = Instance.new("Attachment", b)
                c.Parent = a
                return c
            end
            local function read(...)
                local out = {}
                for _, p in { ... } do
                    table.insert(out, tostring(p:GetNetworkOwner()) .. (p:GetNetworkOwnershipAuto() and "*" or ""))
                end
                print(table.concat(out, " "))
            end
            for _, cut in { "destroy", "disable" } do
                for _, calls in { "one", "two" } do
                    local a, b, c = parts()
                    local joined
                    if calls == "one" then
                        joined = link("BallSocketConstraint", a, b)
                        a:SetNetworkOwner(who.A)
                    else
                        a:SetNetworkOwner(who.A)
                        b:SetNetworkOwner(who.A)
                        joined = link("BallSocketConstraint", a, b)
                    end
                    c:SetNetworkOwner(who.B)
                    if cut == "destroy" then
                        joined:Destroy()
                    else
                        joined.Enabled = false
                    end
                    read(a, b, c)
                    link("BallSocketConstraint", c, b)
                    read(a, b, c)
                end
            end
            for _, auto in { false, true } do
                local a, b = parts()
                local joined = link("BallSocketConstraint", a, b)
                a:SetNetworkOwner(who.A)
                joined:Destroy()
                if auto then
                    b:SetNetworkOwnershipAuto()
                else
                    b:SetNetworkOwner(who.B)
                end
                read(a, b)
            end
            local a, b = parts()
            a:SetNetworkOwner(who.A)
            b:SetNetworkOwner(nil)
            link("AlignPosition", a, b)
            read(a, b)
            local c, d = parts()
            link("AlignPosition", c, d)
            c:SetNetworkOwner(who.A)
            read(c, d)
            for _, set in {
                { "MaxForce", 0 },
                { "MaxForce", 1 },
                { "MaxForce", 10000 },
                { "RigidityEnabled", true },
                { "ForceLimitMode", Enum.ForceLimitMode.PerAxis },
                { "Mode", Enum.PositionAlignmentMode.OneAttachment },
            } do
                local p = parts()
                link("AlignPosition", p, who.A.Character.HumanoidRootPart)[set[1]] = set[2]
                read(p)
            end
            "#,
        )
        .unwrap();
    let mut expected = ["A A B", "A nil* nil*"].repeat(4);
    expected.extend(["A B", "A nil*", "A nil", "A nil*"]);
    expected.extend(["nil*", "nil*", "nil*", "A*", "A*", "A*"]);
    assert_eq!(lines(s.server()), expected);
}

/// The owner of a mechanism simulates every assembly of it: a client
/// given a crate moves, with a mover of its own, the trailer roped to it.
#[test]
fn the_owner_simulates_the_whole_mechanism() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local crate = workspace.Crate
            local trailer = crate:Clone()
            trailer.Name = "Trailer"
            trailer.Position = Vector3.new(34, 1, 24)
            trailer.Parent = workspace
            local rope = Instance.new("RopeConstraint")
            local x, y = Instance.new("Attachment"), Instance.new("Attachment")
            x.Parent, y.Parent = crate, trailer
            rope.Attachment0, rope.Attachment1 = x, y
            rope.Length = 8
            rope.Parent = crate
            crate:SetNetworkOwner(game.Players.A)
            print(trailer:GetNetworkOwner(), trailer:GetNetworkOwnershipAuto())
            "#,
        )
        .unwrap();
    assert_eq!(lines(s.server()), ["A false"]);
    s.run_for(0.2);
    s.client(0)
        .unwrap()
        .run_extra_script(
            r#"
            local mover = Instance.new("BodyPosition")
            mover.P = 25000
            mover.D = 1500
            mover.MaxForce = Vector3.new(math.huge, math.huge, math.huge)
            mover.Position = Vector3.new(34, 5, 24)
            mover.Parent = workspace.Trailer
            "#,
        )
        .unwrap();
    s.run_for(2.0);
    let w = s.server().runtime.world();
    let ws = w.dom.find_service("Workspace").unwrap();
    let trailer = w.dom.find_first_child(ws, "Trailer", false).unwrap();
    drop(w);
    let held = position(s.server(), trailer);
    assert!(
        held.distance(glam::Vec3::new(34.0, 5.0, 24.0)) < 0.5,
        "the server sees the client lift the trailer: {held}"
    );
}

fn collect(s: &mut Session) {
    for _ in 0..3 {
        for dm in [Some(s.server()), s.client(0), s.client(1)]
            .into_iter()
            .flatten()
        {
            dm.runtime.lua().gc_collect().unwrap();
        }
        s.run_for(1.0 / 60.0);
    }
}

const OWNERS: &str = r#"
    for _, name in { "Crate", "Trailer" } do
        local p = workspace:FindFirstChild(name)
        if p then print(name, p:GetNetworkOwner(), p:GetNetworkOwnershipAuto()) end
    end
"#;

#[test]
fn replacing_an_owned_part_starts_afresh_and_outlives_its_owner() {
    let mut s = session_with(SETUP, &["A", "B"], 1.0, &Options::default());
    let run = |s: &Session, source: &str| {
        s.server().run_extra_script(source).unwrap();
        lines(s.server())
    };
    let give = r#"
        local crate = workspace.Crate
        local trailer = crate:Clone()
        trailer.Name = "Trailer"
        trailer.Position = Vector3.new(34, 1, 24)
        trailer.Parent = workspace
        local rope = Instance.new("RopeConstraint")
        local x, y = Instance.new("Attachment"), Instance.new("Attachment")
        x.Parent, y.Parent = crate, trailer
        rope.Attachment0, rope.Attachment1 = x, y
        rope.Length = 8
        rope.Parent = crate
        crate:SetNetworkOwner(game.Players.A)
    "#;
    run(&s, give);
    s.run_for(0.2);
    assert_eq!(run(&s, OWNERS), ["Crate A false", "Trailer A false"]);
    let old = crate_of(s.server());

    run(&s, "workspace.Crate:Destroy()");
    collect(&mut s);
    assert!(s.server().runtime.world().dom.ids().all(|id| id != old));
    s.run_for(0.2);
    assert_eq!(run(&s, OWNERS), ["Trailer A false"]);

    run(
        &s,
        r#"
        local crate = workspace.Trailer:Clone()
        crate.Name = "Crate"
        crate.Position = Vector3.new(34, 1, 20)
        crate.Parent = workspace
        "#,
    );
    s.run_for(0.2);
    assert_eq!(run(&s, OWNERS), ["Crate nil true", "Trailer A false"]);

    run(&s, "workspace.Crate:SetNetworkOwner(game.Players.B)");
    s.run_for(0.2);
    s.client(1).unwrap().run_extra_script(DRAG).unwrap();
    s.run_for(2.0);
    let held = position(s.server(), crate_of(s.server()));
    assert!(
        held.distance(glam::Vec3::new(30.0, 6.0, 20.0)) < 0.5,
        "{held}"
    );

    run(&s, "workspace.Trailer:Destroy()");
    assert!(s.leave(0));
    collect(&mut s);
    assert_eq!(run(&s, OWNERS), ["Crate B false"]);
    assert!(s.leave(1));
    collect(&mut s);
    s.run_for(1.5);
    assert_eq!(run(&s, OWNERS), ["Crate nil true"]);
    let dropped = position(s.server(), crate_of(s.server()));
    assert!(dropped.y < 1.5, "{dropped}");
}

#[test]
fn the_owner_reads_a_dead_npc_as_dead_when_it_dies() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local model = Instance.new("Model")
            model.Name = "Npc"
            local function part(name, y)
                local p = Instance.new("Part")
                p.Name, p.Size, p.Position, p.Parent = name, Vector3.new(2, 2, 1), Vector3.new(10, y, 10), model
                return p
            end
            local root, head = part("HumanoidRootPart", 3), part("Head", 5)
            local neck = Instance.new("Motor6D")
            neck.Name, neck.Part0, neck.Part1, neck.C0, neck.Parent = "Neck", root, head, CFrame.new(0, 2, 0), root
            Instance.new("Humanoid").Parent = model
            model.Parent = workspace
            root:SetNetworkOwner(game.Players.A)
            "#,
        )
        .unwrap();
    s.run_for(0.5);
    s.client(0)
        .unwrap()
        .run_extra_script(
            r#"
            local humanoid = workspace.Npc.Humanoid
            humanoid.Died:Connect(function()
                print(humanoid:GetState().Name)
            end)
            "#,
        )
        .unwrap();
    s.server()
        .run_extra_script("workspace.Npc.Humanoid.Health = 0")
        .unwrap();
    s.run_for(0.5);
    assert_eq!(lines(s.client(0).unwrap()), ["Dead"]);
}

#[test]
fn an_owned_part_moved_beyond_what_its_streamed_owner_holds_hangs_until_they_come() {
    let mut server = Server::new(&Options::default()).unwrap();
    let ws = service(&server, "Workspace");
    server
        .runtime
        .world_mut()
        .dom
        .set_property_by_name(ws, "StreamingEnabled", rook_types::Value::Bool(true))
        .unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "World",
        r#"
        local function block(name, size, at, anchored)
            local p = Instance.new("Part")
            p.Name, p.Size, p.Anchored, p.Position = name, size, anchored, at
            p.Parent = workspace
            return p
        end
        block("Floor", Vector3.new(100, 4, 100), Vector3.new(0, -2, 0), true)
        block("FarFloor", Vector3.new(100, 4, 100), Vector3.new(4000, -2, 0), true)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(1.0);
    let run = |session: &mut Session, source: &str, seconds: f64| {
        session.server().run_extra_script(source).unwrap();
        session.run_for(seconds);
        lines(session.server())
    };
    run(
        &mut session,
        r#"
        local p = Instance.new("Part")
        p.Name, p.Position, p.Parent = "Loose", Vector3.new(20, 1, 0), workspace
        p:SetNetworkOwner(game.Players.A)
        "#,
        1.0,
    );
    let height = r#"print(math.round(workspace.Loose.Position.Y / 10) * 10, workspace.Loose:GetNetworkOwner())"#;
    run(
        &mut session,
        "workspace.Loose.Position = Vector3.new(4000, 60, 0)",
        3.0,
    );
    assert_eq!(run(&mut session, height, 0.0), ["60 A"]);
    run(
        &mut session,
        r#"game.Players.A.Character:PivotTo(CFrame.new(4000, 5, 30))"#,
        3.0,
    );
    assert_eq!(run(&mut session, height, 0.0), ["0 A"]);
}

#[test]
fn a_loose_part_no_streamed_client_holds_is_the_servers_however_far_a_reach_grows() {
    let mut server = Server::new(&Options::default()).unwrap();
    let ws = service(&server, "Workspace");
    for (name, value) in [
        ("StreamingEnabled", rook_types::Value::Bool(true)),
        ("StreamingMinRadius", rook_types::Value::Int32(64)),
        ("StreamingTargetRadius", rook_types::Value::Int32(64)),
    ] {
        (server.runtime.world_mut().dom)
            .set_property_by_name(ws, name, value)
            .unwrap();
    }
    add_script(
        &server,
        "ServerScriptService",
        "World",
        r#"
        for _, x in {0, 300} do
            local floor = Instance.new("Part")
            floor.Size, floor.Anchored, floor.Position = Vector3.new(100, 4, 100), true, Vector3.new(x, -2, 0)
            floor.Parent = workspace
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(60.0);
    let run = |session: &mut Session, source: &str, seconds: f64| {
        session.server().run_extra_script(source).unwrap();
        session.run_for(seconds);
        lines(session.server())
    };
    run(
        &mut session,
        r#"
        local p = Instance.new("Part")
        p.Name, p.Position, p.Parent = "Loose", Vector3.new(300, 60, 0), workspace
        "#,
        3.0,
    );
    assert_eq!(
        run(
            &mut session,
            r#"print(math.round(workspace.Loose.Position.Y / 10) * 10, workspace.Loose:GetNetworkOwner())"#,
            0.0
        ),
        ["0 nil"]
    );
}

#[test]
fn a_players_npc_ends_its_walks_and_tells_its_speed_on_both_sides() {
    let mut s = session_with(SETUP, &["A"], 1.0, &Options::default());
    s.server()
        .run_extra_script(
            r#"
            local players = game:GetService("Players")
            local rig = players:CreateHumanoidModelFromDescription(
                Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
            rig.Name = "Guard"
            rig:PivotTo(CFrame.new(players.A.Character.HumanoidRootPart.Position + Vector3.new(8, 0, 0)))
            rig.Parent = workspace
            "#,
        )
        .unwrap();
    s.run_for(1.0);
    let listen = r#"
        local humanoid = workspace.Guard.Humanoid
        local ends, fastest = {}, 0
        humanoid.MoveToFinished:Connect(function(reached) table.insert(ends, tostring(reached)) end)
        humanoid.Running:Connect(function(speed) fastest = math.max(fastest, speed) end)
        task.wait(4)
        print(table.concat(ends, " "), math.round(fastest))
    "#;
    s.client(0).unwrap().run_extra_script(listen).unwrap();
    s.server().run_extra_script(listen).unwrap();
    s.run_for(0.2);
    s.server()
        .run_extra_script(
            r#"
            local rig = workspace.Guard
            local humanoid, root = rig.Humanoid, rig.HumanoidRootPart
            local away = root.Position + Vector3.new(0, 0, 12)
            humanoid:MoveTo(away)
            task.wait(1.5)
            humanoid:MoveTo(root.Position)
            task.wait(0.5)
            humanoid:MoveTo(away - Vector3.new(0, 0, 30))
            task.wait(0.5)
            print(root:GetNetworkOwner())
            rig:PivotTo(rig:GetPivot() + Vector3.new(0, 1, 0))
            "#,
        )
        .unwrap();
    s.run_for(4.0);
    assert_eq!(lines(s.server()), ["A", "true true false 16"]);
    assert_eq!(lines(s.client(0).unwrap()), ["true true false 16"]);
}
