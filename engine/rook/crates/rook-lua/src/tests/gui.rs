//! GUI (docs/behavior/gui/): GUI objects and what the CoreScripts call.

use super::*;

mod adornment_text;
mod core_scripts;
mod dialog;
mod drag_detectors;
mod layouts;
mod localization_service;
mod localization_table;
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
