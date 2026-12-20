use crate::tests::*;

/// ScriptContext coverage requires the PluginOrOpenCloud capability;
/// ordinary game scripts are denied both members.
#[test]
fn script_context_coverage_is_denied_to_game_scripts() {
    expect(
        r#"
        local sc = game:GetService("ScriptContext")
        local ok, err = pcall(function() sc:EnableCoverage(workspace) end)
        print(ok, err)
        local ok2, err2 = pcall(function() return sc:GetCoverageStats() end)
        print(ok2, err2)
        "#,
        0,
        &[
            "false The current thread cannot call 'EnableCoverage' (lacking capability PluginOrOpenCloud)",
            "false The current thread cannot call 'GetCoverageStats' (lacking capability PluginOrOpenCloud)",
        ],
    );
}

/// Before EnableCoverage, GetCoverageStats raises; EnableCoverage validates
/// its Instance argument in the command bar.
#[test]
fn script_context_command_bar_argument_and_enabled_errors() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local sc = game:GetService("ScriptContext")
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("stats disabled", function() return sc:GetCoverageStats() end)
        try("enable missing", function() sc:EnableCoverage() end)
        try("enable nil", function() sc:EnableCoverage(nil) end)
        try("enable type", function() sc:EnableCoverage("x") end)
        print("enable ok", pcall(function() sc:EnableCoverage(workspace) end))
        local stats = sc:GetCoverageStats()
        print("after enable", typeof(stats), #stats)
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "stats disabled false Coverage collection is not enabled",
            "enable missing false Argument 1 missing or nil",
            "enable nil false Argument 1 missing or nil",
            "enable type false Unable to cast value to Object",
            "enable ok true",
            "after enable table 0",
        ]
    );
}

/// Coverage tracks scripts descended from the enabled root, reporting
/// statement line hits (-1 for never executed) and function records.
#[test]
fn script_context_coverage_records_line_and_function_hits() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let script = {
        let mut w = rt.world_mut();
        let ws = w.dom.get_service("Workspace").unwrap();
        let folder = w.dom.create_by_name("Folder").unwrap();
        w.dom.set_name(folder, "Covered".into()).unwrap();
        w.dom.set_parent(folder, Some(ws)).unwrap();
        let script = w.dom.create_by_name("Script").unwrap();
        w.dom.set_name(script, "Counter".into()).unwrap();
        w.dom.set_parent(script, Some(folder)).unwrap();
        w.dom
            .set_property_by_name(
                script,
                "Source",
                rook_types::Value::String(
                    r#"local function add(a, b)
    return a + b
end
local total = add(2, 3) + add(4, 5)
if false then
    total = total + 1
end
print("total", total)"#
                        .into(),
                ),
            )
            .unwrap();
        script
    };
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local sc = game:GetService("ScriptContext")
        sc:EnableCoverage(workspace)
        local stats = sc:GetCoverageStats()
        print("before", #stats, stats[1].Script == workspace.Covered.Counter, type(stats[1].GetHits))
        local lines, funcs = stats[1]:GetHits()
        print("before hits", #lines, lines[1], lines[8], #funcs)
        "#,
    )
    .unwrap();
    let before: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(before, ["before 1 true function", "before hits 8 -1 -1 0",]);
    assert!(rt.run_script(script));
    let script_log: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(script_log, ["total 14"]);
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local sc = game:GetService("ScriptContext")
        local stats = sc:GetCoverageStats()
        local lines, funcs = stats[1]:GetHits()
        print("lines", table.concat(lines, ","))
        print("funcs", #funcs, funcs[1].Name, funcs[1].Line, funcs[1].Hits)
        "#,
    )
    .unwrap();
    let after: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(after, ["lines 1,2,-1,1,1,-1,-1,1", "funcs 1 add 1 2",]);
    // Moving the script out of the covered root stops including it in the
    // next coverage listing; the coverage state itself stays enabled.
    rt.world_mut().dom.set_parent(script, None).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local sc = game:GetService("ScriptContext")
        print("moved", #sc:GetCoverageStats())
        "#,
    )
    .unwrap();
    let moved: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(moved, ["moved 0"]);
}
