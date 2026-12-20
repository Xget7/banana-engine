use crate::tests::*;

fn starter_gui_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let gui = service(&server, "StarterGui");
    let screen = add_under(&server, gui, "ScreenGui", "Hud", "");
    let panel = add_under(&server, screen, "Frame", "Panel", "");
    let child = add_under(&server, panel, "Frame", "Child", "");
    let field = add_under(&server, screen, "TextBox", "Field", "");
    {
        let mut w = server.runtime.world_mut();
        let dom = &mut w.dom;
        let set = |dom: &mut rook_dom::Dom, id, name: &str, value| {
            dom.set_property_by_name(id, name, value).unwrap();
        };
        set(
            dom,
            panel,
            "Position",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.25, 0, 0.25, 0)),
        );
        set(
            dom,
            panel,
            "Size",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.5, 0, 0.25, 0)),
        );
        set(
            dom,
            child,
            "Position",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.0, 10, 0.0, 20)),
        );
        set(
            dom,
            child,
            "Size",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.0, 20, 0.0, 10)),
        );
        set(
            dom,
            field,
            "Position",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.0, 0, 0.0, 400)),
        );
        set(
            dom,
            field,
            "Size",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.0, 100, 0.0, 30)),
        );
    }
    add_under(
        &server,
        screen,
        "LocalScript",
        "StarterGuiProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local sg = game:GetService("StarterGui")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local hud = gui:WaitForChild("Hud")
        local panel = hud:WaitForChild("Panel")
        local child = panel:WaitForChild("Child")
        local field = hud:WaitForChild("Field")
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        print("identity", hud.Parent == gui, sg.ClassName, sg:IsA("BasePlayerGui"), game:GetService("StarterGui") == sg)
        local hits = 0
        sg:GetPropertyChangedSignal("ClipsDescendantsSupportsRotation"):Connect(function() hits += 1 end)
        print("defaults", sg.ClipsDescendantsSupportsRotation, sg.RtlTextSupport, sg.VirtualCursorMode)
        sg.ClipsDescendantsSupportsRotation = Enum.RolloutState.Enabled
        sg.RtlTextSupport = Enum.RtlTextSupport.Disabled
        sg.VirtualCursorMode = Enum.VirtualCursorMode.Enabled
        print("set", sg.ClipsDescendantsSupportsRotation, sg.RtlTextSupport, sg.VirtualCursorMode, hits)
        task.wait()
        field:CaptureFocus()
        print("bounds", v(panel.AbsolutePosition), v(panel.AbsoluteSize), v(child.AbsolutePosition - panel.AbsolutePosition), v(child.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        panel.Size = UDim2.fromScale(0.5, 0.5)
        task.wait()
        print("resized", v(panel.AbsolutePosition), v(panel.AbsoluteSize), v(child.AbsolutePosition - panel.AbsolutePosition), v(child.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        panel.Visible = false
        task.wait()
        print("hidden", panel.Visible, child.Visible, v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        local bad = pcall(function() sg.RtlTextSupport = "nope" end)
        print("bad", bad, sg.RtlTextSupport, field:IsFocused(), uis:GetFocusedTextBox() == field)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.7);
    (session, small, large)
}

/// StarterGui is copied into each player's PlayerGui; its switches are
/// scriptable enums on clients, reject bad values, and leave the copied
/// HUD's bounds, visibility, focus and layout invalidation intact on two
/// viewport sizes.
#[test]
fn starter_gui_switches_and_hud_layout_match_on_two_viewports() {
    let (session, small, large) = starter_gui_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "identity true StarterGui true true",
            "defaults Enum.RolloutState.Default Enum.RtlTextSupport.Default Enum.VirtualCursorMode.Default",
            "set Enum.RolloutState.Enabled Enum.RtlTextSupport.Disabled Enum.VirtualCursorMode.Enabled 1",
            "bounds 80,135.5 160,135.5 10,20 20,10 true true",
            "resized 80,135.5 160,271 10,20 20,10 true true",
            "hidden false true 160,271 true true",
            "bad false Enum.RtlTextSupport.Disabled true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "identity true StarterGui true true",
            "defaults Enum.RolloutState.Default Enum.RtlTextSupport.Default Enum.VirtualCursorMode.Default",
            "set Enum.RolloutState.Enabled Enum.RtlTextSupport.Disabled Enum.VirtualCursorMode.Enabled 1",
            "bounds 480,255.5 960,255.5 10,20 20,10 true true",
            "resized 480,255.5 960,511 10,20 20,10 true true",
            "hidden false true 960,511 true true",
            "bad false Enum.RtlTextSupport.Disabled true true",
        ]
    );
}
