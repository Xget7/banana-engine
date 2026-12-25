//! Isolated DataStoreService/GlobalDataStore/DataStore/options and
//! MessagingService behavior tests (offline, deterministic scheduler clock).

use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::{Clock, Queue};
use crate::runtime::world::MessageType;

fn step(rt: &Runtime) {
    rt.world_mut().scheduler.begin_frame();
    rt.resume_due(Queue::Legacy);
    rt.resume_due(Queue::Task);
    rt.drain_deferred();
}

fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
    for _ in 0..frames {
        step(rt);
    }
    rt.take_log()
        .into_iter()
        .map(|e| match e.kind {
            MessageType::Error => format!("ERR {}", e.message),
            MessageType::Warning => format!("WARN {}", e.message),
            _ => e.message,
        })
        .collect()
}

fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

#[track_caller]
fn expect(source: &str, frames: u32, lines: &[&str]) {
    let out = run(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn service_store_identity_isolation() {
    expect(
        r#"
        local service = game:GetService("DataStoreService")
        local a = service:GetDataStore("Isolated", "alpha")
        local b = service:GetDataStore("Isolated", "beta")
        local a2 = service:GetDataStore("Isolated", "alpha")
        local g = service:GetGlobalDataStore()
        print(a == a2, a ~= b, a.ClassName, g.ClassName, g:IsA("DataStore"))
        assert(a:SetAsync("k", { n = 1 }) ~= nil)
        local av, ai = a:GetAsync("k")
        local bv, bi = b:GetAsync("k")
        print(av.n, bv, bi)
        assert(b:SetAsync("k", { n = 2 }) ~= nil)
        print(a:GetAsync("k").n, b:GetAsync("k").n)
        assert(g:SetAsync("k", "global") ~= nil)
        local gv, gi = g:GetAsync("k")
        print(gv, a:GetAsync("k").n, gi.ClassName)
        local ordered = service:GetOrderedDataStore("Isolated")
        ordered:SetAsync("k", 7)
        local ov, oi = ordered:GetAsync("k")
        print(ordered.ClassName, ov, oi)
        local v2, info = a:GetAsync("k")
        print(v2.n, type(info), info.ClassName)
        "#,
        0,
        &[
            "true true DataStore DataStore true",
            "1 nil nil",
            "1 2",
            "global 1 DataStoreKeyInfo",
            "OrderedDataStore 7 nil",
            "1 userdata DataStoreKeyInfo",
        ],
    );
}

#[test]
fn data_store_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "datastore_guard",
        "setup",
        r#"
        local service = game:GetService("DataStoreService")
        local store = service:GetDataStore("Guard")
        store:SetAsync("k", 1)
        datastore_guard_store = store
        datastore_guard_pages = store:ListKeysAsync()
        datastore_guard_options = Instance.new("DataStoreSetOptions")
        datastore_guard_keyinfo = select(2, store:GetAsync("k"))
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "datastore_guard",
        "client",
        r#"
        local service = game:GetService("DataStoreService")
        local calls = {
            function() service:GetDataStore("client") end,
            function() service:GetGlobalDataStore() end,
            function() service:GetOrderedDataStore("client") end,
            function() service:ListDataStoresAsync() end,
            function() datastore_guard_store:GetAsync("k") end,
            function() datastore_guard_store:SetAsync("k", 2) end,
            function() datastore_guard_store:UpdateAsync("k", function(v) return v end) end,
            function() datastore_guard_store:IncrementAsync("k") end,
            function() datastore_guard_store:RemoveAsync("k") end,
            function() datastore_guard_store:OnUpdate("k", function() end) end,
            function() datastore_guard_store:BatchGetAsync({"k"}) end,
            function() datastore_guard_store:GetVersionAsync("k", "v") end,
            function() datastore_guard_store:GetVersionAtTimeAsync("k", 1) end,
            function() datastore_guard_store:ListKeysAsync() end,
            function() datastore_guard_store:ListVersionsAsync("k") end,
            function() datastore_guard_store:RemoveVersionAsync("k", "v") end,
            function() datastore_guard_keyinfo:GetMetadata() end,
            function() datastore_guard_keyinfo:GetUserIds() end,
            function() datastore_guard_pages:GetCurrentPage() end,
            function() datastore_guard_pages:AdvanceToNextPageAsync() end,
        }
        for _, call in calls do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "DataStore can't be accessed from client", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, vec!["false true"; 20]);
    rt.run_source_in(
        "datastore_guard",
        "client_limit",
        r#"print(pcall(function()
            game:GetService("DataStoreService"):SetRateLimitForRequestType(Enum.DataStoreRequestType.StandardRead, 1, 0)
        end))"#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["true"]);
}

#[test]
fn refusals_use_studio_texts() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    for (client, call, expected) in [
        (
            false,
            r#"game:GetService("DataStoreService"):GetDataStore(string.rep("n", 51))"#,
            "false DataStore name is too long",
        ),
        (
            false,
            r#"game:GetService("DataStoreService"):SetRateLimitForRequestType(Enum.DataStoreRequestType.UpdateAsync, 10, 1)"#,
            "false SetRateLimitForRequestType: Does not apply to DataStoreRequestType.UpdateAsync.",
        ),
        (
            true,
            r#"game:GetService("DataStoreService"):SetRateLimitForRequestType(Enum.DataStoreRequestType.GetAsync, 100, 10)"#,
            "false SetRateLimitForRequestType: proposed base limit 100 for DataStoreRequestType.GetAsync is out of range [0, 60].",
        ),
        (
            true,
            r#"return game:GetService("DataStoreService"):GetRequestBudgetForRequestType(Enum.DataStoreRequestType.GetAsync) > 0"#,
            "true true",
        ),
        (
            true,
            r#"game:GetService("MessagingService"):PublishAsync("t", 1)"#,
            "false MessagingService can only be executed by game server",
        ),
        (
            false,
            r#"game:GetService("MessagingService"):PublishAsync(string.rep("t", 81), 1)"#,
            "false MessagingService: Topic names cannot be more than 80 characters.",
        ),
        (
            true,
            r#"game:GetService("ConfigService"):GetConfigForPlayerAsync(nil)"#,
            "false ConfigService is only available in the game server.",
        ),
        (
            false,
            r#"game:GetService("ConfigService"):GetConfigForPlayerAsync(Instance.new("Folder"))"#,
            "false Argument 1 is invalid: expected 'Player' instance type",
        ),
        (
            false,
            r#"local pages = game:GetService("MemoryStoreService"):GetHashMap("m"):ListItemsAsync(1)
            pages:AdvanceToNextPageAsync()"#,
            "false InternalError: Unknown Error.",
        ),
    ] {
        rt.world_mut().is_client = client;
        rt.take_log();
        rt.run_source(
            "Workspace.Script",
            &format!(
                r#"local ok, result = pcall(function() {call} end)
                print(ok, (string.gsub(tostring(result), "^[^ ]+:%d+: ", "")))"#
            ),
            None,
        )
        .unwrap();
        let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
        assert_eq!(out, [expected], "{call}");
    }
}

