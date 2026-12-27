use crate::tests::*;
use rook_lua::SignalBehavior;

const SERVER: &str = r#"
    local area = workspace:WaitForChild("Area")
    local holder = area.Holder
    task.wait(2)
    local late = Instance.new("Folder")
    late.Name = "Late"
    late.Parent = area
    holder.Parent = game:GetService("ServerStorage")
    for _, name in { "First", "Second" } do
        local after = Instance.new("Folder")
        after.Name = name
        after.Parent = game:GetService("ReplicatedStorage")
    end
    task.wait(2)
    holder.Parent = area
"#;

const CLIENT: &str = r#"
    local area = workspace:WaitForChild("Area")
    local holder = area:WaitForChild("Holder")
    local branch = holder:WaitForChild("Branch")
    local leaf = branch:WaitForChild("Leaf")
    local acted = false
    area.ChildAdded:Connect(function(child)
        print("added", child.Name)
    end)
    game:GetService("ReplicatedStorage").ChildAdded:Connect(function(child)
        print("later", child.Name)
    end)
    area.DescendantRemoving:Connect(function(gone)
        print("removing", gone.Name, holder.Parent == area, gone:IsDescendantOf(area))
        if gone == holder and not acted then
            acted = true
            ACT
        end
    end)
    task.wait(3)
    print("hidden", area:FindFirstChild("Holder") == nil, workspace:FindFirstChild("Leaf", true) == nil,
        workspace:FindFirstChild("Branch", true) == nil, workspace:FindFirstChild("Holder", true) == nil)
    task.wait(2)
    local back = area:FindFirstChild("Holder")
    if not back then
        print("shown nothing")
        return
    end
    local names = {}
    for _, inside in back:GetDescendants() do
        table.insert(names, inside.Name)
    end
    print("shown", back == holder, table.concat(names, " "))
"#;

fn run(act: &str, behavior: SignalBehavior) -> Vec<String> {
    let mut server = Server::new(&Options::default()).unwrap();
    let ws = service(&server, "Workspace");
    let area = add_under(&server, ws, "Folder", "Area", "");
    let holder = add_under(&server, area, "Folder", "Holder", "");
    let branch = add_under(&server, holder, "Folder", "Branch", "");
    add_under(&server, branch, "Folder", "Leaf", "");
    add_script(&server, "ServerScriptService", "Main", SERVER);
    let player = service(&server, "StarterPlayer");
    let scripts =
        server
            .runtime
            .world()
            .dom
            .find_first_child(player, "StarterPlayerScripts", false);
    let scripts = scripts.unwrap_or_else(|| {
        add_under(
            &server,
            player,
            "StarterPlayerScripts",
            "StarterPlayerScripts",
            "",
        )
    });
    add_under(
        &server,
        scripts,
        "LocalScript",
        "Watch",
        &CLIENT.replace("ACT", act),
    );
    server.runtime.world_mut().signal_behavior = behavior;
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Builderman", 156).unwrap();
    session.run_for(7.0);
    lines(session.client(index).unwrap())
        .into_iter()
        .filter(|line| !line.contains("boom"))
        .collect()
}

type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], &'a [&'a str]);

const HOLDER: &str = "removing Holder true true";
const BRANCH: &str = "removing Branch true true";
const LEAF: &str = "removing Leaf true true";
const WHOLE: &[&str] = &[HOLDER, BRANCH, LEAF];
const AGAIN: &[&str] = &[HOLDER, HOLDER, BRANCH, LEAF];

fn expected(removing: &[&str], between: &[&str], after: &[&str]) -> Vec<String> {
    ["added Late"]
        .iter()
        .chain(removing)
        .chain(between)
        .chain(&["later First", "later Second"])
        .chain(after)
        .map(|line| (*line).to_owned())
        .collect()
}

#[test]
fn a_hidden_copy_is_still_in_place_while_its_removal_is_heard() {
    let gone = "hidden true true true true";
    let same: &[&str] = &[gone, "added Holder", "shown true Branch Leaf"];
    let fresh: &[&str] = &[gone, "added Holder", "shown false Branch Leaf"];
    let cases: [Case; 8] = [
        ("", WHOLE, &[], same),
        ("holder.Parent = workspace", AGAIN, &[], same),
        ("branch.Parent = workspace", WHOLE, &[], same),
        ("leaf:Destroy()", &[HOLDER, LEAF, BRANCH], &[], same),
        ("holder:Destroy()", AGAIN, &[], fresh),
        ("error('boom')", WHOLE, &[], same),
        (
            "leaf.Parent = area",
            &[HOLDER, "added Leaf", BRANCH, "removing Leaf false false"],
            &[],
            same,
        ),
        (
            "area:Destroy()",
            &[HOLDER, HOLDER, BRANCH, LEAF, "removing Late false true"],
            &[],
            &[gone, "shown false Branch Leaf"],
        ),
    ];
    for (act, removing, between, after) in cases {
        assert_eq!(
            run(act, SignalBehavior::Immediate),
            expected(removing, between, after),
            "{act}"
        );
    }
    let yielding = "task.wait() print('resumed', holder.Parent == nil)";
    assert_eq!(
        run(yielding, SignalBehavior::Immediate),
        expected(
            WHOLE,
            &[],
            &[
                "resumed true",
                gone,
                "added Holder",
                "shown true Branch Leaf"
            ]
        ),
        "a handler that yields resumes after the whole batch"
    );
}

#[test]
fn a_deferred_hide_is_heard_once_after_the_whole_batch() {
    assert_eq!(
        run("", SignalBehavior::Deferred),
        expected(
            &[
                "removing Holder false false",
                "removing Branch false false",
                "removing Leaf false false",
            ],
            &[],
            &[
                "hidden true true true true",
                "added Holder",
                "shown true Branch Leaf"
            ],
        )
    );
}
