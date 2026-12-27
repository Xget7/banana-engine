use crate::tests::*;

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
