use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

fn logs_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "rook-custom-log-{}-{label}-{n}",
        std::process::id()
    ));
    let _ = rook_platform::get().files.create_dir_all(&dir);
    dir
}

fn read(path: &Path) -> String {
    let files = &rook_platform::get().files;
    String::from_utf8(files.read(path).unwrap()).unwrap()
}

fn command_bar(dir: &Path) -> Runtime {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().logs_dir = Some(dir.to_path_buf());
    rt
}

#[test]
fn custom_log_requires_internal_test_capability_for_game_scripts() {
    expect(
        r##"
        local log = Instance.new("CustomLog")
        log.Name = "denied"
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("open", function() log:Open() end)
        report("path", function() return log:GetLogPath() end)
        report("write", function() log:WriteAppend("x") end)
        report("close", function() log:Close() end)
        "##,
        0,
        &[
            "open false The current thread cannot call 'Open' (lacking capability InternalTest)",
            "path false The current thread cannot call 'GetLogPath' (lacking capability InternalTest)",
            "write false The current thread cannot call 'WriteAppend' (lacking capability InternalTest)",
            "close false The current thread cannot call 'Close' (lacking capability InternalTest)",
        ],
    );
}

#[test]
fn custom_log_opens_truncates_appends_closes_and_reopens() {
    let dir = logs_dir("roundtrip");
    let rt = command_bar(&dir);
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r##"
        local log = Instance.new("CustomLog")
        log.Name = "probe"
        print("before", "[" .. log:GetLogPath() .. "]")
        print("open", select("#", log:Open()))
        print("path", log:GetLogPath())
        print("write", select("#", log:WriteAppend("hello")))
        log:WriteAppend(" world\nsecond")
        local reopenOk, reopenErr = pcall(function() log:Open() end)
        print("reopen", reopenOk, reopenErr)
        print("close", select("#", log:Close()))
        local writeOk, writeErr = pcall(function() log:WriteAppend("x") end)
        print("closed write", writeOk, writeErr)
        print("path after close", log:GetLogPath())
        log:Open()
        log:WriteAppend("fresh")
        log:Close()
        local other = Instance.new("CustomLog")
        other.Name = "other"
        print("other before", "[" .. other:GetLogPath() .. "]")
        other:Open()
        other:WriteAppend("other")
        other:Close()
        "##,
    )
    .unwrap();
    let probe = dir.join("probe.log");
    let other = dir.join("other.log");
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "before []".to_owned(),
            "open 0".to_owned(),
            format!("path {}", probe.display()),
            "write 0".to_owned(),
            "reopen false CustomLog is already open".to_owned(),
            "close 0".to_owned(),
            "closed write false CustomLog is not open".to_owned(),
            format!("path after close {}", probe.display()),
            "other before []".to_owned(),
        ]
    );
    assert_eq!(read(&probe), "fresh");
    assert_eq!(read(&other), "other");
    let files = &rook_platform::get().files;
    let _ = files.remove_file(&probe);
    let _ = files.remove_file(&other);
}

#[test]
fn custom_log_open_and_append_validation_and_destroy_cleanup() {
    let dir = logs_dir("validation");
    let rt = command_bar(&dir);
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r##"
        local log = Instance.new("CustomLog")
        log.Name = ""
        local ok, err = pcall(function() log:Open() end)
        print("empty", ok, err)
        log.Name = "sub/dir"
        local ok2, err2 = pcall(function() log:Open() end)
        print("escape", ok2, err2)
        log.Name = "valid"
        local ok3, err3 = pcall(function() log:WriteAppend("x") end)
        print("not open", ok3, err3)
        log:Open()
        local ok4, err4 = pcall(function() log:WriteAppend() end)
        print("missing append", ok4, err4)
        local ok5, err5 = pcall(function() log:WriteAppend({}) end)
        print("table append", ok5, err5)
        log:WriteAppend("keep")
        local ok6, err6 = pcall(function()
            log:Open()
            log:WriteAppend("should not append")
        end)
        print("open twice", ok6, err6)
        log:Destroy()
        local ok7, err7 = pcall(function() log:WriteAppend("after destroy") end)
        print("destroyed", ok7, err7, "[" .. log:GetLogPath() .. "]")
        "##,
    )
    .unwrap();
    let valid = dir.join("valid.log");
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "empty false CustomLog name is empty",
            "escape false CustomLog name resolves outside the logs directory",
            "not open false CustomLog is not open",
            "missing append false Argument 1 missing or nil",
            "table append false invalid argument #1 to 'WriteAppend' (string expected, got table)",
            "open twice false CustomLog is already open",
            "destroyed false CustomLog is not open []",
        ]
    );
    assert_eq!(read(&valid), "keep");
    let files = &rook_platform::get().files;
    let _ = files.remove_file(&valid);
}

#[test]
fn custom_log_has_no_logs_directory_without_host_configuration() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r##"
        local log = Instance.new("CustomLog")
        local ok, err = pcall(function() log:Open() end)
        print(ok, err)
        "##,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["false No logs directory is available"]);
}

#[test]
fn custom_log_cannot_be_parented_or_contain_instances() {
    expect(
        r##"
        local log = Instance.new("CustomLog")
        local ok, err = pcall(function() log.Parent = workspace end)
        print("parent", ok, err)
        local folder = Instance.new("Folder")
        local ok2, err2 = pcall(function() folder.Parent = log end)
        print("child", ok2, err2)
        local ok3, err3 = pcall(function() Instance.new("Part", log) end)
        print("new child", ok3, err3)
        local ok4, err4 = pcall(function() Instance.new("CustomLog", workspace) end)
        print("new parented", ok4, err4)
        print("detached", log.Parent == nil, #log:GetChildren() == 0)
        "##,
        0,
        &[
            "parent false CustomLog instances cannot be parented",
            "child false CustomLog instances cannot contain other instances",
            "new child false CustomLog instances cannot contain other instances",
            "new parented false CustomLog instances cannot be parented",
            "detached true true",
        ],
    );
}

#[test]
fn custom_log_works_in_a_client_command_bar_with_its_own_file_state() {
    let server_dir = logs_dir("server");
    let client_dir = logs_dir("client");
    let server = command_bar(&server_dir);
    server
        .run_source_in(
            "CommandBar",
            "CommandBar",
            r##"
            local log = Instance.new("CustomLog")
            log.Name = "shared"
            log:Open()
            log:WriteAppend("server")
            print(log:GetLogPath())
            "##,
        )
        .unwrap();

    let client = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    client.world_mut().is_client = true;
    client.world_mut().logs_dir = Some(client_dir.clone());
    client
        .run_source_in(
            "CommandBar",
            "CommandBar",
            r##"
            local log = Instance.new("CustomLog")
            log.Name = "shared"
            print("before", "[" .. log:GetLogPath() .. "]")
            log:Open()
            log:WriteAppend("client")
            print("path", log:GetLogPath())
            log:Close()
            "##,
        )
        .unwrap();

    assert_eq!(read(&server_dir.join("shared.log")), "server");
    assert_eq!(read(&client_dir.join("shared.log")), "client");
    let client_out: Vec<String> = client.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        client_out,
        [
            "before []".to_owned(),
            format!("path {}", client_dir.join("shared.log").display()),
        ]
    );
    let files = &rook_platform::get().files;
    let _ = files.remove_file(&server_dir.join("shared.log"));
    let _ = files.remove_file(&client_dir.join("shared.log"));
}
