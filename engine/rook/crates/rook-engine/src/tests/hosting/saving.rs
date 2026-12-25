use std::time::Instant;

use super::*;

const PROFILES: &str = r#"
    local Players = game:GetService("Players")
    local store = game:GetService("DataStoreService"):GetDataStore("Profiles")
    local coins = {}
    local function save(player)
        if coins[player] then
            store:SetAsync(player.UserId, { coins = coins[player] })
            coins[player] = nil
        end
    end
    Players.PlayerAdded:Connect(function(player)
        local data = store:GetAsync(player.UserId) or { coins = 0 }
        print("loaded", player.Name, data.coins)
        coins[player] = data.coins + 10
    end)
    Players.PlayerRemoving:Connect(save)
    game:BindToClose(function()
        for _, player in Players:GetPlayers() do save(player) end
    end)
"#;

#[test]
fn a_dropped_player_finds_their_data_again_here_and_after_a_restart() {
    let folder = TempFolder::new("reconnect");
    let mut session = session_with(PROFILES, &["A", "B"], 0.2, &folder.options());
    assert_eq!(lines(session.server()), ["loaded A 0", "loaded B 0"]);
    assert!(session.leave(0));
    session.run_for(0.2);
    let again = session.join("A", 1).unwrap();
    session.run_for(0.2);
    assert!(session.is_connected(again) && !session.is_connected(0));
    assert_eq!(lines(session.server()), ["loaded A 10"]);
    session.close(CloseReason::DeveloperShutdown);
    drop(session);
    let session = session_with(PROFILES, &["A", "B"], 0.2, &folder.options());
    assert_eq!(lines(session.server()), ["loaded A 20", "loaded B 10"]);
}

#[test]
fn the_restart_check_fails_for_a_server_that_was_dropped_or_kept_nothing() {
    let folder = TempFolder::new("dropped");
    drop(session_with(PROFILES, &["A"], 0.2, &folder.options()));
    let session = session_with(PROFILES, &["A"], 0.2, &folder.options());
    assert_eq!(lines(session.server()), ["loaded A 0"]);
    let mut session = session_with(PROFILES, &["A"], 0.2, &Options::default());
    session.close(CloseReason::DeveloperShutdown);
    let session = session_with(PROFILES, &["A"], 0.2, &Options::default());
    assert_eq!(lines(session.server()), ["loaded A 0"]);
}

const FILL: &str = r#"
    local service = game:GetService("DataStoreService")
    local data = service:GetDataStore("Data")
    data:SetAsync("n", { third = 1 / 3, tiny = 5e-324, big = 1.7976931348623157e308, zero = -0.0, sum = 0.1 + 0.2 })
    local options = Instance.new("DataStoreSetOptions")
    options:SetMetadata({ level = "gold" })
    data:SetAsync("meta", { "a", { deep = true }, "caf\u{e9}\n\0" }, { 7, 8 }, options)
    data:SetAsync("history", 1)
    data:RemoveAsync("history")
    data:SetAsync("history", 2)
    data:RemoveAsync("history")
    data:SetAsync("history", 3)
    data:SetAsync("gone", "x")
    data:RemoveAsync("gone")
    local second = data:ListVersionsAsync("history", Enum.SortDirection.Ascending):GetCurrentPage()[2]
    data:RemoveVersionAsync("history", second.Version)
    service:GetDataStore("Data", "other"):SetAsync("n", "scoped")
    service:GetGlobalDataStore():UpdateAsync("global", function() return "everyone" end)
    local ordered = service:GetOrderedDataStore("Data")
    for i = 1, 5 do ordered:SetAsync("p" .. i, i * 10) end
    ordered:IncrementAsync("p1", 100)
"#;

