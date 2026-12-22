//! NetworkServer:EncryptStringForPlayerId with per-player session keys
//! (creator-docs NetworkServer; offline 2026-12-19).

use rook_dom::{Dom, InstanceId};
use rook_types::Value;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

fn player(dom: &mut rook_dom::Dom, players: InstanceId, name: &str, user_id: i64) -> InstanceId {
    let p = dom.create_by_name("Player").unwrap();
    dom.set_name(p, name.to_owned()).unwrap();
    dom.set_property_by_name(p, "UserId", Value::Int64(user_id))
        .unwrap();
    dom.set_parent(p, Some(players)).unwrap();
    p
}

#[test]
fn encrypt_string_for_player_uses_that_players_session_key_and_rejects_bad_inputs() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let key_a = crate::new_session_key(101);
    let key_b = crate::new_session_key(202);
    {
        let mut w = rt.world_mut();
        let players = w.dom.get_service("Players").unwrap();
        let _ = w.dom.get_service("NetworkServer").unwrap();
        let a = player(&mut w.dom, players, "A", 101);
        let b = player(&mut w.dom, players, "B", 202);
        w.session_keys.insert(a, key_a);
        w.session_keys.insert(b, key_b);
    }
    rt.run_source(
        "ServerScriptService.Test",
        r#"
        local net = game:GetService("NetworkServer")
        print("identity", net.ClassName, net:IsA("NetworkServer"), net:IsA("NetworkPeer"))
        print("a1", net:EncryptStringForPlayerId("asset-key", 101))
        print("a2", net:EncryptStringForPlayerId("asset-key", 101))
        print("b1", net:EncryptStringForPlayerId("asset-key", 202))
        print("missing", net:EncryptStringForPlayerId("x", 999) == "")
        print("empty", net:EncryptStringForPlayerId("", 101) ~= "")
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("no text", function() return net:EncryptStringForPlayerId() end)
        check("bad text", function() return net:EncryptStringForPlayerId({}, 101) end)
        check("no id", function() return net:EncryptStringForPlayerId("x") end)
        check("bad id", function() return net:EncryptStringForPlayerId("x", "abc") end)
        check("table id", function() return net:EncryptStringForPlayerId("x", {}) end)
        local fn = net.EncryptStringForPlayerId
        check("wrong self", function() return fn(workspace, "x", 101) end)
        check("kbps denied", function() return net:SetOutgoingKBPSLimit(10) end)
        check("allowlist denied", function() return net:InitializeRemoteAllowList({}) end)
        "#,
        None,
    )
    .unwrap();
    let logs = finish(&rt, 0);
    assert_eq!(logs[0], "identity NetworkServer true true");
    let field = |label: &str| -> String {
        logs.iter()
            .find_map(|l| l.strip_prefix(&format!("{label} ")))
            .unwrap_or_else(|| panic!("{label} missing from {logs:?}"))
            .to_owned()
    };
    let a1 = field("a1");
    let a2 = field("a2");
    let b1 = field("b1");
    assert_ne!(a1, a2, "each call uses a fresh nonce");
    assert_ne!(a1, "asset-key");
    assert_ne!(a1, b1);
    assert_ne!(a2, b1);
    assert_eq!(
        crate::decrypt_session_string(&key_a, &a1).as_deref(),
        Some("asset-key")
    );
    assert_eq!(
        crate::decrypt_session_string(&key_a, &a2).as_deref(),
        Some("asset-key")
    );
    assert_eq!(crate::decrypt_session_string(&key_a, &b1), None);
    assert_eq!(
        crate::decrypt_session_string(&key_b, &b1).as_deref(),
        Some("asset-key")
    );
    assert_eq!(crate::decrypt_session_string(&key_b, &a1), None);
    assert!(logs.contains(&"missing true".to_owned()), "{logs:?}");
    assert!(logs.iter().any(|l| l.starts_with("empty true")), "{logs:?}");
    assert!(
        logs.contains(&"no text false Argument 1 missing or nil".to_owned()),
        "{logs:?}"
    );
    assert!(
        logs.iter().any(|l| l.starts_with("bad text true")),
        "{logs:?}"
    );
    assert!(
        logs.contains(&"no id false Argument 2 missing or nil".to_owned()),
        "{logs:?}"
    );
    assert!(
        logs.contains(&"bad id false Unable to cast string to int64".to_owned()),
        "{logs:?}"
    );
    assert!(
        logs.contains(&"table id false Unable to cast Array to int64".to_owned()),
        "{logs:?}"
    );
    assert!(
        logs.contains(
            &"wrong self false Expected ':' not '.' calling member function EncryptStringForPlayerId"
                .to_owned()
        ),
        "{logs:?}"
    );
    assert!(
        logs.iter()
            .any(|l| l.starts_with("kbps denied false") && l.contains("lacking capability Plugin")),
        "{logs:?}"
    );
    assert!(
        logs.iter().any(|l| l.starts_with("allowlist denied false")
            && l.contains("lacking capability RobloxScript")),
        "{logs:?}"
    );
}

#[test]
fn a_client_cannot_create_the_network_server() {
    let source = r#"
        print(pcall(function() return game:GetService("NetworkServer").ClassName end))
        print(game:FindService("NetworkServer"))
        "#;
    let server = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    server.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&server, 0), ["true NetworkServer", "NetworkServer"]);
    let client = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    client.world_mut().is_client = true;
    client.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(
        finish(&client, 0),
        [
            "false The current thread cannot create 'NetworkServer' (lacking capability RobloxEngine)",
            "nil",
        ]
    );
}
