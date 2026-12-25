//! GUI (docs/behavior/gui/): GUI objects and what the CoreScripts call.

use super::*;
use rook_types::Value;

mod adornment_text;
mod core_scripts;
mod dialog;
mod drag_detectors;
mod layouts;
mod localization_service;
mod localization_table;
mod localization_translator;
mod objects;
mod path2d;
mod service;
mod starter_gui;
mod styles;
mod text;

#[test]
fn a_servers_gui_is_laid_out_once_a_script_reads_or_hears_it() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let source = r#"
        local function screen()
            local gui = Instance.new("ScreenGui", game:GetService("StarterGui"))
            local panel = Instance.new("Frame", gui)
            panel.Size = UDim2.fromOffset(100, 50)
            return panel
        end
        local heard, read = screen(), screen()
        task.wait(0.1)
        local _ = read.AbsoluteSize
        for name, panel in { heard = heard, read = read } do
            panel:GetPropertyChangedSignal("AbsoluteSize"):Connect(function()
                print(name, "size", panel.AbsoluteSize)
            end)
            panel:GetPropertyChangedSignal("AbsoluteRotation"):Connect(function()
                print(name, "turn", panel.AbsoluteRotation)
            end)
        end
        task.wait(0.1)
        heard.Rotation = 15
        read.Rotation = 30
    "#;
    rt.run_source("Workspace.Script", source, None).unwrap();
    rt.deliver_messages();
    for _ in 0..20 {
        step(&rt);
        rt.sync_gui();
    }
    let mut out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    out[1..].sort();
    assert_eq!(out, ["heard size 100, 50", "heard turn 15", "read turn 30"]);
}

#[test]
fn a_clients_screen_gui_in_workspace_tells_of_a_turn_alone() {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    let local = dom.create_by_name("Player").unwrap();
    dom.set_parent(local, Some(players)).unwrap();
    dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(local.to_ref())))
        .unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    let source = r#"
        local gui = Instance.new("ScreenGui", workspace)
        local frame = Instance.new("Frame", gui)
        frame.Size = UDim2.fromOffset(100, 50)
        task.wait(0.1)
        for _, name in { "AbsoluteSize", "AbsolutePosition", "AbsoluteRotation" } do
            frame:GetPropertyChangedSignal(name):Connect(function() print(name) end)
        end
        frame.Rotation = 15
    "#;
    rt.run_source("Workspace.Script", source, None).unwrap();
    rt.deliver_messages();
    for _ in 0..20 {
        step(&rt);
        rt.sync_gui();
    }
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["AbsoluteRotation"]);
}

#[test]
fn a_page_layout_shows_its_first_page_when_the_current_one_leaves() {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    let local = dom.create_by_name("Player").unwrap();
    dom.set_parent(local, Some(players)).unwrap();
    dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(local.to_ref())))
        .unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    let source = r#"
        local frame = Instance.new("Frame", Instance.new("ScreenGui", workspace))
        frame.Size = UDim2.fromOffset(100, 100)
        local layout = Instance.new("UIPageLayout")
        layout.SortOrder = Enum.SortOrder.LayoutOrder
        layout.Stopped:Connect(function(page) print("stopped", page) end)
        layout.Parent = frame
        local pages = {}
        for i = 1, 3 do
            pages[i] = Instance.new("Frame")
            pages[i].Name = "P" .. i
            pages[i].LayoutOrder = i
            pages[i].Parent = frame
        end
        local function show()
            task.wait(0.1)
            print(layout.CurrentPage.Name)
        end
        show()
        layout:JumpToIndex(1)
        pages[2].Visible = false
        show()
        pages[2]:Destroy()
        show()
        pages[1].Parent = nil
        show()
        pages[3]:Destroy()
        show()
    "#;
    rt.run_source("Workspace.Script", source, None).unwrap();
    for _ in 0..60 {
        step(&rt);
        rt.sync_gui();
    }
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["stopped nil", "P1", "P2", "P1", "P3", "P3"]);
}
