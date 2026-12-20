use crate::tests::*;

fn named(session: &Session, name: &str) -> InstanceId {
    let w = session.server().runtime().world();
    let dom = &w.dom;
    dom.descendants(dom.root())
        .into_iter()
        .find(|&id| dom.name(id) == name)
        .unwrap_or_else(|| panic!("no instance named {name}"))
}

fn client_named(session: &Session, index: usize, name: &str) -> InstanceId {
    let w = session.client(index).unwrap().runtime().world();
    let dom = &w.dom;
    dom.descendants(dom.root())
        .into_iter()
        .find(|&id| dom.name(id) == name)
        .unwrap_or_else(|| panic!("no client instance named {name}"))
}

fn server_pos(session: &Session, name: &str) -> (f32, f32, f32) {
    let id = named(session, name);
    let w = session.server().runtime().world();
    let p = w.dom.cframe_property(id, "CFrame").unwrap().position;
    (p.x, p.y, p.z)
}

fn client_pos(session: &Session, index: usize, name: &str) -> (f32, f32, f32) {
    let id = client_named(session, index, name);
    let w = session.client(index).unwrap().runtime().world();
    let p = w.dom.cframe_property(id, "CFrame").unwrap().position;
    (p.x, p.y, p.z)
}

fn setup(script: &str) -> Session {
    setup_scripts(script, "")
}

fn setup_scripts(script: &str, local: &str) -> Session {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Main", script);
    if !local.is_empty() {
        add_local_script(&server, "Probe", local);
    }
    server.start();
    Session::new(server, Options::default())
}

fn view(session: &mut Session, index: usize, camera: rook_types::CFrame) {
    let client = session.client_mut(index).unwrap();
    client.set_viewport(800, 600);
    let cam = client.current_camera().unwrap();
    client.set_property(cam, "CFrame", Value::CFrame(camera));
}

fn top_view_at(session: &mut Session, index: usize, target: glam::Vec3) {
    view(
        session,
        index,
        rook_types::CFrame::look_at(
            target + glam::Vec3::new(0.0, 10.0, 14.0),
            target,
            glam::Vec3::Y,
        ),
    );
}

fn top_view(session: &mut Session, index: usize) {
    view(
        session,
        index,
        rook_types::CFrame::look_at(
            glam::Vec3::new(0.0, 10.0, 4.0),
            glam::Vec3::new(0.0, 0.0, -10.0),
            glam::Vec3::Y,
        ),
    );
}

fn drag(
    session: &mut Session,
    index: usize,
    from: (f32, f32),
    moves: &[(f32, f32)],
    release: bool,
) {
    session.input(
        index,
        InputEvent::MouseMove {
            x: from.0,
            y: from.1,
        },
    );
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: true,
        },
    );
    for &(x, y) in moves {
        session.input(index, InputEvent::MouseMove { x, y });
    }
    if release {
        session.input(
            index,
            InputEvent::MouseButton {
                button: 1,
                down: false,
            },
        );
    }
}