const READ: &str = r#"
    local service = game:GetService("DataStoreService")
    local data = service:GetDataStore("Data")
    local n = data:GetAsync("n")
    print(string.format("%.17g %.17g %.17g %.17g %.17g", n.third, n.tiny, n.big, n.zero, n.sum))
    local value, info = data:GetAsync("meta")
    print(value[1], value[2].deep, #value[3], info:GetMetadata().level, table.concat(info:GetUserIds(), ","), info.CreatedTime, info.Version)
    for _, version in data:ListVersionsAsync("history", Enum.SortDirection.Ascending):GetCurrentPage() do
        print("history", version.Version, version.CreatedTime, version.IsDeleted, data:GetVersionAsync("history", version.Version))
    end
    print("gone", data:GetAsync("gone"), #data:ListVersionsAsync("gone"):GetCurrentPage())
    print(service:GetDataStore("Data", "other"):GetAsync("n"), service:GetGlobalDataStore():GetAsync("global"))
    for _, entry in service:GetOrderedDataStore("Data"):GetSortedAsync(false, 10):GetCurrentPage() do
        print("ordered", entry.key, entry.value)
    end
    for _, store in service:ListDataStoresAsync():GetCurrentPage() do
        print("store", store.DataStoreName, store.CreatedTime, store.UpdatedTime)
    end
"#;

#[test]
fn a_restart_gives_back_every_kind_of_store_exactly() {
    let folder = TempFolder::new("exact");
    let (server, _) = ran(&folder.options(), FILL);
    server.run_extra_script(READ).unwrap();
    let before = lines(&server);
    drop(server);
    assert!(before.len() >= 12, "{before:#?}");
    for _ in 0..2 {
        let (server, after) = ran(&folder.options(), READ);
        assert_eq!(after, before);
        let touch = "game:GetService('DataStoreService'):GetDataStore('Data'):SetAsync('x', 1)
            game:GetService('DataStoreService'):GetDataStore('Data'):RemoveAsync('x')";
        drop(server);
        let copy = TempFolder::new("exact-copy");
        for entry in std::fs::read_dir(&*folder).unwrap() {
            let from = entry.unwrap().path();
            std::fs::copy(&from, copy.join(from.file_name().unwrap())).unwrap();
        }
        drop(ran(&copy.options(), touch));
        let (_server, after) = ran(&copy.options(), READ);
        let stores = |said: &[String]| -> Vec<String> {
            (said.iter().filter(|l| !l.starts_with("store")).cloned()).collect()
        };
        assert_eq!(stores(&after), stores(&before));
    }
}

#[test]
fn new_versions_go_on_from_the_ones_kept() {
    let folder = TempFolder::new("versions");
    let source = "local d = game:GetService('DataStoreService'):GetDataStore('D')
        d:RemoveAsync('k')
        print(d:SetAsync('k', 1))
        print(#d:ListVersionsAsync('k'):GetCurrentPage())";
    let mut versions = Vec::new();
    for run in 1..=4 {
        let (_server, said) = ran(&folder.options(), source);
        assert_eq!(said[1], run.to_string());
        versions.push(said[0].clone());
    }
    assert!(versions.is_sorted() && versions.windows(2).all(|w| w[0] != w[1]));
}

fn store_file(folder: &Path) -> PathBuf {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .unwrap()
}

const COUNT: &str =
    "print((game:GetService('DataStoreService'):GetDataStore('D'):IncrementAsync('k', 1)))";

#[test]
fn a_record_cut_short_loses_only_itself() {
    let folder = TempFolder::new("cut");
    for _ in 0..3 {
        drop(ran(&folder.options(), COUNT));
    }
    let file = store_file(&folder);
    let whole = std::fs::read(&file).unwrap();
    std::fs::write(&file, &whole[..whole.len() - 5]).unwrap();
    let (server, said) = ran(&folder.options(), COUNT);
    assert_eq!(said, ["3"]);
    drop(server);
    assert_eq!(ran(&folder.options(), COUNT).1, ["4"]);
}

#[test]
fn damage_in_the_middle_stops_the_server_and_names_the_line() {
    let folder = TempFolder::new("middle");
    for _ in 0..3 {
        drop(ran(&folder.options(), COUNT));
    }
    let file = store_file(&folder);
    let text = std::fs::read_to_string(&file).unwrap();
    let mut rows: Vec<&str> = text.lines().collect();
    rows[2] = "{}";
    std::fs::write(&file, rows.join("\n") + "\n").unwrap();
    let error = Server::new(&folder.options()).unwrap_err().to_string();
    assert!(error.contains("line 3"), "{error}");
    assert!(error.contains(file.file_name().unwrap().to_str().unwrap()));
}

#[test]
fn a_save_that_fails_is_an_error_and_changes_nothing() {
    let folder = TempFolder::new("full");
    let (server, _) = ran(&folder.options(), "");
    std::fs::remove_dir_all(&*folder).unwrap();
    server
        .run_extra_script(
            "local d = game:GetService('DataStoreService'):GetDataStore('D')
            print(pcall(d.SetAsync, d, 'k', 1))
            print((d:GetAsync('k')))",
        )
        .unwrap();
    assert_eq!(
        lines(&server),
        [
            "false InternalError: The data store could not be saved.",
            "nil"
        ]
    );
    std::fs::create_dir_all(&*folder).unwrap();
    server.run_extra_script(COUNT).unwrap();
    assert_eq!(lines(&server), ["1"]);
}

#[test]
fn stores_with_unusual_names_keep_apart_and_stay_in_the_folder() {
    let folder = TempFolder::new("names");
    let source = |action: &str| {
        format!(
            r#"
            for i, name in {{ "../up", "a/b", "a\\b", "A", "a", "caf\u{{e9}}", "nul", "." }} do
                local d = game:GetService("DataStoreService"):GetDataStore(name)
                {action}
            end
            "#
        )
    };
    drop(ran(&folder.options(), &source("d:SetAsync('k', i)")));
    let (_server, said) = ran(&folder.options(), &source("print((d:GetAsync('k')))"));
    assert_eq!(said, ["1", "2", "3", "4", "5", "6", "7", "8"]);
    let stored = std::fs::read_dir(&*folder).unwrap().count();
    assert_eq!(stored, 9, "eight stores and the lock");
}

const SAVES: usize = 2000;
const SAVE_BUDGET: Duration = Duration::from_millis(2000);
const LOAD_BUDGET: Duration = Duration::from_millis(1000);

fn within(took: Duration, budget: Duration) -> Result<(), String> {
    (took <= budget)
        .then_some(())
        .ok_or_else(|| format!("{took:?} is over {budget:?}"))
}

#[test]
fn saving_and_loading_stay_within_their_budget() {
    let folder = TempFolder::new("budget");
    let server = Server::new(&folder.options()).unwrap();
    let started = Instant::now();
    server
        .run_extra_script(&format!(
            "local d = game:GetService('DataStoreService'):GetDataStore('D')
            local value = {{ inventory = table.create(50, 'item'), coins = 12.5 }}
            for i = 1, {SAVES} do d:SetAsync('k' .. i, value) end"
        ))
        .unwrap();
    let saving = started.elapsed();
    drop(server);
    let started = Instant::now();
    drop(Server::new(&folder.options()).unwrap());
    let loading = started.elapsed();
    println!("{SAVES} saves in {saving:?}, loaded in {loading:?}");
    within(saving, SAVE_BUDGET).unwrap();
    within(loading, LOAD_BUDGET).unwrap();
    within(saving + SAVE_BUDGET, SAVE_BUDGET).unwrap_err();
}