#[test]
fn list_data_stores_prefix_pages_info_and_cursor() {
    expect(
        r#"
        local service = game:GetService("DataStoreService")
        local z = service:GetDataStore("Zeta")
        local b = service:GetDataStore("Beta")
        local ba = service:GetDataStore("Beta_Alt")
        local empty = service:GetDataStore("Empty")
        assert(z:SetAsync("k", 1) ~= nil)
        assert(b:SetAsync("k", 2) ~= nil)
        assert(ba:SetAsync("k", 3) ~= nil)
        service:GetOrderedDataStore("Beta_Ordered"):SetAsync("k", 4)
        local pages = service:ListDataStoresAsync("Beta", 1)
        print(pages.ClassName, pages:IsA("Pages"), pages.IsFinished, pages.Cursor)
        local first = pages:GetCurrentPage()
        local info = first[1]
        print(#first, info.ClassName, info.DataStoreName, type(info.CreatedTime), type(info.UpdatedTime))
        print(pages.Cursor, info.CreatedTime > 0, info.UpdatedTime >= info.CreatedTime)
        local continued = service:ListDataStoresAsync("Beta", 1, pages.Cursor)
        print(#continued:GetCurrentPage(), continued:GetCurrentPage()[1].DataStoreName)
        pages:AdvanceToNextPageAsync()
        local second = pages:GetCurrentPage()
        print(pages.IsFinished, #second, second[1].DataStoreName, pages.Cursor == "")
        print(pcall(pages.AdvanceToNextPageAsync, pages))
        print(pages.IsFinished, #pages:GetCurrentPage(), pages.Cursor == "")
        local all = service:ListDataStoresAsync()
        local names = {}
        for _, item in all:GetCurrentPage() do names[#names + 1] = item.DataStoreName end
        table.sort(names)
        print(table.concat(names, ","), #names)
        local empty_pages = service:ListDataStoresAsync("Missing")
        print(empty_pages.IsFinished, #empty_pages:GetCurrentPage())
        "#,
        0,
        &[
            "DataStoreListingPages true false Beta",
            "1 DataStoreInfo Beta number number",
            "Beta true true",
            "1 Beta_Alt",
            "true 1 Beta_Alt true",
            "false No pages to advance to",
            "true 1 true",
            "Beta,Beta_Alt,Zeta 3",
            "true 0",
        ],
    );
}

#[test]
fn data_store_rate_limits_and_budgets() {
    expect(
        r#"
        local service = game:GetService("DataStoreService")
        local store = service:GetDataStore("Budget")
        local readType = Enum.DataStoreRequestType.StandardRead
        local writeType = Enum.DataStoreRequestType.StandardWrite
        local listType = Enum.DataStoreRequestType.StandardList
        local function budget(name)
            return service:GetRequestBudgetForRequestType(Enum.DataStoreRequestType[name])
        end
        print(budget("StandardRead"), budget("OrderedWrite"), budget("StandardList"), budget("OnUpdate"))
        service:SetRateLimitForRequestType(readType, 600, 0)
        service:SetRateLimitForRequestType(listType, 0, 0)
        print(budget("StandardRead"), budget("StandardList"))
        task.wait(0.5)
        print(budget("StandardRead"), budget("StandardList"))
        task.wait(1)
        print(budget("StandardRead"), budget("StandardWrite"), budget("StandardList"), budget("OnUpdate"))
        pcall(function() store:GetAsync("missing") end)
        store:SetAsync("k", 1)
        print(budget("StandardRead"), budget("StandardWrite"))
        store:OnUpdate("k", function() end):Disconnect()
        print(budget("OnUpdate"))
        print(budget("UpdateAsync") == math.min(budget("GetAsync"), budget("SetIncrementAsync")))
        local legacyRead = Enum.DataStoreRequestType.GetAsync
        local bad = {
            function() service:SetRateLimitForRequestType(Enum.DataStoreRequestType.UpdateAsync, 1, 1) end,
            function() service:SetRateLimitForRequestType(Enum.DataStoreRequestType.OnUpdate, 1, 1) end,
            function() service:SetRateLimitForRequestType(readType, -1, 0) end,
            function() service:SetRateLimitForRequestType(readType, 10001, 0) end,
            function() service:SetRateLimitForRequestType(readType, 0, 201) end,
            function() service:SetRateLimitForRequestType(legacyRead, 61, 0) end,
            function() service:SetRateLimitForRequestType(legacyRead, 0, 41) end,
            function() service:SetRateLimitForRequestType(readType, 1.5, 0) end,
            function() service:GetRequestBudgetForRequestType("bad") end,
            function() service:SetRateLimitForRequestType({}, 1, 0) end,
        }
        for _, call in ipairs(bad) do
            local passed = pcall(call)
            print("invalid", passed)
        end
        "#,
        120,
        &[
            "580 110 34 17",
            "580 34",
            "580 34",
            "590 581 0 17",
            "589 580",
            "16",
            "true",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
        ],
    );
}

#[test]
fn data_store_versions_metadata_keys_and_update_conflicts() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 3600.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local service = game:GetService("DataStoreService")
        local ds = service:GetDataStore("Versioned")
        local missing, missing_info = ds:GetAsync("k")
        print("missing", missing, missing_info)
        local setOptions = Instance.new("DataStoreSetOptions")
        setOptions:SetMetadata({ Stage = "one", Count = 2 })
        local copy = setOptions:GetMetadata()
        copy.Stage = "mutated"
        print("setmeta", setOptions:GetMetadata().Stage, setOptions:GetMetadata().Count)
        local v1 = ds:SetAsync("k", { n = 1 }, { 123, 456 }, setOptions)
        print("v1type", type(v1), #v1 > 0)
        local val, info = ds:GetAsync("k")
        print("get1", val.n, info.ClassName, info.Version == v1)
        local created = info.CreatedTime
        local updated1 = info.UpdatedTime
        local ids = info:GetUserIds()
        local meta = info:GetMetadata()
        print("info1", #ids, ids[1], ids[2], meta.Stage, meta.Count)
        meta.Stage = "x"
        ids[1] = 999
        local again = select(2, ds:GetAsync("k"))
        print("copies", again:GetMetadata().Stage, again:GetUserIds()[1])
        task.wait(0.05)
        local v2 = ds:SetAsync("k", { n = 2 })
        print("v2diff", v2 ~= v1, type(v2))
        local val2, info2 = ds:GetAsync("k")
        print("get2", val2.n, info2.Version == v2, info2.CreatedTime == created, info2.UpdatedTime > updated1, #info2:GetUserIds(), next(info2:GetMetadata()) == nil)
        local incOpt = Instance.new("DataStoreIncrementOptions")
        incOpt:SetMetadata({ Tag = "inc" })
        local incCopy = incOpt:GetMetadata()
        incCopy.Tag = "no"
        print("incmeta", incOpt:GetMetadata().Tag)
        print("inc", ds:IncrementAsync("count", 3, {}, incOpt), ds:IncrementAsync("count"))
        local countInfo = select(2, ds:GetAsync("count"))
        print("countinfo", countInfo:GetMetadata().Tag, countInfo.Version ~= nil)
        task.wait()
        local uVal, uInfo = ds:UpdateAsync("k", function(old)
            old.n += 10
            return old, { 7 }, { Update = true }
        end)
        print("update", uVal.n, uInfo:GetUserIds()[1], uInfo:GetMetadata().Update, uInfo.Version ~= v2)
        local calls = 0
        ds:UpdateAsync("conflict", function(old)
            calls += 1
            local n = old or 0
            if calls == 1 then ds:SetAsync("conflict", n + 10) end
            return n + 1
        end)
        local conflictValue = ds:GetAsync("conflict")
        print("conflict", conflictValue, calls)
        local versions = ds:ListVersionsAsync("k")
        print("versions_type", versions.ClassName, versions:IsA("Pages"), versions.IsFinished, #versions:GetCurrentPage())
        local list = versions:GetCurrentPage()
        local firstVersion = list[1]
        print("version_item", firstVersion.ClassName, firstVersion.Version == v1, type(firstVersion.CreatedTime), firstVersion.IsDeleted)
        local oldVal, oldInfo = ds:GetVersionAsync("k", v1)
        print("old_version", oldVal.n, oldInfo.Version == v1, oldInfo.CreatedTime == created)
        local desc = ds:ListVersionsAsync("k", Enum.SortDirection.Descending, nil, nil, 2)
        local descFirst = desc:GetCurrentPage()[1]
        print("desc", desc.IsFinished, #desc:GetCurrentPage(), descFirst.Version == uInfo.Version)
        desc:AdvanceToNextPageAsync()
        print("desc2", desc.IsFinished, #desc:GetCurrentPage(), desc:GetCurrentPage()[1].Version == v1)
        local at1, at1Info = ds:GetVersionAtTimeAsync("k", oldInfo.UpdatedTime)
        print("at1", at1.n, at1Info.Version == v1)
        local beforeFirst, beforeInfo = ds:GetVersionAtTimeAsync("k", 1)
        print("before_first", beforeFirst, beforeInfo)
        local badFuture = pcall(function() ds:GetVersionAtTimeAsync("k", uInfo.UpdatedTime + 11 * 60 * 1000) end)
        local badZero = pcall(function() ds:GetVersionAtTimeAsync("k", 0) end)
        print("bad_times", badFuture, badZero)
        ds:RemoveVersionAsync("k", v1)
        local removedVersion, removedVersionInfo = ds:GetVersionAsync("k", v1)
        print("removed_version", removedVersion, removedVersionInfo)
        print("still_v2", ds:GetAsync("k").n)
        local removedVal, removedInfo = ds:RemoveAsync("k")
        print("remove", removedVal.n, removedInfo.ClassName, removedInfo.Version == uInfo.Version)
        local afterVal, afterInfo = ds:GetAsync("k")
        print("after_remove", afterVal, afterInfo)
        local againVal, againInfo = ds:RemoveAsync("k")
        print("remove_again", againVal, againInfo)
        local withDeleted = ds:ListVersionsAsync("k", Enum.SortDirection.Ascending)
        local items = withDeleted:GetCurrentPage()
        print("tombstone", #items, items[#items].IsDeleted, items[#items].Version ~= nil)
        local keyStore = service:GetDataStore("Keys")
        for _, key in { "alpha", "alpine", "beta", "gamma" } do keyStore:SetAsync(key, key) end
        keyStore:RemoveAsync("beta")
        local keys = keyStore:ListKeysAsync("al", 1)
        print("keys_page", keys.ClassName, keys.IsFinished, keys.Cursor)
        local kfirst = keys:GetCurrentPage()
        print("key_item", #kfirst, kfirst[1].ClassName, kfirst[1].KeyName, keys.Cursor)
        keys:AdvanceToNextPageAsync()
        print("keys_page2", keys.IsFinished, keys:GetCurrentPage()[1].KeyName, keys.Cursor == "")
        local continuation = keyStore:ListKeysAsync("al", 1, "alpha")
        print("keys_cursor", #continuation:GetCurrentPage(), continuation:GetCurrentPage()[1].KeyName)
        local excluding = keyStore:ListKeysAsync("", 10, "", true)
        local exItems = excluding:GetCurrentPage()
        local exNames = {}
        for _, item in exItems do exNames[#exNames + 1] = item.KeyName end
        table.sort(exNames)
        print("exclude_deleted", table.concat(exNames, ","))
        local including = keyStore:ListKeysAsync("beta", 10, "", false)
        print("include_deleted", #including:GetCurrentPage(), including:GetCurrentPage()[1].KeyName)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 20),
        [
            "missing nil nil",
            "setmeta one 2",
            "v1type string true",
            "get1 1 DataStoreKeyInfo true",
            "info1 2 123 456 one 2",
            "copies one 123",
            "v2diff true string",
            "get2 2 true true true 0 true",
            "incmeta inc",
            "inc 3 4 DataStoreKeyInfo",
            "countinfo nil true",
            "update 12 7 true true",
            "conflict 11 2",
            "versions_type DataStoreVersionPages true true 3",
            "version_item DataStoreObjectVersionInfo true number false",
            "old_version 1 true true",
            "desc false 2 true",
            "desc2 true 1 true",
            "at1 1 true",
            "before_first nil nil",
            "bad_times false false",
            "removed_version nil nil",
            "still_v2 12",
            "remove 12 DataStoreKeyInfo true",
            "after_remove nil nil",
            "remove_again nil nil",
            "tombstone 3 true true",
            "keys_page DataStoreKeyPages false alpha",
            "key_item 1 DataStoreKey alpha alpha",
            "keys_page2 true alpine true",
            "keys_cursor 1 alpine",
            "exclude_deleted alpha,alpine,gamma",
            "include_deleted 1 beta",
        ]
    );
}

#[test]
fn invalid_inputs_options_scopes_and_ordered_stores() {
    expect(
        r#"
        local service = game:GetService("DataStoreService")
        local ds = service:GetDataStore("Invalid")
        local function check(label, call)
            local ok, err = pcall(call)
            print(label, ok, type(err) == "string")
        end
        check("empty_key", function() ds:SetAsync("", 1) end)
        check("long_key", function() ds:GetAsync(string.rep("k", 51)) end)
        check("bad_key_type", function() ds:GetAsync({}) end)
        check("bad_value_instance", function() ds:SetAsync("k", workspace) end)
        check("bad_value_cycle", function() local t = {} t.self = t ds:SetAsync("k", t) end)
        check("bad_value_utf8", function() ds:SetAsync("k", string.char(0xff)) end)
        check("bad_value_nan", function() ds:SetAsync("k", 0 / 0) end)
        check("bad_value_big", function() ds:SetAsync("big", string.rep("x", 4194305)) end)
        check("bad_options", function() ds:SetAsync("k", 1, {}, workspace) end)
        check("bad_get_options", function() ds:GetAsync("k", Instance.new("Part")) end)
        check("bad_delta", function() ds:IncrementAsync("k", 1.5) end)
        check("update_non_function", function() ds:UpdateAsync("k", 5) end)
        check("on_update_non_function", function() ds:OnUpdate("k", 5) end)
        check("get_version_empty", function() ds:GetVersionAsync("k", "") end)
        check("remove_version_empty", function() ds:RemoveVersionAsync("k", "") end)
        check("empty_name", function() service:GetDataStore("") end)
        check("long_name", function() service:GetDataStore(string.rep("n", 51)) end)
        check("long_scope", function() service:GetDataStore("Good", string.rep("s", 51)) end)
        check("bad_data_options", function() service:GetDataStore("Good", "global", Instance.new("Part")) end)
        local options = Instance.new("DataStoreOptions")
        options:SetExperimentalFeatures({ fast = true })
        check("experimental_bad", function() options:SetExperimentalFeatures({ fast = 1 }) end)
        check("experimental_not_table", function() options:SetExperimentalFeatures("x") end)
        check("all_scopes_scope", function()
            options.AllScopes = true
            service:GetDataStore("Good", "global", options)
        end)
        local all = service:GetDataStore("Scoped", "", options)
        all:SetAsync("gold/k", { amount = 5 })
        print("all_scope_read", all:GetAsync("gold/k").amount, service:GetDataStore("Scoped", "gold"):GetAsync("k").amount)
        local allKeys = all:ListKeysAsync()
        print("all_scope_keys", allKeys:GetCurrentPage()[1].KeyName)
        local scopedStore = service:GetDataStore("Scoped", "gold")
        local scopedKeys = scopedStore:ListKeysAsync()
        print("scoped_keys", scopedKeys:GetCurrentPage()[1].KeyName)
        check("all_scopes_key_format", function() all:SetAsync("nokey", 1) end)
        local setOpt = Instance.new("DataStoreSetOptions")
        setOpt:SetMetadata({ a = "b" })
        local copy = setOpt:GetMetadata()
        copy.a = "c"
        print("set_meta_copy", setOpt:GetMetadata().a)
        check("set_meta_nil", function() setOpt:SetMetadata(nil) end)
        check("set_meta_big", function() setOpt:SetMetadata({ big = string.rep("x", 251) }) end)
        local incOpt = Instance.new("DataStoreIncrementOptions")
        incOpt:SetMetadata({ a = 1 })
        print("inc_meta", incOpt:GetMetadata().a)
        check("inc_meta_bad", function() incOpt:SetMetadata("x") end)
        local ordered = service:GetOrderedDataStore("Ordered")
        ordered:SetAsync("a", 1)
        ordered:SetAsync("b", 2)
        local batch = ordered:BatchGetAsync({ "a", "missing", "b" })
        print("batch", batch.a.value, batch.b.value, batch.missing)
        local batch2 = ordered:BatchGetAsync({ "a" })
        batch2.a.value = 99
        local batchValue = ordered:GetAsync("a")
        print("batch_copy", batchValue)
        check("batch_empty", function() ordered:BatchGetAsync({}) end)
        local many = {}
        for i = 1, 101 do many[i] = "k" .. i end
        check("batch_many", function() ordered:BatchGetAsync(many) end)
        check("batch_not_array", function() ordered:BatchGetAsync({ a = "k" }) end)
        check("batch_not_supported", function() ds:BatchGetAsync({ "k" }) end)
        check("ordered_non_integer", function() ordered:SetAsync("k", 1.5) end)
        check("ordered_string", function() ordered:SetAsync("k", "x") end)
        check("get_sorted_page_zero", function() ordered:GetSortedAsync(false, 0) end)
        check("get_sorted_page_big", function() ordered:GetSortedAsync(false, 101) end)
        check("get_sorted_page_frac", function() ordered:GetSortedAsync(false, 0.5) end)
        check("get_sorted_bad_min", function() ordered:GetSortedAsync(false, 10, "x") end)
        check("get_sorted_minmax", function() ordered:GetSortedAsync(false, 10, 20, 10) end)
        check("get_sorted_nan", function() ordered:GetSortedAsync(false, 10, math.huge) end)
        "#,
        0,
        &[
            "empty_key false true",
            "long_key false true",
            "bad_key_type true false",
            "bad_value_instance false true",
            "bad_value_cycle false true",
            "bad_value_utf8 false true",
            "bad_value_nan false true",
            "bad_value_big false true",
            "bad_options false true",
            "bad_get_options false true",
            "bad_delta false true",
            "update_non_function false true",
            "on_update_non_function false true",
            "get_version_empty false true",
            "remove_version_empty false true",
            "empty_name false true",
            "long_name false true",
            "long_scope false true",
            "bad_data_options false true",
            "experimental_bad true false",
            "experimental_not_table false true",
            "all_scopes_scope false true",
            "all_scope_read 5 5",
            "all_scope_keys gold/k",
            "scoped_keys k",
            "all_scopes_key_format false true",
            "set_meta_copy b",
            "set_meta_nil false true",
            "set_meta_big true false",
            "inc_meta 1",
            "inc_meta_bad false true",
            "batch 1 2 nil",
            "batch_copy 1",
            "batch_empty false true",
            "batch_many false true",
            "batch_not_array false true",
            "batch_not_supported false true",
            "ordered_non_integer false true",
            "ordered_string false true",
            "get_sorted_page_zero false true",
            "get_sorted_page_big false true",
            "get_sorted_page_frac false true",
            "get_sorted_bad_min false true",
            "get_sorted_minmax false true",
            "get_sorted_nan false true",
        ],
    );
}

#[test]
fn global_data_store_on_update_connection_and_disconnect() {
    expect(
        r#"
        local ds = game:GetService("DataStoreService"):GetDataStore("Updates")
        local events = {}
        local conn = ds:OnUpdate("watched", function(value)
            events[#events + 1] = tostring(value)
            print("update_event", tostring(value))
        end)
        print("connected", conn.Connected, typeof(conn) == "RBXScriptConnection")
        ds:SetAsync("watched", 1)
        ds:IncrementAsync("watched", 4)
        ds:SetAsync("other", 9)
        ds:RemoveAsync("watched")
        conn:Disconnect()
        print("disconnected", conn.Connected)
        ds:SetAsync("watched", 5)
        print("events", #events, events[1], events[2], events[3], events[4])
        "#,
        0,
        &[
            "connected true true",
            "update_event 1",
            "update_event 5",
            "update_event nil",
            "disconnected false",
            "events 3 1 5 nil nil",
        ],
    );
}

#[test]
fn messaging_publish_subscribe_isolation_and_disconnect() {
    expect(
        r#"
        local ms = game:GetService("MessagingService")
        local received = {}
        local conn1 = ms:SubscribeAsync("topicA", function(msg)
            received[#received + 1] = { text = msg.Data.text, n = msg.Data.n }
            print("a1", msg.Data.text, type(msg.Sent), msg.Sent > 0)
            msg.Data.text = "mutated"
        end)
        local received2 = {}
        local conn2 = ms:SubscribeAsync("topicA", function(msg)
            received2[#received2 + 1] = msg.Data.text
            print("a2", msg.Data.text, msg.Data.n)
        end)
        local connB = ms:SubscribeAsync("topicB", function(msg)
            print("b", msg.Data)
        end)
        print("connected", conn1.Connected, typeof(conn1) == "RBXScriptConnection")
        ms:PublishAsync("topicA", { text = "hello", n = 1 })
        ms:PublishAsync("topicB", "other")
        print("published")
        task.wait(0.1)
        print("a_count", #received, received[1].text, received[1].n)
        conn1:Disconnect()
        connB:Disconnect()
        print("disconnected", conn1.Connected, connB.Connected)
        ms:PublishAsync("topicA", { text = "second", n = 2 })
        task.wait(0.1)
        print("final", #received, received[1].text, #received2, received2[2])
        local okEmpty, errEmpty = pcall(function() ms:PublishAsync("", 1) end)
        print("empty_topic", okEmpty, type(errEmpty) == "string")
        local bad = {
            function() ms:PublishAsync(string.rep("t", 81), 1) end,
            function() ms:SubscribeAsync("t", 5) end,
            function() ms:PublishAsync("t") end,
            function() local t = {} t.self = t ms:PublishAsync("t", t) end,
            function() ms:PublishAsync("t", string.rep("x", 1025)) end,
            function() ms:PublishAsync("t", workspace) end,
            function() ms:PublishAsync({}, 1) end,
        }
        for _, call in ipairs(bad) do
            local ok = pcall(call)
            print("invalid", ok)
        end
        "#,
        20,
        &[
            "connected true true",
            "published",
            "a1 hello number true",
            "a2 hello 1",
            "b other",
            "a_count 1 hello 1",
            "disconnected false false",
            "a2 second 2",
            "final 1 hello 2 second",
            "empty_topic false true",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid false",
            "invalid true",
        ],
    );
}

#[test]
fn messaging_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "messaging_guard",
        "setup",
        r#"
        messaging_guard_service = game:GetService("MessagingService")
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "messaging_guard",
        "client",
        r#"
        for _, call in {
            function() messaging_guard_service:PublishAsync("topic", 1) end,
            function() messaging_guard_service:SubscribeAsync("topic", function() end) end,
        } do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "can only be executed by game server", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, vec!["false true"; 2]);
}

#[test]
fn data_store_version_retention_expires_older_versions() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 86_400.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local ds = game:GetService("DataStoreService"):GetDataStore("Retention")
        local v1 = ds:SetAsync("k", 1)
        task.wait(3600)
        local v2 = ds:SetAsync("k", 2)
        print("initial", #ds:ListVersionsAsync("k"):GetCurrentPage(), v1 ~= v2)
        task.wait(31 * 86_400)
        local v3 = ds:SetAsync("k", 3)
        local versions = ds:ListVersionsAsync("k"):GetCurrentPage()
        print("after", #versions, versions[1].Version == v3)
        local old1 = ds:GetVersionAsync("k", v1)
        local old2 = ds:GetVersionAsync("k", v2)
        print("old", old1, old2)
        "#,
        None,
    )
    .unwrap();
    let out = finish(&rt, 35);
    assert_eq!(out, vec!["initial 2 true", "after 1 true", "old nil nil"]);
}

#[test]
fn data_store_page_cursors_are_collected() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local store = game:GetService("DataStoreService"):GetDataStore("CursorCleanup")
        store:SetAsync("k", 1)
        shared.keep = store:ListKeysAsync()
        shared.ref = Instance.new("ObjectValue")
        shared.ref.Value = store:ListKeysAsync()
        for _ = 1, 20 do store:ListKeysAsync() end
        "#,
        None,
    )
    .unwrap();
    let ids: Vec<_> = {
        let world = rt.world();
        world
            .dom
            .journal()
            .since(0)
            .iter()
            .filter_map(|change| match change {
                rook_dom::Change::Created(id)
                    if world.dom.class_name(*id) == "DataStoreKeyPages" =>
                {
                    Some(*id)
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(ids.len(), 22);
    let collect = || {
        let mut freed = 0;
        for _ in 0..3 {
            rt.lua().gc_collect().unwrap();
            let end = rt.world().dom.journal().end();
            freed += rt
                .trim_journal(end)
                .iter()
                .filter(|id| ids.contains(id))
                .count();
        }
        freed
    };
    assert_eq!(collect(), 20);
    rt.run_source(
        "Workspace.Script",
        r#"
        assert(shared.keep:GetCurrentPage()[1].KeyName == "k")
        assert(shared.ref.Value:GetCurrentPage()[1].KeyName == "k")
        shared.ref.Value = nil
        shared.keep = nil
        "#,
        None,
    )
    .unwrap();
    assert_eq!(collect(), 2);
    assert!(rt.take_log().is_empty());
}

const OPTION_OBJECTS: &str = r#"
    local function show(label, fn)
        local ok, value = pcall(fn)
        print(label, ok, value)
    end
    for _, class in { "DataStoreSetOptions", "DataStoreIncrementOptions" } do
        local options = Instance.new(class)
        print(class, next(options:GetMetadata()))
        options:SetMetadata({ Stage = "one", Count = 2 })
        print(options:GetMetadata().Stage, options:GetMetadata().Count)
        show("missing", function() options:SetMetadata() end)
        show("nil", function() options:SetMetadata(nil) end)
        show("string", function() options:SetMetadata("x") end)
        print("kept", options:GetMetadata().Stage)
        show("too large", function() options:SetMetadata({ big = string.rep("x", 251) }) end)
        print("replaced", options:GetMetadata().Stage, #options:GetMetadata().big)
        show("long key", function() options:SetMetadata({ [string.rep("k", 51)] = "v" }) end)
    end
    local options = Instance.new("DataStoreOptions")
    show("features", function() options:SetExperimentalFeatures({ fast = true }) end)
    show("not a boolean", function() options:SetExperimentalFeatures({ fast = 1 }) end)
    show("features missing", function() options:SetExperimentalFeatures() end)
    show("features string", function() options:SetExperimentalFeatures("x") end)
"#;

#[test]
fn option_objects_check_only_the_argument_on_the_server_and_the_client() {
    let per_class = |class: &str| {
        [
            &format!("{class} nil"),
            "one 2",
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "string false Unable to cast string to Dictionary",
            "kept one",
            "too large true nil",
            "replaced nil 251",
            "long key true nil",
        ]
        .map(str::to_owned)
    };
    let mut expected = Vec::new();
    expected.extend(per_class("DataStoreSetOptions"));
    expected.extend(per_class("DataStoreIncrementOptions"));
    expected.extend(
        [
            "features true nil",
            "not a boolean true nil",
            "features missing false Argument 1 missing or nil",
            "features string false Unable to cast string to Dictionary",
        ]
        .map(str::to_owned),
    );
    for is_client in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = is_client;
        rt.run_source("Workspace.Script", OPTION_OBJECTS, None)
            .unwrap();
        assert_eq!(finish(&rt, 0), expected, "client: {is_client}");
    }
}

#[test]
fn metadata_limits_apply_when_a_request_uses_the_options() {
    expect(
        r#"
        local store = game:GetService("DataStoreService"):GetDataStore("Limits")
        store:SetAsync("k", 1)
        local cases = {
            { big = string.rep("x", 251) },
            { [string.rep("k", 51)] = "v" },
            { a = string.rep("x", 200), b = string.rep("x", 200) },
        }
        for _, metadata in cases do
            local set = Instance.new("DataStoreSetOptions")
            set:SetMetadata(metadata)
            print(pcall(function() store:SetAsync("k", 2, {}, set) end))
            local increment = Instance.new("DataStoreIncrementOptions")
            increment:SetMetadata(metadata)
            print(pcall(function() store:IncrementAsync("k", 1, {}, increment) end))
        end
        print(store:GetAsync("k"))
        "#,
        0,
        &[
            "false AttributeSizeTooLarge: Metadata attribute size exceeds limit.",
            "false AttributeSizeTooLarge: Metadata attribute size exceeds limit.",
            "false AttributeFormatError: metadata key exceeds the 50 character limit.",
            "false AttributeFormatError: metadata key exceeds the 50 character limit.",
            "false 511: Metadata attribute size exceeds 300 bytes limit.",
            "false 511: Metadata attribute size exceeds 300 bytes limit.",
            "1 DataStoreKeyInfo",
        ],
    );
}

#[test]
fn storage_calls_return_as_many_values_as_studio_does() {
    expect(
        r##"
        local stores = game:GetService("DataStoreService")
        local memory = game:GetService("MemoryStoreService")
        local data, ordered = stores:GetDataStore("counts"), stores:GetOrderedDataStore("counts")
        local hash, sorted, queue = memory:GetHashMap("counts"), memory:GetSortedMap("counts"), memory:GetQueue("counts")
        local function count(...) return select("#", ...) end
        print(count(data:GetAsync("k")), count(data:RemoveAsync("k")), count(data:GetVersionAtTimeAsync("k", 1000)))
        print(count(data:IncrementAsync("k")), count(data:GetAsync("k")), count(data:RemoveAsync("k")))
        print(count(ordered:SetAsync("k", 1)), count(ordered:GetAsync("k")), count(ordered:IncrementAsync("k")))
        print(count(ordered:UpdateAsync("k", function(v) return v end)), count(ordered:RemoveAsync("k")))
        print(count(hash:GetAsync("k")), count(sorted:GetAsync("k")), count(queue:ReadAsync(1, false, 0)))
        "##,
        0,
        &["0 0 0", "2 2 2", "0 1 1", "1 1", "0 2 0"],
    );
}

#[test]
fn storage_names_and_limits_studio_accepts_or_refuses() {
    expect(
        r#"
        local stores = game:GetService("DataStoreService")
        local memory = game:GetService("MemoryStoreService")
        local data = stores:GetDataStore("limits")
        local calls = {
            function() stores:GetDataStore("") end,
            function() stores:GetDataStore("limits", string.rep("s", 51)) end,
            function() data:ListKeysAsync("", -1) end,
            function() data:ListVersionsAsync("k", Enum.SortDirection.Ascending, nil, nil, -1) end,
            function() stores:ListDataStoresAsync("", -1) end,
            function() memory:GetHashMap("") end,
            function() memory:GetSortedMap("") end,
            function() memory:GetQueue("", -1) end,
            function() memory:GetHashMap("limits"):SetAsync("k", 1, 0) end,
            function() memory:GetQueue("limits"):AddAsync(1, 0) end,
        }
        for _, call in calls do
            local ok, problem = pcall(call)
            print(ok and "ok" or problem)
        end
        "#,
        0,
        &[
            "DataStore name can't be empty string",
            "DataStore scope is too long",
            "ok",
            "ok",
            "ok",
            "ok",
            "ok",
            "ok",
            "ok",
            "ok",
        ],
    );
}

#[test]
fn update_async_cancel_error_and_yield_return_what_studio_does() {
    expect(
        r##"
        local data = game:GetService("DataStoreService"):GetDataStore("updates")
        local memory = game:GetService("MemoryStoreService")
        local hash, sorted = memory:GetHashMap("updates"), memory:GetSortedMap("updates")
        data:SetAsync("k", 1)
        hash:SetAsync("k", 1, 60)
        sorted:SetAsync("k", 1, 60)
        local transforms = {
            function() return nil end,
            function() error("stop") end,
            function(old) task.wait() return old end,
        }
        local function show(ok, ...)
            local out = { tostring(ok), select("#", ...) }
            for index = 1, select("#", ...) do
                table.insert(out, (string.gsub(tostring((select(index, ...))), "^.-:%d+: ", "")))
            end
            return table.concat(out, " ")
        end
        for _, transform in transforms do
            print("data", show(pcall(data.UpdateAsync, data, "k", transform)))
            print("hash", show(pcall(hash.UpdateAsync, hash, "k", transform, 60)))
            print("sorted", show(pcall(sorted.UpdateAsync, sorted, "k", transform, 60)))
        end
        "##,
        6,
        &[
            "data true 1 nil",
            "hash true 0",
            "sorted true 2 nil nil",
            "ERR Workspace.Script:10: stop",
            "data true 0",
            "hash false 1 TransformCallbackFailed: Failed to invoke transformation function.",
            "sorted false 1 TransformCallbackFailed: Failed to invoke transformation function.",
            "ERR attempt to yield across metamethod/C-call boundary",
            "data true 0",
            "hash true 1 1",
            "sorted true 2 1 nil",
        ],
    );
}

#[test]
fn a_key_keeps_one_version_per_hour() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 3600.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r##"
        local ds = game:GetService("DataStoreService"):GetDataStore("Hours")
        local function values()
            local out = {}
            for _, version in ds:ListVersionsAsync("k"):GetCurrentPage() do
                table.insert(out, version.IsDeleted and "deleted" or tostring(ds:GetVersionAsync("k", version.Version)))
            end
            return table.concat(out, ",")
        end
        local first = ds:SetAsync("k", 1)
        ds:IncrementAsync("k", 3)
        print(values(), select("#", ds:GetVersionAsync("k", first)))
        ds:RemoveAsync("k")
        print(values())
        ds:SetAsync("k", 10)
        ds:SetAsync("k", 20)
        print(values())
        task.wait()
        ds:SetAsync("k", 30)
        print(values())
        for _, call in { ds.GetVersionAsync, ds.RemoveVersionAsync } do
            print((select(2, pcall(call, ds, "k", "none"))))
        end
        "##,
        None,
    )
    .unwrap();
    let refused = "502: API Services rejected request with error. Error code: 25 Reason: The provided version is not valid.";
    assert_eq!(
        finish(&rt, 3),
        ["4 0", "4,deleted", "4,20", "4,20,30", refused, refused]
    );
}

#[test]
fn storage_refusals_use_the_published_place_texts() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let setup = r#"
        local stores = game:GetService("DataStoreService")
        local memory = game:GetService("MemoryStoreService")
        shared.data = stores:GetDataStore("refusals")
        shared.ordered = stores:GetOrderedDataStore("refusals")
        shared.hash = memory:GetHashMap("refusals")
        shared.queue = memory:GetQueue("refusals")
        shared.sorted = memory:GetSortedMap("refusals")
        shared.messages = game:GetService("MessagingService")
    "#;
    rt.run_source("Workspace.Setup", setup, None).unwrap();
    let not_text = "Data stores can only accept valid UTF-8 characters.";
    let publish = "MessagingService:PublishAsync():";
    for (call, expected) in [
        ("shared.data:SetAsync('', 1)", "101: Key name can't be empty.".to_owned()),
        (
            "shared.data:SetAsync(string.rep('k', 51), 1)",
            "102: Key name exceeds the 50 character limit.".into(),
        ),
        ("shared.ordered:SetAsync('k', 'x')", "103: string is not allowed in data stores.".into()),
        (
            "shared.data:SetAsync('k', print)",
            format!("104: Cannot store Function in data store. {not_text}"),
        ),
        (
            "local o = Instance.new('DataStoreSetOptions') o:SetMetadata({tag = string.rep('x', 301)}) shared.data:SetAsync('k', 1, {}, o)",
            "511: Metadata attribute size exceeds 300 bytes limit.".into(),
        ),
        (
            "shared.data:BatchGetAsync({'k'})",
            r#"{"errorType":"BatchGetUnsupportedOperation","errorMessage":"BatchGetAsync is not supported.","callbackMessage":"BatchGetAsync is not supported."}"#.into(),
        ),
        (
            "shared.ordered:BatchGetAsync({})",
            "OrderedDataStore BatchGetAsync keys array cannot be empty.".into(),
        ),
        (
            "shared.ordered:BatchGetAsync(table.create(101, 'k'))",
            "OrderedDataStore BatchGetAsync exceeded the 100 key limit.".into(),
        ),
        (
            "shared.hash:ListItemsAsync(0)",
            "InvalidExpirationTime: The field 'expiration' time must be between 0 and 3,888,000.".into(),
        ),
        (
            "shared.hash:ListItemsAsync(201)",
            "InvalidParameter: The field count must be between 1 and 200.".into(),
        ),
        (
            "shared.queue:ReadAsync(101)",
            "InvalidParameter: The field count must be between 1 and 100.".into(),
        ),
        (
            "shared.sorted:GetRangeAsync(Enum.SortDirection.Ascending, 0)",
            "InvalidRequest: Invalid value for max number of items to get.".into(),
        ),
        (
            "shared.sorted:GetRangeAsync(Enum.SortDirection.Ascending, 1, {})",
            "InternalError: Unknown Error.".into(),
        ),
        (
            "shared.hash:GetAsync(string.rep('k', 129))",
            "InvalidParameter: The provided key is not valid.".into(),
        ),
        (
            "shared.sorted:SetAsync('k', 1, 60, string.rep('s', 129))",
            "InvalidParameter: The provided parameter is not valid.".into(),
        ),
        (
            "shared.hash:SetAsync('k', string.rep('x', 33000), 60)",
            "ItemValueSizeTooLarge: The item value size is too large.".into(),
        ),
        (
            "shared.messages:PublishAsync('', 1)",
            "MessagingService: Topic names cannot be empty.".into(),
        ),
        (
            "shared.messages:PublishAsync('t', print)",
            format!("{publish} Cannot publish message, can only accept valid UTF-8 characters."),
        ),
        (
            "shared.messages:PublishAsync('t', string.rep('x', 2000))",
            format!("{publish} Cannot publish, data exceeded 1kb"),
        ),
    ] {
        let source = format!("print((select(2, pcall(function() {call} end))))");
        rt.run_source("Workspace.Script", &source, None).unwrap();
        let said = finish(&rt, 1).join("\n");
        assert!(said.ends_with(&expected), "{call}: {said}");
    }
    let counter = "print((select(2, pcall(function() game:GetService('MemoryStoreService'):GetDistributedCounter('a') end))))";
    for client in [false, true] {
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", counter, None).unwrap();
        let said = finish(&rt, 1).join("\n");
        assert!(
            said.ends_with("MemoryStoreDistributedCounter is not enabled."),
            "{said}"
        );
    }
    for name in ["GetHashMap", "GetQueue", "GetSortedMap"] {
        let source = format!(
            "print((select(2, pcall(function() game:GetService('MemoryStoreService'):{name}('a') end))))"
        );
        rt.run_source("Workspace.Script", &source, None).unwrap();
        let said = finish(&rt, 1).join("\n");
        assert!(
            said.ends_with("MemoryStoreService must be called from a Server."),
            "{said}"
        );
    }
}

#[test]
fn a_sorted_map_bound_places_a_missing_sort_key_last() {
    expect(
        r#"
        local sorted = game:GetService("MemoryStoreService"):GetSortedMap("bounds")
        sorted:SetAsync("a", 1, 60, 2)
        sorted:SetAsync("b", 2, 60, 1)
        sorted:SetAsync("c", 3, 60, "t")
        sorted:SetAsync("d", 4, 60)
        local function range(lower, upper)
            local out = {}
            for _, item in sorted:GetRangeAsync(Enum.SortDirection.Ascending, 10, lower, upper) do
                table.insert(out, item.key)
            end
            print(table.concat(out, ","))
        end
        range({ key = "a" })
        range(nil, { key = "d" })
        "#,
        0,
        &["d", "b,a,c"],
    );
}
