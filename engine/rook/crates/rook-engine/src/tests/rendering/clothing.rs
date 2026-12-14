//! Clothing a character puts on, changes or takes off redraws its body
//! parts, which draw it (`rook-scene`'s clothing).

use crate::tests::*;

/// A Shirt, Pants or ShirtGraphic arriving in a model, changing or leaving
/// it redraws the model's own parts, and nothing else.
#[test]
fn clothing_changes_redraw_the_parts_wearing_it() {
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(
        &s,
        "ServerScriptService",
        "Dress",
        r#"
        local rig = Instance.new("Model") rig.Name = "Rig"
        Instance.new("Humanoid").Parent = rig
        for _, name in {"UpperTorso", "LeftHand"} do
            local p = Instance.new("Part") p.Name = name p.Anchored = true p.Parent = rig
        end
        rig.Parent = workspace
        local other = Instance.new("Part") other.Anchored = true other.Parent = workspace
        task.wait(0.5)
        local shirt = Instance.new("Shirt") shirt.Parent = rig
        task.wait(0.5)
        shirt.ShirtTemplate = "rbxassetid://5"
        task.wait(0.5)
        local tee = Instance.new("ShirtGraphic") tee.Parent = rig
        task.wait(0.5)
        shirt:Destroy()
        "#,
    );
    s.start();
    s.run_for(0.2);
    s.take_render_changes();
    let step = |s: &mut Server| {
        s.run_for(0.5);
        let changes = s.take_render_changes();
        assert!(!changes.full);
        let dom = &s.runtime().world().dom;
        let mut names: Vec<_> = (changes.parts.iter())
            .map(|&p| dom.name(p).to_owned())
            .collect();
        names.sort();
        names
    };
    let rig = vec!["LeftHand".to_owned(), "UpperTorso".to_owned()];
    for change in ["put on", "template", "t-shirt", "taken off"] {
        assert_eq!(step(&mut s), rig, "{change}");
    }
}