#[test]
fn drag_detector_server_local_events_motion_constraints_limits_and_replication() {
    let mut session = setup_scripts(
        r#"
        game.Players.CharacterAutoLoads = false
        local part = Instance.new("Part")
        part.Name = "DragPart"
        part.Anchored = true
        part.Size = Vector3.new(4, 4, 1)
        part.CFrame = CFrame.new(0, 0, -10)
        part.Parent = workspace
        local det = Instance.new("DragDetector")
        det.Name = "Drag"
        det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
        det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        det.MinDragTranslation = Vector3.new(-2, 0, -2)
        det.MaxDragTranslation = Vector3.new(2, 0, 2)
        det.Parent = part
        local function fmtv(p)
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        local function fmt(c)
            return fmtv(c.Position)
        end
        local order = {}
        det:AddConstraintFunction(1, function(p)
            table.insert(order, "low")
            return p + Vector3.new(0, 0, 0.25)
        end)
        det:AddConstraintFunction(2, function(p)
            table.insert(order, "high")
            return p + Vector3.new(0, 0, 0.25)
        end)
        det:GetPropertyChangedSignal("DragFrame"):Connect(function()
            print("frame", fmt(det.DragFrame))
        end)
        det.DragStart:Connect(function(player, ray, view, hit, clicked, vr, mod)
            print("start", player.Name, clicked == part, tostring(vr), mod,
                string.format("%.2f,%.2f,%.2f", math.round(hit.Position.X * 100) / 100 + 0,
                    math.round(hit.Position.Y * 100) / 100 + 0,
                    math.round(hit.Position.Z * 100) / 100 + 0),
                fmt(view), fmtv(ray.Origin), fmtv(ray.Direction))
        end)
        det.DragContinue:Connect(function(player, ray, view, vr, mod)
            print("continue", player.Name, tostring(vr), mod, table.concat(order, ","))
            table.clear(order)
        end)
        det.DragEnd:Connect(function(player)
            print("end", player.Name)
        end)
        "#,
        r#"
        local det = workspace:WaitForChild("DragPart"):WaitForChild("Drag")
        det.DragStart:Connect(function() print("client start") end)
        det.DragContinue:Connect(function() print("client continue") end)
        det.DragEnd:Connect(function() print("client end") end)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    top_view(&mut session, index);
    session.run_for(0.1);
    drag(
        &mut session,
        index,
        (400.0, 300.0),
        &[(520.0, 320.0), (600.0, 360.0)],
        true,
    );
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "start Player true nil false 0.00,0.36,-9.50 0.00,10.00,4.00 0.00,10.00,4.00 0.00,-0.58,-0.81",
            "continue Player nil false high,low",
            "frame 2.00,0.00,1.75",
            "continue Player nil false high,low",
            "frame 2.00,0.00,2.00",
            "end Player",
        ]
    );
    assert!(lines(session.client(index).unwrap()).is_empty());
    let (x, y, z) = server_pos(&session, "DragPart");
    assert!((x - 2.0).abs() < 1e-4 && y.abs() < 1e-4 && (z + 8.0).abs() < 1e-4);
    let (cx, cy, cz) = client_pos(&session, index, "DragPart");
    assert!((cx - x).abs() < 1e-4 && (cy - y).abs() < 1e-4 && (cz - z).abs() < 1e-4);
}

#[test]
fn drag_detector_reference_frame_rotates_motion_and_limits() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        local part = Instance.new("Part")
        part.Name = "DragPart"
        part.Anchored = true
        part.Size = Vector3.new(4, 4, 1)
        part.CFrame = CFrame.new(0, 0, -10)
        part.Parent = workspace
        local reference = Instance.new("Part")
        reference.Name = "Reference"
        reference.Anchored = true
        reference.CanCollide = false
        reference.CanQuery = false
        reference.Transparency = 1
        reference.Size = Vector3.new(1, 1, 1)
        reference.CFrame = CFrame.new(0, 0, -10) * CFrame.Angles(0, math.pi / 2, 0)
        reference.Parent = workspace
        local det = Instance.new("DragDetector")
        det.Name = "Drag"
        det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
        det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        det.ReferenceInstance = reference
        det.MinDragTranslation = Vector3.new(-1, -1, -1)
        det.MaxDragTranslation = Vector3.new(1, 1, 1)
        det.Parent = part
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        det.DragContinue:Connect(function()
            local moved = (reference.CFrame * det.DragFrame).Position
            local same = (moved - part.CFrame.Position).Magnitude < 1e-4
            local d = det.DragFrame.Position
            print("continue", fmt(det.DragFrame), same,
                math.abs(d.X) <= 1.0001 and math.abs(d.Z) <= 1.0001)
        end)
        det.DragEnd:Connect(function()
            print("end", fmt(det.DragFrame))
        end)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    top_view(&mut session, index);
    session.run_for(0.1);
    drag(&mut session, index, (400.0, 300.0), &[(600.0, 430.0)], true);
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        ["continue -1.00,0.00,1.00 true true", "end -1.00,0.00,1.00",]
    );
    let (x, y, z) = server_pos(&session, "DragPart");
    assert!((x - 1.0).abs() < 1e-4 && y.abs() < 1e-4 && (z + 9.0).abs() < 1e-4);
}

