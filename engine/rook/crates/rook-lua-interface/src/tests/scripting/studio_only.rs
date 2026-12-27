use crate::tests::*;

#[test]
fn a_plugin_gui_takes_and_drops_its_close_function() {
    let mut dom = Dom::new();
    let gui = dom.create_by_name("DockWidgetPluginGui").unwrap();
    let workspace = dom.get_service("Workspace").unwrap();
    dom.set_parent(gui, Some(workspace)).unwrap();
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r##"
        local gui = workspace:FindFirstChildOfClass("DockWidgetPluginGui")
        print(select("#", gui:BindToClose(function() print("closed") end)))
        print(select("#", gui:BindToClose()), select("#", gui:BindToClose(nil)))
        print(pcall(function() gui:BindToClose(5) end))
        "##,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 2),
        ["0", "0 0", "false Unable to cast double to Function"]
    );
}
