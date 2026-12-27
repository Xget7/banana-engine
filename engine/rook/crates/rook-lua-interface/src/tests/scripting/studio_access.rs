use crate::tests::*;

fn expect_client(source: &str, frames: u32, lines: &[&str]) {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.LocalScript", source, None)
        .unwrap();
    let out = finish(&rt, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn a_game_script_gets_no_core_script_localizations() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let folder = w.dom.create_by_name("Folder").unwrap();
        let table = w.dom.create_by_name("LocalizationTable").unwrap();
        w.dom.set_parent(table, Some(folder)).unwrap();
        w.core_scripts = Some(folder);
    }
    let source = r#"print(#game:GetService("LocalizationService"):GetCorescriptLocalizations())"#;
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, 0), ["1", "0"]);
}

#[test]
fn web_and_localization_members_check_their_argument_first() {
    let source = r#"
        local http = game:GetService("HttpService")
        print(select(2, pcall(http.GetAsync, http)))
        print(select(2, pcall(http.GetAsync, http, newproxy())))
        local words = Instance.new("LocalizationTable")
        print(select(2, pcall(words.SetEntries, words)))
        print(Instance.new("BubbleChatMessageProperties").FontFace.Weight.Name)
    "#;
    let lines = [
        "Argument 1 missing or nil",
        "Invalid URL type, URL should be a string or secret.",
        "Argument 1 missing or nil",
        "Medium",
    ];
    expect(source, 0, &lines);
    expect_client(source, 0, &lines);
}