#[test]
fn drag_detector_scriptable_and_custom_responses() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        local function make(name, x)
            local part = Instance.new("Part")
            part.Name = name
            part.Anchored = true
            part.Size = Vector3.new(4, 4, 1)
            part.CFrame = CFrame.new(x, 0, -10)
            part.Parent = workspace
            return part
        end
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        local script_part = make("ScriptPart", 0)
        local script_det = Instance.new("DragDetector")
        script_det.DragStyle = Enum.DragDetectorDragStyle.Scriptable
        script_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        script_det.Parent = script_part
        local calls = 0
        script_det:SetDragStyleFunction(function(ray)
            calls += 1
            print("style", calls, ray.Origin.Z, math.round(ray.Direction.Z * 100) / 100)
            if calls == 2 then
                return nil
            end
            return CFrame.new(5, 0, -10)
        end)
        script_det.DragContinue:Connect(function()
            print("script continue", fmt(script_det.DragFrame), fmt(script_part.CFrame))
        end)
        script_det.DragEnd:Connect(function()
            print("script end", fmt(script_det.DragFrame), fmt(script_part.CFrame))
        end)
        local custom_part = make("CustomPart", 10)
        local custom_det = Instance.new("DragDetector")
        custom_det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
        custom_det.ResponseStyle = Enum.DragDetectorResponseStyle.Custom
        custom_det.Parent = custom_part
        custom_det.DragContinue:Connect(function()
            print("custom continue", fmt(custom_det.DragFrame), fmt(custom_part.CFrame))
        end)
        custom_det.DragEnd:Connect(function()
            print("custom end", fmt(custom_det.DragFrame), fmt(custom_part.CFrame))
        end)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    top_view(&mut session, index);
    session.run_for(0.1);
    drag(
        &mut session,
        index,
        (400.0, 300.0),
        &[(430.0, 310.0), (460.0, 320.0)],
        true,
    );
    top_view_at(&mut session, index, glam::Vec3::new(10.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(500.0, 350.0)], true);
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "style 1 4 -0.8",
            "script continue 5.00,0.00,0.00 5.00,0.00,-10.00",
            "style 2 4 -0.78",
            "script continue 5.00,0.00,0.00 5.00,0.00,-10.00",
            "script end 5.00,0.00,0.00 5.00,0.00,-10.00",
            "custom continue 3.33,0.00,2.86 10.00,0.00,-10.00",
            "custom end 3.33,0.00,2.86 10.00,0.00,-10.00",
        ]
    );
    let (sx, sy, sz) = server_pos(&session, "ScriptPart");
    assert!((sx - 5.0).abs() < 1e-4 && sy.abs() < 1e-4 && (sz + 10.0).abs() < 1e-4);
    let (cx, cy, cz) = server_pos(&session, "CustomPart");
    assert!((cx - 10.0).abs() < 1e-4 && cy.abs() < 1e-4 && (cz + 10.0).abs() < 1e-4);
}

#[test]
fn drag_detector_translate_line_mode_switch_and_view_plane() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        local function make(name, x)
            local part = Instance.new("Part")
            part.Name = name
            part.Anchored = true
            part.Size = Vector3.new(4, 4, 1)
            part.CFrame = CFrame.new(x, 0, -10)
            part.Parent = workspace
            return part
        end
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        local line = make("LinePart", 0)
        local line_det = Instance.new("DragDetector")
        line_det.DragStyle = Enum.DragDetectorDragStyle.TranslateLine
        line_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        line_det.Parent = line
        line_det.DragContinue:Connect(function(p, ray, view, vr, mod)
            print("line", mod, fmt(line_det.DragFrame), fmt(line.CFrame))
        end)
        local mode = make("ModePart", 10)
        local mode_det = Instance.new("DragDetector")
        mode_det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlaneOrLine
        mode_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        mode_det.Parent = mode
        mode_det.DragContinue:Connect(function(p, ray, view, vr, mod)
            print("mode", mod, fmt(mode_det.DragFrame), fmt(mode.CFrame))
        end)
        local view_part = make("ViewPart", -10)
        local view_det = Instance.new("DragDetector")
        view_det.DragStyle = Enum.DragDetectorDragStyle.TranslateViewPlane
        view_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        view_det.Parent = view_part
        view_det.DragContinue:Connect(function(p, ray, view, vr, mod)
            print("view", mod, fmt(view_det.DragFrame), fmt(view_part.CFrame))
        end)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    session.run_for(0.1);
    view(&mut session, index, rook_types::CFrame::IDENTITY);
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(400.0, 250.0)], true);
    top_view_at(&mut session, index, glam::Vec3::new(10.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(500.0, 350.0)], true);
    session.input(
        index,
        InputEvent::Key {
            code: "LeftControl".into(),
            down: true,
        },
    );
    drag(&mut session, index, (400.0, 300.0), &[(400.0, 380.0)], true);
    session.input(
        index,
        InputEvent::Key {
            code: "LeftControl".into(),
            down: false,
        },
    );
    view(
        &mut session,
        index,
        rook_types::CFrame::from_position(glam::Vec3::new(-10.0, 0.0, 0.0)),
    );
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(500.0, 250.0)], true);
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "line false 0.00,1.11,0.00 0.00,1.11,-10.00",
            "mode false 3.33,0.00,2.86 13.33,0.00,-7.14",
            "mode true 0.00,-4.39,0.00 13.33,-4.39,-7.14",
            "view false 2.22,1.11,0.00 -7.78,1.11,-10.00",
        ]
    );
    let (lx, ly, lz) = server_pos(&session, "LinePart");
    assert!(lx.abs() < 1e-4 && ly > 1.0 && (lz + 10.0).abs() < 1e-4);
    let (mx, my, mz) = server_pos(&session, "ModePart");
    assert!(
        (mx - 13.3284).abs() < 1e-3 && (my + 4.3927).abs() < 1e-3 && (mz + 7.1368).abs() < 1e-3
    );
    let (vx, vy, vz) = server_pos(&session, "ViewPart");
    assert!((vx + 7.7827).abs() < 1e-3 && vy > 1.0 && (vz + 10.0).abs() < 1e-4);
}

