use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PLACE: &str = r#"<roblox version="4"></roblox>"#;

struct Host {
    root: PathBuf,
}

impl Host {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir()
            .join("rook-server-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("place.rbxlx"), PLACE).unwrap();
        Self { root }
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn command(&self, script: &str, extra: &[&str]) -> Command {
        let file = self.root.join("script.luau");
        std::fs::write(&file, script).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rook-server"));
        command
            .arg(self.root.join("place.rbxlx"))
            .arg("--script")
            .arg(&file)
            .arg("--no-repl")
            .args(extra)
            .env("ROOK_DATA_DIR", self.root.join("app"))
            .env("ROOK_CACHE_DIR", self.root.join("cache"))
            .env("ROOK_ROBLOX_INSTALL", "none")
            .env("ROOK_ASSET_DELIVERY", "off")
            .env("ROOK_THREADS", "2")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn run(&self, script: &str, extra: &[&str]) -> (bool, Vec<String>) {
        let output = self.command(script, extra).output().unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8_lossy(&text)
                .lines()
                .map(str::to_owned)
                .collect(),
        )
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn marked(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|line| {
            let (_, rest) = line.split_once("@ ")?;
            Some(rest.split("  -  ").next().unwrap_or(rest).trim().to_owned())
        })
        .collect()
}

fn wait_for(child: &mut Child, text: &str) {
    let out = child.stdout.take().unwrap();
    let mut lines = BufReader::new(out).lines();
    let found = lines.any(|line| line.is_ok_and(|line| line.contains(text)));
    assert!(found, "the server never printed {text:?}");
}

const COUNT: &str = r#"
    local store = game:GetService("DataStoreService"):GetDataStore("Runs")
    print("@ run", (store:IncrementAsync("count", 1)))
"#;

#[test]
fn stopping_the_server_runs_bind_to_close_with_its_reason() {
    let host = Host::new("close");
    let (ok, lines) = host.run(
        r#"
        game:BindToClose(function(reason)
            print("@ closing", reason)
            task.wait(0.5)
            print("@ saved")
        end)
        print("@ started")
        "#,
        &["--seconds", "0.3"],
    );
    assert!(ok, "{lines:#?}");
    assert_eq!(
        marked(&lines),
        [
            "started",
            "closing Enum.CloseReason.DeveloperShutdown",
            "saved"
        ],
        "{lines:#?}"
    );
}

#[test]
fn a_restarted_server_reads_what_the_last_one_saved() {
    let host = Host::new("restart");
    let data = host.data();
    let folder = data.to_str().unwrap();
    for run in 1..=3 {
        let (ok, lines) = host.run(COUNT, &["--seconds", "0.1", "--data", folder]);
        assert!(ok, "{lines:#?}");
        assert_eq!(marked(&lines), [format!("run {run}")], "{lines:#?}");
    }
    let (_, lines) = host.run(COUNT, &["--seconds", "0.1"]);
    assert_eq!(
        marked(&lines),
        ["run 1"],
        "without a folder nothing is kept"
    );
}

#[test]
fn a_killed_server_loses_nothing_it_had_saved() {
    let host = Host::new("killed");
    let data = host.data();
    let folder = data.to_str().unwrap();
    let mut child = host
        .command(
            r#"
            local store = game:GetService("DataStoreService"):GetDataStore("Runs")
            for i = 1, 50 do store:SetAsync("k" .. i, { n = i }) end
            store:SetAsync("count", 41)
            print("@ saved")
            "#,
            &["--data", folder],
        )
        .spawn()
        .unwrap();
    wait_for(&mut child, "@ saved");
    child.kill().unwrap();
    child.wait().unwrap();
    let (ok, lines) = host.run(
        r#"
        local store = game:GetService("DataStoreService"):GetDataStore("Runs")
        print("@ run", store:IncrementAsync("count", 1), store:GetAsync("k50").n)
        "#,
        &["--seconds", "0.1", "--data", folder],
    );
    assert!(ok, "{lines:#?}");
    assert_eq!(marked(&lines), ["run 42 50"], "{lines:#?}");
}

#[test]
fn a_data_folder_belongs_to_one_server_at_a_time() {
    let host = Host::new("shared");
    let data = host.data();
    let folder = data.to_str().unwrap();
    let mut first = host
        .command("print('@ up')", &["--data", folder])
        .spawn()
        .unwrap();
    wait_for(&mut first, "@ up");
    let started = Instant::now();
    let (ok, lines) = host.run(COUNT, &["--seconds", "0.1", "--data", folder]);
    first.kill().unwrap();
    first.wait().unwrap();
    assert!(!ok, "{lines:#?}");
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(
        lines.iter().any(|l| l.contains("another server")),
        "{lines:#?}"
    );
    assert!(marked(&lines).is_empty(), "{lines:#?}");
    let (ok, lines) = host.run(COUNT, &["--seconds", "0.1", "--data", folder]);
    assert!(ok, "{lines:#?}");
    assert_eq!(marked(&lines), ["run 1"], "{lines:#?}");
}

fn only_file(dir: &Path) -> PathBuf {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .unwrap()
}

#[test]
fn a_server_refuses_to_start_on_damaged_data() {
    let host = Host::new("damaged");
    let data = host.data();
    let folder = data.to_str().unwrap();
    for _ in 0..2 {
        host.run(COUNT, &["--seconds", "0.1", "--data", folder]);
    }
    let file = only_file(&data);
    let good = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, good.replacen("\"key\"", "\"k#y", 1)).unwrap();
    let damaged = std::fs::read(&file).unwrap();
    let (ok, lines) = host.run(COUNT, &["--seconds", "0.1", "--data", folder]);
    assert!(!ok, "{lines:#?}");
    let name = file.file_name().unwrap().to_str().unwrap();
    assert!(lines.iter().any(|l| l.contains(name)), "{lines:#?}");
    assert_eq!(std::fs::read(&file).unwrap(), damaged);
    std::fs::write(&file, good).unwrap();
    let (ok, lines) = host.run(COUNT, &["--seconds", "0.1", "--data", folder]);
    assert!(ok, "{lines:#?}");
    assert_eq!(marked(&lines), ["run 3"], "{lines:#?}");
}
