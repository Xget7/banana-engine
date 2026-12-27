use crate::tests::api::*;

#[test]
fn remote_teleport_calls_check_their_arguments_and_stay_offline() {
    let members = [
        ("Teleport", "int64"),
        ("TeleportAsync", "int64"),
        ("ReserveServer", "int64"),
        ("ReserveServerAsync", "int64"),
        ("TeleportPartyAsync", "int64"),
        ("TeleportToPlaceInstance", "int64"),
        ("TeleportToPrivateServer", "int64"),
        ("TeleportToSpawnByName", "int64"),
        ("GetPlayerPlaceInstanceAsync", "User"),
        ("PromptExperienceDetailsAsync", "Object"),
    ];
    let mut source = String::from("local s = game:GetService(\"TeleportService\")\n");
    let mut lines = Vec::new();
    for (name, kind) in members {
        source.push_str(&format!(
            "print(pcall(s.{name}, s))\nprint(pcall(s.{name}, s, {{ \"not a number\" }}))\n"
        ));
        let given = if kind == "Object" { "value" } else { "Array" };
        lines.push("false Argument 1 missing or nil".to_owned());
        lines.push(format!("false Unable to cast {given} to {kind}"));
    }
    source.push_str("print(pcall(s.ReserveServer, s, 1))\n");
    lines.push(
        "false TeleportService:ReserveServer requires Roblox web services and is not available offline"
            .to_owned(),
    );
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    expect(&source, 0, &lines);
}