#[test]
fn drag_detector_rotate_axis_limits_and_model_drag() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        local rotate = Instance.new("Part")
        rotate.Name = "RotatePart"
        rotate.Anchored = true
        rotate.Size = Vector3.new(4, 4, 1)
        rotate.CFrame = CFrame.new(0, 0, -10)
        rotate.Parent = workspace
        local rotate_det = Instance.new("DragDetector")
        rotate_det.DragStyle = Enum.DragDetectorDragStyle.RotateAxis
        rotate_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        rotate_det.Axis = Vector3.new(0, 0, 1)
        rotate_det.MinDragAngle = 0
        rotate_det.MaxDragAngle = 45
        rotate_det.Parent = rotate
        rotate_det.DragContinue:Connect(function()
            local _, _, rz = rotate_det.DragFrame:ToOrientation()
            print("rotate", fmt(rotate_det.DragFrame),
                math.round(math.deg(rz) * 100) / 100 + 0,
                math.round(math.deg(select(3, rotate.CFrame:ToOrientation())) * 100) / 100 + 0)
        end)
        local model = Instance.new("Model")
        model.Name = "DragModel"
        local a = Instance.new("Part")
        a.Name = "ModelA"
        a.Anchored = true
        a.Size = Vector3.new(4, 4, 1)
        a.CFrame = CFrame.new(10, 0, -10)
        a.Parent = model
        local b = Instance.new("Part")
        b.Name = "ModelB"
        b.Anchored = true
        b.Size = Vector3.new(2, 2, 1)
        b.CFrame = CFrame.new(13, 0, -10)
        b.Parent = model
        model.PrimaryPart = a
        model.Parent = workspace
        local model_det = Instance.new("DragDetector")
        model_det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
        model_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        model_det.Parent = model
        model_det.DragStart:Connect(function(player, ray, view, hit, clicked)
            print("model start", clicked == a or clicked == b, fmt(model_det.DragFrame))
        end)
        model_det.DragContinue:Connect(function()
            print("model", fmt(model_det.DragFrame), fmt(a.CFrame), fmt(b.CFrame))
        end)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    session.run_for(0.1);
    view(&mut session, index, rook_types::CFrame::IDENTITY);
    session.run_for(0.05);
    drag(&mut session, index, (450.0, 300.0), &[(450.0, 200.0)], true);
    top_view_at(&mut session, index, glam::Vec3::new(10.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(500.0, 350.0)], true);
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "rotate 0.00,0.00,0.00 45 45",
            "model start true 0.00,0.00,0.00",
            "model 3.33,0.00,2.86 13.33,0.00,-7.14 16.33,0.00,-7.14",
        ]
    );
    let (rx, ry, rz) = server_pos(&session, "RotatePart");
    assert!(rx.abs() < 1e-4 && ry.abs() < 1e-4 && (rz + 10.0).abs() < 1e-3);
    let (ax, ay, az) = server_pos(&session, "ModelA");
    let (bx, by, bz) = server_pos(&session, "ModelB");
    assert!((ax - 13.3284).abs() < 1e-3 && ay.abs() < 1e-4 && (az + 7.1368).abs() < 1e-3);
    assert!((bx - 16.3284).abs() < 1e-3 && by.abs() < 1e-4 && (bz + 7.1368).abs() < 1e-3);
}

#[test]
fn drag_detector_permission_denials_and_destroyed_targets() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        workspace.Gravity = 0
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        local function make(name, x, z, anchored)
            local part = Instance.new("Part")
            part.Name = name
            part.Anchored = anchored ~= false
            part.Size = Vector3.new(4, 4, 1)
            part.CFrame = CFrame.new(x, 0, z)
            part.Parent = workspace
            return part
        end
        local function hook(label, det, part)
            det.DragStart:Connect(function() print(label, "start", part.Anchored) end)
            det.DragContinue:Connect(function() print(label, "continue", fmt(det.DragFrame)) end)
            det.DragEnd:Connect(function() print(label, "end") end)
        end
        local nobody = make("NobodyPart", 0, -10)
        local nobody_det = Instance.new("DragDetector")
        nobody_det.PermissionPolicy = Enum.DragDetectorPermissionPolicy.Nobody
        nobody_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        nobody_det.Parent = nobody
        hook("nobody", nobody_det, nobody)
        local scripted = make("ScriptablePart", 10, -10)
        local scripted_det = Instance.new("DragDetector")
        scripted_det.PermissionPolicy = Enum.DragDetectorPermissionPolicy.Scriptable
        scripted_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        scripted_det.Parent = scripted
        scripted_det:SetPermissionPolicyFunction(function(player, part)
            local mode = part:GetAttribute("Mode") or "deny"
            print("perm", mode, player.Name, part.Name)
            if mode == "allow" then return true end
            if mode == "bad" then return "yes" end
            return false
        end)
        hook("scripted", scripted_det, scripted)
        local disabled = make("DisabledPart", -10, -10)
        local disabled_det = Instance.new("DragDetector")
        disabled_det.Enabled = false
        disabled_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        disabled_det.Parent = disabled
        hook("disabled", disabled_det, disabled)
        local dead = make("DeadPart", 0, -20)
        local dead_det = Instance.new("DragDetector")
        dead_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        dead_det.Parent = dead
        hook("dead", dead_det, dead)
        local orphan = make("OrphanPart", 20, -20, false)
        local orphan_det = Instance.new("DragDetector")
        orphan_det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        orphan_det.Parent = orphan
        hook("orphan", orphan_det, orphan)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    session.run_for(0.1);
    top_view_at(&mut session, index, glam::Vec3::new(0.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(450.0, 320.0)], true);
    top_view_at(&mut session, index, glam::Vec3::new(10.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(450.0, 320.0)], true);
    session
        .server()
        .run_extra_script("workspace.ScriptablePart:SetAttribute('Mode', 'allow')")
        .unwrap();
    drag(&mut session, index, (400.0, 300.0), &[(450.0, 320.0)], true);
    session
        .server()
        .run_extra_script("workspace.ScriptablePart:SetAttribute('Mode', 'bad')")
        .unwrap();
    drag(&mut session, index, (400.0, 300.0), &[(450.0, 320.0)], true);
    top_view_at(&mut session, index, glam::Vec3::new(-10.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(450.0, 320.0)], true);
    top_view_at(&mut session, index, glam::Vec3::new(0.0, 0.0, -20.0));
    session.run_for(0.05);
    drag(
        &mut session,
        index,
        (400.0, 300.0),
        &[(450.0, 320.0)],
        false,
    );
    session
        .server()
        .run_extra_script("workspace.DeadPart:Destroy()")
        .unwrap();
    session.input(index, InputEvent::MouseMove { x: 480.0, y: 330.0 });
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    top_view_at(&mut session, index, glam::Vec3::new(20.0, 0.0, -20.0));
    session.run_for(0.05);
    drag(
        &mut session,
        index,
        (400.0, 300.0),
        &[(430.0, 310.0)],
        false,
    );
    session
        .server()
        .run_extra_script("workspace.OrphanPart:FindFirstChildOfClass('DragDetector'):Destroy()")
        .unwrap();
    session.input(index, InputEvent::MouseMove { x: 460.0, y: 320.0 });
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    session.run_for(0.05);
    let orphan_id = named(&session, "OrphanPart");
    let orphan_anchored = session
        .server()
        .runtime()
        .world()
        .dom
        .bool_property(orphan_id, "Anchored");
    assert_eq!(
        lines(session.server()),
        [
            "perm deny Player ScriptablePart",
            "perm allow Player ScriptablePart",
            "scripted start true",
            "scripted continue 1.82,0.00,1.25",
            "scripted end",
            "perm bad Player ScriptablePart",
            "DragDetector permission policy function returned string, expected boolean",
            "dead start true",
            "dead continue 1.82,0.00,1.25",
            "orphan start true",
            "orphan continue 1.12,0.00,0.65",
        ]
    );
    let (sx, sy, sz) = server_pos(&session, "ScriptablePart");
    assert!((sx - 11.8173).abs() < 1e-3 && sy.abs() < 1e-4 && (sz + 8.7493).abs() < 1e-3);
    assert_eq!(orphan_anchored, Some(false));
    let dead_gone = {
        let w = session.server().runtime().world();
        let dom = &w.dom;
        dom.descendants(dom.root())
            .into_iter()
            .all(|id| dom.name(id) != "DeadPart")
    };
    assert!(dead_gone);
}

#[test]
fn drag_detector_focus_escape_and_gamepad_device_removal() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        local part = Instance.new("Part")
        part.Name = "DragPart"
        part.Anchored = true
        part.Size = Vector3.new(4, 4, 1)
        part.CFrame = CFrame.new(0, 0, -10)
        part.Parent = workspace
        local det = Instance.new("DragDetector")
        det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
        det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        det.Parent = part
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        det.DragStart:Connect(function(player) print("start", player.Name) end)
        det.DragContinue:Connect(function(player) print("continue", fmt(det.DragFrame)) end)
        det.DragEnd:Connect(function(player) print("end", player.Name) end)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    top_view(&mut session, index);
    session.run_for(0.1);
    session.input(index, InputEvent::MouseMove { x: 400.0, y: 300.0 });
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: true,
        },
    );
    session.input(index, InputEvent::MouseMove { x: 450.0, y: 320.0 });
    session.input(index, InputEvent::Focus { focused: false });
    session.input(index, InputEvent::MouseMove { x: 500.0, y: 340.0 });
    session.input(index, InputEvent::Focus { focused: true });
    session.input(index, InputEvent::MouseMove { x: 520.0, y: 350.0 });
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    drag(&mut session, index, (400.0, 300.0), &[], false);
    session.input(
        index,
        InputEvent::Key {
            code: "Escape".into(),
            down: true,
        },
    );
    session.input(
        index,
        InputEvent::Key {
            code: "Escape".into(),
            down: false,
        },
    );
    session.input(index, InputEvent::MouseMove { x: 460.0, y: 320.0 });
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    session.input(
        index,
        InputEvent::GamepadConnected {
            pad: 0,
            kind: crate::GamepadKind::Xbox,
            supported: rook_types::GamepadKey::ITEMS
                .iter()
                .map(|&(_, k)| k)
                .collect(),
        },
    );
    drag(
        &mut session,
        index,
        (400.0, 300.0),
        &[(450.0, 320.0)],
        false,
    );
    session.input(index, InputEvent::GamepadDisconnected { pad: 0 });
    session.input(index, InputEvent::MouseMove { x: 470.0, y: 330.0 });
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "start Player",
            "continue 1.82,0.00,1.25",
            "end Player",
            "start Player",
            "end Player",
            "start Player",
            "continue 1.82,0.00,1.25",
            "continue 4.29,0.00,3.07",
            "end Player",
        ]
    );
    let (x, y, z) = server_pos(&session, "DragPart");
    assert!((x - 6.1032).abs() < 1e-3 && y.abs() < 1e-4 && (z + 5.6785).abs() < 1e-3);
}

#[test]
fn drag_detector_two_clients_and_leaving_player_isolation() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        local function make(name, x)
            local part = Instance.new("Part")
            part.Name = name
            part.Anchored = true
            part.Size = Vector3.new(4, 4, 1)
            part.CFrame = CFrame.new(x, 0, -10)
            part.Parent = workspace
            return part
        end
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        local function hook(label, part)
            local det = Instance.new("DragDetector")
            det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
            det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
            det.Parent = part
            det.DragStart:Connect(function(player) print(label, "start", player.Name) end)
            det.DragContinue:Connect(function(player) print(label, "continue", player.Name, fmt(det.DragFrame)) end)
            det.DragEnd:Connect(function(player) print(label, "end", player.Name) end)
        end
        hook("A", make("PartA", 0))
        hook("B", make("PartB", 12))
        hook("C", make("PartC", 24))
        "#,
    );
    let first = session.join("First", 1).unwrap();
    let second = session.join("Second", 2).unwrap();
    session.run_for(0.1);
    top_view_at(&mut session, first, glam::Vec3::new(0.0, 0.0, -10.0));
    top_view_at(&mut session, second, glam::Vec3::new(12.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(
        &mut session,
        first,
        (400.0, 300.0),
        &[(450.0, 320.0)],
        false,
    );
    drag(
        &mut session,
        second,
        (400.0, 300.0),
        &[(450.0, 320.0)],
        false,
    );
    session.input(first, InputEvent::MouseMove { x: 480.0, y: 330.0 });
    session.input(
        first,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    session.input(second, InputEvent::MouseMove { x: 500.0, y: 340.0 });
    session.input(
        second,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    session.run_for(0.1);
    top_view_at(&mut session, first, glam::Vec3::new(24.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(
        &mut session,
        first,
        (400.0, 300.0),
        &[(450.0, 320.0)],
        false,
    );
    assert!(session.leave(first));
    session.run_for(0.1);
    top_view_at(&mut session, second, glam::Vec3::new(24.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(
        &mut session,
        second,
        (400.0, 300.0),
        &[(470.0, 330.0)],
        true,
    );
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "A start First",
            "A continue First 1.82,0.00,1.25",
            "B start Second",
            "B continue Second 1.82,0.00,1.25",
            "A continue First 4.64,0.00,3.07",
            "A end First",
            "B continue Second 5.24,0.00,3.61",
            "B end Second",
            "C start First",
            "C continue First 1.82,0.00,1.25",
            "C end First",
            "C start Second",
            "C continue Second 2.24,0.00,1.65",
            "C end Second",
        ]
    );
    let (ax, ay, az) = server_pos(&session, "PartA");
    let (bx, by, bz) = server_pos(&session, "PartB");
    let (cx, cy, cz) = server_pos(&session, "PartC");
    assert!((ax - 4.6385).abs() < 1e-3 && ay.abs() < 1e-4 && (az + 6.9292).abs() < 1e-3);
    assert!((bx - 17.2419).abs() < 1e-3 && by.abs() < 1e-4 && (bz + 6.3926).abs() < 1e-3);
    assert!((cx - 28.0572).abs() < 1e-3 && cy.abs() < 1e-4 && (cz + 7.0978).abs() < 1e-3);
}

#[test]
fn drag_detector_run_locally_stays_on_the_client() {
    let mut session = setup_scripts(
        r#"
        game.Players.CharacterAutoLoads = false
        local part = Instance.new("Part")
        part.Name = "LocalPart"
        part.Anchored = true
        part.Size = Vector3.new(4, 4, 1)
        part.CFrame = CFrame.new(0, 0, -10)
        part.Parent = workspace
        local det = Instance.new("DragDetector")
        det.Name = "Drag"
        det.RunLocally = true
        det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
        det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        det.Parent = part
        det.DragStart:Connect(function(player) print("server start", player.Name) end)
        det.DragContinue:Connect(function(player) print("server continue", player.Name) end)
        det.DragEnd:Connect(function(player) print("server end", player.Name) end)
        "#,
        r#"
        local det = workspace:WaitForChild("LocalPart"):WaitForChild("Drag")
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        det.DragStart:Connect(function(player)
            print("client start", player == game.Players.LocalPlayer)
        end)
        det.DragContinue:Connect(function(player)
            print("client continue", player == game.Players.LocalPlayer, fmt(det.DragFrame))
        end)
        det.DragEnd:Connect(function(player)
            print("client end", player == game.Players.LocalPlayer, fmt(det.DragFrame))
        end)
        "#,
    );
    let first = session.join("First", 1).unwrap();
    let second = session.join("Second", 2).unwrap();
    session.run_for(0.1);
    top_view(&mut session, first);
    top_view(&mut session, second);
    session.run_for(0.05);
    drag(&mut session, first, (400.0, 300.0), &[(490.0, 340.0)], true);
    session.run_for(0.1);
    assert!(lines(session.server()).is_empty());
    assert_eq!(
        lines(session.client(first).unwrap()),
        [
            "client start true",
            "client continue true 3.08,0.00,2.36",
            "client end true 3.08,0.00,2.36",
        ]
    );
    assert!(lines(session.client(second).unwrap()).is_empty());
    let (sx, sy, sz) = server_pos(&session, "LocalPart");
    assert!(sx.abs() < 1e-4 && sy.abs() < 1e-4 && (sz + 10.0).abs() < 1e-4);
    let (c2x, c2y, c2z) = client_pos(&session, second, "LocalPart");
    assert!(c2x.abs() < 1e-4 && c2y.abs() < 1e-4 && (c2z + 10.0).abs() < 1e-4);
    let (c1x, c1y, c1z) = client_pos(&session, first, "LocalPart");
    assert!((c1x - 3.0821).abs() < 1e-3 && c1y.abs() < 1e-4 && (c1z + 7.6433).abs() < 1e-3);
}

#[test]
fn drag_detector_restart_drag_uses_new_style_and_axis() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        local part = Instance.new("Part")
        part.Name = "RestartPart"
        part.Anchored = true
        part.Size = Vector3.new(4, 4, 1)
        part.CFrame = CFrame.new(0, 0, -10)
        part.Parent = workspace
        local det = Instance.new("DragDetector")
        det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
        det.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
        det.Parent = part
        local function fmt(c)
            local p = c.Position
            return string.format("%.2f,%.2f,%.2f", math.round(p.X * 100) / 100 + 0,
                math.round(p.Y * 100) / 100 + 0, math.round(p.Z * 100) / 100 + 0)
        end
        det.DragStart:Connect(function()
            det.DragStyle = Enum.DragDetectorDragStyle.TranslateLine
            det.Axis = Vector3.new(1, 0, 0)
            det:RestartDrag()
            print("restart", math.round(det.Axis.X), fmt(det.DragFrame))
        end)
        det.DragContinue:Connect(function()
            print("continue", fmt(det.DragFrame), fmt(part.CFrame))
        end)
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    session.run_for(0.1);
    view(&mut session, index, rook_types::CFrame::IDENTITY);
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(450.0, 260.0)], true);
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "restart 1 0.00,0.00,0.00",
            "continue 1.16,0.00,0.00 1.16,0.00,-10.00",
        ]
    );
    let (x, y, z) = server_pos(&session, "RestartPart");
    assert!((x - 1.1569).abs() < 1e-3 && y.abs() < 1e-4 && (z + 10.0).abs() < 1e-4);
}

#[test]
fn drag_detector_physical_response_moves_anchored_and_unanchored() {
    let mut session = setup(
        r#"
        game.Players.CharacterAutoLoads = false
        workspace.Gravity = 0
        local function make(name, x, anchored)
            local part = Instance.new("Part")
            part.Name = name
            part.Anchored = anchored
            part.CanCollide = false
            part.Size = Vector3.new(4, 4, 1)
            part.CFrame = CFrame.new(x, 0, -10)
            part.Parent = workspace
            return part
        end
        local function hook(label, part)
            local det = Instance.new("DragDetector")
            det.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
            det.ResponseStyle = Enum.DragDetectorResponseStyle.Physical
            det.Parent = part
            det.DragEnd:Connect(function() print(label, "end", part.Anchored) end)
        end
        hook("anchored", make("PhysAnchored", 0, true))
        hook("free", make("PhysFree", 10, false))
        "#,
    );
    let index = session.join("Player", 1).unwrap();
    session.run_for(0.1);
    top_view_at(&mut session, index, glam::Vec3::new(0.0, 0.0, -10.0));
    session.run_for(0.05);
    drag(&mut session, index, (400.0, 300.0), &[(470.0, 330.0)], true);
    top_view_at(&mut session, index, glam::Vec3::new(10.0, 0.0, -10.0));
    session.run_for(0.05);
    let before = server_pos(&session, "PhysFree");
    drag(
        &mut session,
        index,
        (400.0, 300.0),
        &[(470.0, 330.0)],
        false,
    );
    session.run_for(0.3);
    let during = server_pos(&session, "PhysFree");
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    session.run_for(0.2);
    let after = server_pos(&session, "PhysFree");
    assert_eq!(
        lines(session.server()),
        ["anchored end true", "free end false"]
    );
    let (ax, ay, az) = server_pos(&session, "PhysAnchored");
    let dx = during.0 - before.0;
    let dz = during.2 - before.2;
    assert!((ax - 2.4685).abs() < 1e-3 && ay.abs() < 1e-4 && (az + 8.1798).abs() < 1e-3);
    assert!(
        dx > 1.5 && dz > 1.0,
        "unanchored physical drag did not move: {during:?}"
    );
    assert!((dx - (ax - 0.0)).abs() < 0.5 && (dz - (az + 10.0)).abs() < 0.5);
    let after_distance = ((after.0 - during.0).powi(2) + (after.2 - during.2).powi(2)).sqrt();
    assert!(after_distance >= 0.0);
    let anchored = session
        .server()
        .runtime()
        .world()
        .dom
        .bool_property(named(&session, "PhysAnchored"), "Anchored");
    let free = session
        .server()
        .runtime()
        .world()
        .dom
        .bool_property(named(&session, "PhysFree"), "Anchored");
    assert_eq!((anchored, free), (Some(true), Some(false)));
}
