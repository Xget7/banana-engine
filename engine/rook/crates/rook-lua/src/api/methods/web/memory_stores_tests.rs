//! Isolated MemoryStoreService behavior tests (offline, deterministic clock).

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
fn hash_map_roundtrip_copy_isolation_and_pages() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local hash = service:GetHashMap("hash_main")
        print(hash:SetAsync("a", { nested = { 1, 2 }, label = "one" }, 60))
        local fetched = hash:GetAsync("a")
        print(fetched.nested[2], fetched.label)
        fetched.nested[2] = 99
        print(hash:GetAsync("a").nested[2])
        local original = { x = 1 }
        hash:SetAsync("a", original, 60)
        original.x = 2
        print(hash:GetAsync("a").x, hash:SetAsync("a", 5, 60))
        local other = service:GetHashMap("hash_other")
        other:SetAsync("a", "other", 60)
        print(hash:GetAsync("a"), other:GetAsync("a"), hash:GetAsync("missing"))

        local paged = service:GetHashMap("hash_paged")
        for i = 1, 5 do paged:SetAsync("k" .. i, i, 60) end
        local pages = paged:ListItemsAsync(2)
        print(pages.ClassName, pages.IsFinished, #pages:GetCurrentPage())
        local first = pages:GetCurrentPage()
        print(first[1].key, first[1].value, first[2].key, first[2].value)
        first[1].value = 999
        print(paged:GetAsync(first[1].key))
        pages:AdvanceToNextPageAsync()
        print(pages.IsFinished, #pages:GetCurrentPage())
        pages:AdvanceToNextPageAsync()
        print(pages.IsFinished, #pages:GetCurrentPage())
        print(pcall(pages.AdvanceToNextPageAsync, pages))
        print(pages.IsFinished, #pages:GetCurrentPage())
        paged:RemoveAsync("k1")
        print(paged:GetAsync("k1"))
        local empty = paged:ListItemsAsync(200)
        print(empty.IsFinished, #empty:GetCurrentPage())
        "#,
        0,
        &[
            "false",
            "2 one",
            "2",
            "1 true",
            "5 other",
            "MemoryStoreHashMapPages false 2",
            "k1 1 k2 2",
            "1",
            "false 2",
            "true 1",
            "false No pages to advance to",
            "true 1",
            "",
            "true 4",
        ],
    );
}

#[test]
fn hash_map_update_is_atomic_and_expiry_uses_engine_clock() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local hash = service:GetHashMap("hash_update")
        print(hash:UpdateAsync("count", function(old) return (old or 0) + 1 end, 30))
        print(hash:UpdateAsync("count", function(old) return old * 10 end, 30))
        print(hash:GetAsync("count"))

        local calls = 0
        local raced = hash:UpdateAsync("race", function(old)
            calls += 1
            print("race", calls, old)
            if calls == 1 then
                hash:SetAsync("race", 100, 30)
                return (old or 0) + 1
            end
            return old + 1
        end, 30)
        print("raced", raced, hash:GetAsync("race"), calls)

        hash:SetAsync("keep", { v = 1 }, 30)
        local cancelled = hash:UpdateAsync("keep", function(old)
            old.v = 99
            return nil
        end, 30)
        print("cancel", cancelled, hash:GetAsync("keep").v)

        local ok, err = pcall(function()
            hash:UpdateAsync("keep", function(old)
                old.v = 50
                error("boom")
            end, 30)
        end)
        print(
            "callback_error",
            ok,
            hash:GetAsync("keep").v,
            string.find(tostring(err), "TransformCallbackFailed", 1, true) ~= nil
        )

        local conflict_ok, conflict_err = pcall(function()
            hash:UpdateAsync("spin", function(old)
                hash:SetAsync("spin", (old or 0) + 1, 30)
                return 1
            end, 30)
        end)
        print(
            "conflict",
            conflict_ok,
            string.find(tostring(conflict_err), "UpdateConflict", 1, true) ~= nil
        )

        hash:SetAsync("short", "alive", 2)
        print("t0", hash:GetAsync("short"))
        task.wait(1)
        print("t1", hash:GetAsync("short"))
        task.wait(1.5)
        print("t2", hash:GetAsync("short"))
        "#,
        240,
        &[
            "1",
            "10",
            "10",
            "race 1 nil",
            "race 2 100",
            "raced 101 101 2",
            "cancel nil 1",
            "callback_error false 1 true",
            "conflict false true",
            "t0 alive",
            "t1 alive",
            "t2",
        ],
    );
}

#[test]
fn hash_map_invalid_inputs_and_limits() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local hash = service:GetHashMap("hash_invalid")
        local function check(label, fragment, f)
            local ok, e = pcall(f)
            print(label, ok, type(e) == "string" and string.find(e, fragment, 1, true) ~= nil)
        end

        check("get_missing", "Argument 1", function() hash:GetAsync() end)
        check("get_empty", "InvalidRequest", function() hash:GetAsync("") end)
        check("get_long", "128", function() hash:GetAsync(string.rep("k", 129)) end)
        check("get_type", "string", function() hash:GetAsync({}) end)

        check("set_nil", "Unable to convert value to json", function() hash:SetAsync("k", nil, 30) end)
        check("set_instance", "Unable to convert value to json", function() hash:SetAsync("k", workspace, 30) end)
        local cycle = {}
        cycle.self = cycle
        check("set_cycle", "Unable to convert value to json", function() hash:SetAsync("k", cycle, 30) end)
        check("set_large", "ItemValueSizeTooLarge", function() hash:SetAsync("k", string.rep("x", 32769), 30) end)
        check("set_exp_zero", "InvalidExpirationTime", function() hash:SetAsync("k", 1, 0) end)
        check("set_exp_neg", "InvalidExpirationTime", function() hash:SetAsync("k", 1, -1) end)
        check("set_exp_big", "InvalidExpirationTime", function() hash:SetAsync("k", 1, 3888001) end)
        check("set_exp_type", "int64", function() hash:SetAsync("k", 1, "bad") end)
        check("set_exp_missing", "Argument 3", function() hash:SetAsync("k", 1) end)

        check("update_missing", "Argument 2", function() hash:UpdateAsync("k", nil, 30) end)
        check("update_type", "Function", function() hash:UpdateAsync("k", {}, 30) end)
        check("update_bad_value", "Unable to convert value to json", function()
            hash:UpdateAsync("k", function() return workspace end, 30)
        end)
        check("update_bad_exp", "InvalidExpirationTime", function()
            hash:UpdateAsync("k", function() return 1 end, 0)
        end)

        check("remove_missing", "Argument 1", function() hash:RemoveAsync() end)
        check("remove_empty", "InvalidRequest", function() hash:RemoveAsync("") end)
        check("remove_long", "128", function() hash:RemoveAsync(string.rep("k", 129)) end)

        check("list_zero", "InvalidRequest", function() hash:ListItemsAsync(0) end)
        check("list_big", "InvalidRequest", function() hash:ListItemsAsync(201) end)
        check("list_missing", "Argument 1", function() hash:ListItemsAsync() end)
        check("list_type", "Unable to cast string to int", function() hash:ListItemsAsync("bad") end)

        print(hash:SetAsync(string.rep("k", 128), 1, 3888000), hash:GetAsync(string.rep("k", 128)))
        print(hash:SetAsync("big_ok", string.rep("x", 32760), 30), #hash:GetAsync("big_ok"))
        print(#hash:ListItemsAsync(1):GetCurrentPage())
        "#,
        0,
        &[
            "get_missing false true",
            "get_empty false true",
            "get_long false true",
            "get_type true false",
            "set_nil false true",
            "set_instance false true",
            "set_cycle false true",
            "set_large false true",
            "set_exp_zero false true",
            "set_exp_neg false true",
            "set_exp_big false true",
            "set_exp_type false true",
            "set_exp_missing false true",
            "update_missing false true",
            "update_type false true",
            "update_bad_value false true",
            "update_bad_exp false true",
            "remove_missing false true",
            "remove_empty false true",
            "remove_long false true",
            "list_zero false true",
            "list_big false true",
            "list_missing false true",
            "list_type false true",
            "false 1",
            "false 32760",
            "1",
        ],
    );
}

#[test]
fn hash_map_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "memory_guard",
        "setup",
        r#"
        memory_hash = game:GetService("MemoryStoreService"):GetHashMap("guard")
        memory_hash:SetAsync("k", 1, 30)
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "memory_guard",
        "client",
        r#"
        local calls = {
            function() game:GetService("MemoryStoreService"):GetHashMap("client") end,
            function() memory_hash:GetAsync("k") end,
            function() memory_hash:ListItemsAsync(10) end,
            function() memory_hash:RemoveAsync("k") end,
            function() memory_hash:SetAsync("k", 2, 30) end,
            function() memory_hash:UpdateAsync("k", function(v) return v end, 30) end,
        }
        for _, call in calls do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "MemoryStoreService must be called from server.", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, vec!["false true"; 6]);
}

#[test]
fn queue_priority_invisibility_retry_and_expiry() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local queue = service:GetQueue("queue_main", 2)
        local original = { n = 1 }
        queue:AddAsync(original, 30, 10)
        original.n = 9
        queue:AddAsync("high", 30, 5)
        queue:AddAsync("low2", 30, 0)
        queue:AddAsync("mid", 30, 1)
        print(queue:GetSizeAsync(), queue:GetSizeAsync(true))

        local first, id = queue:ReadAsync(2, false, 0)
        print(#(first or {}), first[1].n, first[2], type(id), #id > 0)
        first[1].n = 77
        print(queue:GetSizeAsync(), queue:GetSizeAsync(true))
        local second, id2 = queue:ReadAsync(5, false, 0)
        print(#(second or {}), second[1], second[2])
        print(queue:GetSizeAsync(), queue:GetSizeAsync(true))

        task.wait(2.1)
        local visible, id3 = queue:ReadAsync(10, false, 0)
        print("retry", #(visible or {}), visible[1].n)
        queue:RemoveAsync(id)
        task.wait(2.1)
        local again, id4 = queue:ReadAsync(10, false, 0)
        print("after_expired_remove", #(again or {}))
        queue:RemoveAsync(id4)
        print(queue:GetSizeAsync(), queue:GetSizeAsync(true))

        queue:AddAsync("expiring", 1)
        task.wait(1.1)
        print("expired_size", queue:GetSizeAsync())

        local short = service:GetQueue("queue_shared", 1)
        local long = service:GetQueue("queue_shared", 5)
        print(queue == service:GetQueue("queue_main", 2), short == long)
        long:AddAsync("shared_item", 30)
        local held, held_id = short:ReadAsync(1, false, 0)
        local hidden, hidden_id = long:ReadAsync(1, false, 0)
        print("shared", #(held or {}), held[1], #(hidden or {}))
        task.wait(1.1)
        local returned, returned_id = long:ReadAsync(1, false, 0)
        print("shared_returned", #(returned or {}), returned[1])
        long:RemoveAsync(returned_id)
        print("shared_size", long:GetSizeAsync())

        local all_or_nothing = service:GetQueue("queue_aon")
        all_or_nothing:AddAsync("one", 30)
        local none, none_id = all_or_nothing:ReadAsync(2, true, 0)
        print("aon_none", #(none or {}), none_id, all_or_nothing:GetSizeAsync(true))
        local all, all_id = all_or_nothing:ReadAsync(1, true, 0)
        print("aon_all", #(all or {}), all[1], all_or_nothing:GetSizeAsync(true))
        all_or_nothing:RemoveAsync(all_id)
        print("aon_final", all_or_nothing:GetSizeAsync())

        local waiting = service:GetQueue("queue_wait")
        task.delay(0.2, function() waiting:AddAsync("late", 30) end)
        local waited, wait_id = waiting:ReadAsync(1, false, 3)
        print("wait", #(waited or {}), waited[1], type(wait_id) == "string" and #wait_id > 0)

        local timing_out = service:GetQueue("queue_timeout")
        local empty, empty_id = timing_out:ReadAsync(1, false, 0.5)
        print("timeout", #(empty or {}), empty_id)
        "#,
        720,
        &[
            "4 4",
            "2 1 high string true",
            "4 2",
            "2 mid low2",
            "4 0",
            "retry 4 1",
            "after_expired_remove 4",
            "0 0",
            "expired_size 0",
            "true false",
            "shared 1 shared_item 0",
            "shared_returned 1 shared_item",
            "shared_size 0",
            "aon_none 0 nil 1",
            "aon_all 1 one 0",
            "aon_final 0",
            "wait 1 late true",
            "timeout 0 nil",
        ],
    );
}

#[test]
fn queue_invalid_inputs_and_limits() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local queue = service:GetQueue("queue_invalid")
        local function check(label, fragment, f)
            local ok, e = pcall(f)
            print(label, ok, type(e) == "string" and string.find(e, fragment, 1, true) ~= nil)
        end

        check("get_queue_empty", "InvalidRequest", function() service:GetQueue("") end)
        check("get_queue_nil", "Argument 1", function() service:GetQueue() end)
        check("get_queue_timeout_neg", "InvalidRequest", function() service:GetQueue("queue_bad", -1) end)
        check("get_queue_timeout_type", "Unable to cast string to int", function() service:GetQueue("queue_bad", "bad") end)

        check("add_nil", "Unable to convert value to json", function() queue:AddAsync(nil, 30) end)
        check("add_instance", "Unable to convert value to json", function() queue:AddAsync(workspace, 30) end)
        check("add_large", "ItemValueSizeTooLarge", function() queue:AddAsync(string.rep("x", 32769), 30) end)
        check("add_exp_zero", "InvalidExpirationTime", function() queue:AddAsync("v", 0) end)
        check("add_exp_neg", "InvalidExpirationTime", function() queue:AddAsync("v", -5) end)
        check("add_exp_big", "InvalidExpirationTime", function() queue:AddAsync("v", 3888001) end)
        check("add_exp_missing", "Argument 2", function() queue:AddAsync("v") end)
        check("add_priority_nan", "finite", function() queue:AddAsync("v", 30, 0 / 0) end)
        check("add_priority_inf", "finite", function() queue:AddAsync("v", 30, math.huge) end)
        check("add_priority_type", "double", function() queue:AddAsync("v", 30, "bad") end)

        check("size_type", "bool", function() queue:GetSizeAsync("bad") end)
        check("read_missing", "Argument 1", function() queue:ReadAsync() end)
        check("read_zero", "InvalidRequest", function() queue:ReadAsync(0, false, 0) end)
        check("read_big", "InvalidRequest", function() queue:ReadAsync(101, false, 0) end)
        check("read_type", "Unable to cast string to int", function() queue:ReadAsync("bad", false, 0) end)
        check("read_aon_type", "bool", function() queue:ReadAsync(1, "bad", 0) end)
        check("read_wait_neg", "InvalidRequest", function() queue:ReadAsync(1, false, -2) end)
        check("read_wait_inf", "InvalidRequest", function() queue:ReadAsync(1, false, math.huge) end)
        check("read_wait_type", "double", function() queue:ReadAsync(1, false, "bad") end)

        check("remove_missing", "Argument 1", function() queue:RemoveAsync() end)
        check("remove_type", "string", function() queue:RemoveAsync({}) end)

        queue:AddAsync(string.rep("x", 32760), 3888000)
        print(queue:GetSizeAsync(false), queue:GetSizeAsync(true))
        local items, id = queue:ReadAsync(100, false, 0)
        print(#items, #items[1], type(id) == "string" and #id > 0)
        queue:RemoveAsync("unknown-id")
        queue:RemoveAsync(id)
        print(queue:GetSizeAsync())
        "#,
        0,
        &[
            "get_queue_empty false true",
            "get_queue_nil false true",
            "get_queue_timeout_neg false true",
            "get_queue_timeout_type false true",
            "add_nil false true",
            "add_instance false true",
            "add_large false true",
            "add_exp_zero false true",
            "add_exp_neg false true",
            "add_exp_big false true",
            "add_exp_missing false true",
            "add_priority_nan false true",
            "add_priority_inf false true",
            "add_priority_type false true",
            "size_type false true",
            "read_missing false true",
            "read_zero false true",
            "read_big false true",
            "read_type false true",
            "read_aon_type false true",
            "read_wait_neg false true",
            "read_wait_inf false true",
            "read_wait_type false true",
            "remove_missing false true",
            "remove_type true false",
            "1 1",
            "1 32760 true",
            "0",
        ],
    );
}

#[test]
fn queue_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "memory_guard_queue",
        "setup",
        r#"
        memory_queue = game:GetService("MemoryStoreService"):GetQueue("guard")
        memory_queue:AddAsync("v", 30)
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "memory_guard_queue",
        "client",
        r#"
        local calls = {
            function() game:GetService("MemoryStoreService"):GetQueue("client") end,
            function() memory_queue:AddAsync("x", 30) end,
            function() memory_queue:GetSizeAsync() end,
            function() memory_queue:ReadAsync(1, false, 0) end,
            function() memory_queue:RemoveAsync("id") end,
        }
        for _, call in calls do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "MemoryStoreService must be called from server.", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, vec!["false true"; 5]);
}

#[test]
fn sorted_map_sorting_bounds_updates_and_expiry() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local map = service:GetSortedMap("sorted_order")
        local function keys(items)
            local out = {}
            for i, item in ipairs(items) do out[i] = item.key end
            return table.concat(out, ",")
        end
        local function insert(key, value, sortKey)
            local replaced = map:SetAsync(key, value, 60, sortKey)
            assert(replaced == false)
        end
        insert("player1", 1, -1)
        insert("player2", 2, 0)
        insert("player4", 4, 1)
        insert("player5", 5, 1)
        insert("player3", 3, 3.14)
        insert("player6", 6, "someString")
        insert("player0", 0, nil)
        insert("player7", 7, nil)
        print(keys(map:GetRangeAsync(Enum.SortDirection.Ascending, 200)))
        print(keys(map:GetRangeAsync(Enum.SortDirection.Descending, 3)))
        print(map:GetSizeAsync())
        local value, sortKey = map:GetAsync("player6")
        print(value, sortKey)
        local missingValue, missingSort = map:GetAsync("missing")
        print(missingValue, missingSort)

        local tableValue = { a = { 1 } }
        print(map:SetAsync("obj", tableValue, 60, "z"))
        tableValue.a[1] = 9
        local got, gotSort = map:GetAsync("obj")
        print(got.a[1], gotSort)
        got.a[1] = 8
        print(map:GetAsync("obj").a[1])

        print(map:SetAsync("player1", 11, 60, 5))
        print(map:SetAsync("player1", 12, 60))
        local overwritten, overwrittenSort = map:GetAsync("player1")
        print(overwritten, overwrittenSort == nil)

        local range = service:GetSortedMap("sorted_range")
        for i = 1, 6 do range:SetAsync("k" .. i, i, 60) end
        local lower = { key = "k2" }
        local upper = { key = "k5" }
        print(keys(range:GetRangeAsync(Enum.SortDirection.Ascending, 10, lower, upper)))
        print(keys(range:GetRangeAsync(Enum.SortDirection.Descending, 10, lower, upper)))
        print(keys(range:GetRangeAsync(Enum.SortDirection.Ascending, 1, lower, upper)))

        local sortBounds = service:GetSortedMap("sorted_sort_bounds")
        for i = 1, 5 do sortBounds:SetAsync("s" .. i, i, 60, i) end
        sortBounds:SetAsync("sText", 6, 60, "a")
        print(keys(sortBounds:GetRangeAsync(
            Enum.SortDirection.Ascending, 10, nil, { sortKey = 4 }
        )))
        print(keys(sortBounds:GetRangeAsync(
            Enum.SortDirection.Ascending, 10, { sortKey = 2 }, nil
        )))
        print(keys(sortBounds:GetRangeAsync(
            Enum.SortDirection.Ascending, 10, { key = "s4" }, nil
        )))

        local composite = service:GetSortedMap("sorted_composite")
        composite:SetAsync("a", 1, 60, 1)
        composite:SetAsync("b", 2, 60, 1)
        composite:SetAsync("c", 3, 60, 1)
        composite:SetAsync("d", 4, 60, 2)
        local page1 = composite:GetRangeAsync(Enum.SortDirection.Ascending, 2)
        print(keys(page1))
        local bound = { key = page1[2].key, sortKey = page1[2].sortKey }
        local page2 = composite:GetRangeAsync(Enum.SortDirection.Ascending, 10, bound)
        print(keys(page2))

        local updating = service:GetSortedMap("sorted_update")
        local uv, us = updating:UpdateAsync("p", function(old, oldScore)
            print("first", old, oldScore)
            return { score = (old and old.score or 0) + 1 }, 10
        end, 60)
        print(uv.score, us)
        local uv2, us2 = updating:UpdateAsync("p", function(old, oldScore)
            old.score += 5
            return old, oldScore + 1
        end, 60)
        print(uv2.score, us2)
        local cancelledValue, cancelledSort = updating:UpdateAsync("p", function(old)
            old.score = 99
            return nil
        end, 60)
        local kept = updating:GetAsync("p")
        print(cancelledValue, cancelledSort, kept.score)

        local calls = 0
        local racedValue, racedSort = updating:UpdateAsync("race", function(old, oldKey)
            calls += 1
            print("race", calls, old, oldKey)
            if calls == 1 then
                updating:SetAsync("race", 100, 60, 50)
                return 1, 1
            end
            return old + 1, oldKey + 1
        end, 60)
        print(racedValue, racedSort, calls)

        local ok, err = pcall(function()
            updating:UpdateAsync("p", function(old) error("boom") end, 60)
        end)
        print(ok, string.find(tostring(err), "TransformCallbackFailed", 1, true) ~= nil)
        local conflictOk, conflictErr = pcall(function()
            updating:UpdateAsync("spin", function(old)
                updating:SetAsync("spin", 1, 60)
                return 1
            end, 60)
        end)
        print(conflictOk, string.find(tostring(conflictErr), "UpdateConflict", 1, true) ~= nil)

        updating:SetAsync("exp", "alive", 2)
        local e0 = updating:GetAsync("exp")
        print("s0", e0)
        task.wait(1)
        local e1 = updating:GetAsync("exp")
        print("s1", e1)
        task.wait(1.5)
        local e2, e2sort = updating:GetAsync("exp")
        print("s2", e2, e2sort)
        updating:RemoveAsync("p")
        local removed, removedSort = updating:GetAsync("p")
        print("removed", removed, removedSort, updating:GetSizeAsync())
        "#,
        300,
        &[
            "player1,player2,player4,player5,player3,player6,player0,player7",
            "player7,player0,player6",
            "8",
            "6 someString",
            "nil nil",
            "false",
            "1 z",
            "1",
            "true",
            "true",
            "12 true",
            "k3,k4",
            "k4,k3",
            "k3",
            "s1,s2,s3",
            "s3,s4,s5,sText",
            "s5,sText",
            "a,b",
            "c,d",
            "first nil nil",
            "1 10",
            "6 11",
            "nil nil 6",
            "race 1 nil nil",
            "race 2 100 50",
            "101 51 2",
            "false true",
            "false true",
            "s0 alive",
            "s1 alive",
            "s2 nil nil",
            "removed nil nil 2",
        ],
    );
}

#[test]
fn sorted_map_invalid_inputs_and_limits() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local map = service:GetSortedMap("sorted_invalid")
        map:SetAsync("existing", 1, 60)
        local function check(label, fragment, f)
            local ok, e = pcall(f)
            print(label, ok, type(e) == "string" and string.find(e, fragment, 1, true) ~= nil)
        end

        check("get_missing_arg", "Argument 1", function() map:GetAsync() end)
        check("get_empty", "InvalidRequest", function() map:GetAsync("") end)
        check("get_long", "128", function() map:GetAsync(string.rep("k", 129)) end)
        check("get_type", "string", function() map:GetAsync({}) end)

        check("set_nil", "Unable to convert value to json", function() map:SetAsync("k", nil, 30) end)
        check("set_instance", "Unable to convert value to json", function() map:SetAsync("k", workspace, 30) end)
        check("set_large", "ItemValueSizeTooLarge", function() map:SetAsync("k", string.rep("x", 32769), 30) end)
        check("set_exp_zero", "InvalidExpirationTime", function() map:SetAsync("k", 1, 0) end)
        check("set_exp_big", "InvalidExpirationTime", function() map:SetAsync("k", 1, 3888001) end)
        check("set_sort_table", "Unable to convert sortKey", function() map:SetAsync("k", 1, 30, {}) end)
        check("set_sort_bool", "Unable to convert sortKey", function() map:SetAsync("k", 1, 30, true) end)
        check("set_sort_nan", "Unable to convert sortKey", function() map:SetAsync("k", 1, 30, 0 / 0) end)
        check("set_sort_long", "128", function() map:SetAsync("k", 1, 30, string.rep("s", 129)) end)

        check("update_missing_arg", "Argument 2", function() map:UpdateAsync("existing", nil, 30) end)
        check("update_type", "Function", function() map:UpdateAsync("existing", {}, 30) end)
        check("update_bad_value", "Unable to convert value to json", function()
            map:UpdateAsync("existing", function() return workspace end, 30)
        end)
        check("update_bad_sort", "Unable to convert sortKey", function()
            map:UpdateAsync("existing", function() return 1, {} end, 30)
        end)
        check("update_bad_exp", "InvalidExpirationTime", function()
            map:UpdateAsync("existing", function() return 1 end, -1)
        end)

        check("range_bad_direction", "SortDirection", function()
            map:GetRangeAsync(5, 10)
        end)
        check("range_missing_count", "Argument 2", function()
            map:GetRangeAsync(Enum.SortDirection.Ascending)
        end)
        check("range_zero", "InvalidRequest", function()
            map:GetRangeAsync(Enum.SortDirection.Ascending, 0)
        end)
        check("range_big", "InvalidRequest", function()
            map:GetRangeAsync(Enum.SortDirection.Ascending, 201)
        end)
        check("range_bound_type", "InvalidRequest", function()
            map:GetRangeAsync(Enum.SortDirection.Ascending, 10, "bad")
        end)
        check("range_bound_empty", "InvalidRequest", function()
            map:GetRangeAsync(Enum.SortDirection.Ascending, 10, {})
        end)
        check("range_bound_key_type", "InvalidRequest", function()
            map:GetRangeAsync(Enum.SortDirection.Ascending, 10, { key = 5 })
        end)
        check("range_bound_sort", "Unable to convert sortKey", function()
            map:GetRangeAsync(Enum.SortDirection.Ascending, 10, { sortKey = {} })
        end)

        check("remove_missing_arg", "Argument 1", function() map:RemoveAsync() end)
        check("remove_empty", "InvalidRequest", function() map:RemoveAsync("") end)
        check("remove_long", "128", function() map:RemoveAsync(string.rep("k", 129)) end)

        print(map:SetAsync(string.rep("k", 128), string.rep("x", 32760), 3888000, string.rep("s", 128)))
        local value, sortKey = map:GetAsync(string.rep("k", 128))
        print(#value, #sortKey)
        local range = map:GetRangeAsync(Enum.SortDirection.Descending, 200)
        print(#range, range[1].key, range[2].key == string.rep("k", 128))
        print(map:GetSizeAsync())
        "#,
        0,
        &[
            "get_missing_arg false true",
            "get_empty false true",
            "get_long false true",
            "get_type true false",
            "set_nil false true",
            "set_instance false true",
            "set_large false true",
            "set_exp_zero false true",
            "set_exp_big false true",
            "set_sort_table false true",
            "set_sort_bool false true",
            "set_sort_nan false true",
            "set_sort_long false true",
            "update_missing_arg false true",
            "update_type false true",
            "update_bad_value false true",
            "update_bad_sort false true",
            "update_bad_exp false true",
            "range_bad_direction false true",
            "range_missing_count false true",
            "range_zero false true",
            "range_big false true",
            "range_bound_type false true",
            "range_bound_empty false true",
            "range_bound_key_type false true",
            "range_bound_sort false true",
            "remove_missing_arg false true",
            "remove_empty false true",
            "remove_long false true",
            "false",
            "32760 128",
            "2 existing true",
            "2",
        ],
    );
}

#[test]
fn sorted_map_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "memory_guard_sorted",
        "setup",
        r#"
        memory_sorted = game:GetService("MemoryStoreService"):GetSortedMap("guard")
        memory_sorted:SetAsync("k", 1, 30)
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "memory_guard_sorted",
        "client",
        r#"
        local calls = {
            function() game:GetService("MemoryStoreService"):GetSortedMap("client") end,
            function() memory_sorted:GetAsync("k") end,
            function() memory_sorted:GetRangeAsync(Enum.SortDirection.Ascending, 10) end,
            function() memory_sorted:GetSizeAsync() end,
            function() memory_sorted:RemoveAsync("k") end,
            function() memory_sorted:SetAsync("k", 2, 30) end,
            function() memory_sorted:UpdateAsync("k", function(v) return v end, 30) end,
        }
        for _, call in calls do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "MemoryStoreService must be called from server.", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, vec!["false true"; 7]);
}

#[test]
fn service_getters_are_stable_and_validate_inputs() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local hash = service:GetHashMap("service_hash")
        local queue = service:GetQueue("service_queue")
        local queue5 = service:GetQueue("service_queue", 5)
        local sorted = service:GetSortedMap("service_sorted")
        print(hash.ClassName, hash.Name, hash == service:GetHashMap("service_hash"))
        print(queue.ClassName, queue.Name, queue == service:GetQueue("service_queue"), queue == queue5)
        print(sorted.ClassName, sorted.Name, sorted == service:GetSortedMap("service_sorted"))
        local function check(label, fragment, f)
            local ok, e = pcall(f)
            print(label, ok, type(e) == "string" and string.find(e, fragment, 1, true) ~= nil)
        end
        check("hash_empty", "InvalidRequest", function() service:GetHashMap("") end)
        check("queue_empty", "InvalidRequest", function() service:GetQueue("") end)
        check("sorted_empty", "InvalidRequest", function() service:GetSortedMap("") end)
        check("hash_missing", "Argument 1", function() service:GetHashMap() end)
        check("queue_missing", "Argument 1", function() service:GetQueue() end)
        check("sorted_missing", "Argument 1", function() service:GetSortedMap() end)
        check("queue_negative", "InvalidRequest", function() service:GetQueue("q", -1) end)
        check("queue_bad_timeout", "Unable to cast string to int", function() service:GetQueue("q", "bad") end)
        print("queue_zero", service:GetQueue("q0", 0) ~= nil)
        "#,
        0,
        &[
            "MemoryStoreHashMap service_hash true",
            "MemoryStoreQueue service_queue true false",
            "MemoryStoreSortedMap service_sorted true",
            "hash_empty false true",
            "queue_empty false true",
            "sorted_empty false true",
            "hash_missing false true",
            "queue_missing false true",
            "sorted_missing false true",
            "queue_negative false true",
            "queue_bad_timeout false true",
            "queue_zero true",
        ],
    );
}

#[test]
fn memory_store_state_is_shared_in_session_and_isolated_between_sessions() {
    let write = r#"
        local service = game:GetService("MemoryStoreService")
        service:GetHashMap("session_hash"):SetAsync("k", { v = 1 }, 60)
        service:GetSortedMap("session_sorted"):SetAsync("k", "sorted", 60, 5)
        service:GetQueue("session_queue"):AddAsync("queued", 60)
        service:GetDistributedCounter("session_counter"):IncrementAsync(7, 60)
        print("set")
        "#;
    let read = r#"
        local service = game:GetService("MemoryStoreService")
        local hashValue = service:GetHashMap("session_hash"):GetAsync("k")
        local sortedValue, sortKey = service:GetSortedMap("session_sorted"):GetAsync("k")
        local items = service:GetQueue("session_queue"):ReadAsync(1, false, 0)
        local counterValue = service:GetDistributedCounter("session_counter"):GetAsync()
        print(hashValue and hashValue.v, sortedValue, sortKey, items and items[1], counterValue)
        "#;
    let first = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    first.run_source("Workspace.A", write, None).unwrap();
    let wrote: Vec<String> = first.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(wrote, vec!["set"]);
    first.run_source("Workspace.B", read, None).unwrap();
    let shared: Vec<String> = first.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(shared, vec!["1 sorted 5 queued 7"]);

    let second = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    second.run_source("Workspace.C", read, None).unwrap();
    let isolated: Vec<String> = second.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(isolated, vec!["nil nil nil nil 0"]);
}

#[test]
fn pages_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "memory_guard_pages",
        "setup",
        r#"
        local hash = game:GetService("MemoryStoreService"):GetHashMap("guard_pages")
        hash:SetAsync("k", 1, 30)
        memory_pages = hash:ListItemsAsync(1)
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "memory_guard_pages",
        "client",
        r#"
        for _, call in {
            function() memory_pages:GetCurrentPage() end,
            function() memory_pages:AdvanceToNextPageAsync() end,
        } do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "MemoryStoreService must be called from server.", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, vec!["false true"; 2]);
}

#[test]
fn ordered_pages_are_independent_instances_and_preserve_snapshot_values() {
    expect(
        r#"
        local store = game:GetService("DataStoreService"):GetOrderedDataStore("Rounds")
        store:SetAsync("low", 10)
        store:SetAsync("mid", 20)
        store:SetAsync("high", 30)
        local left = store:GetSortedAsync(true, 1, 10, 20)
        local right = store:GetSortedAsync(false, 1)
        assert(left.ClassName == "DataStorePages" and left:IsA("Pages"))
        assert(left ~= right and not left.IsFinished)
        left:GetCurrentPage()[1].value = 44
        store:SetAsync("low", 40)
        assert(left:GetCurrentPage()[1].value == 10 and right:GetCurrentPage()[1].key == "high")
        left:AdvanceToNextPageAsync()
        assert(left.IsFinished and left:GetCurrentPage()[1].key == "mid")
        assert(not right.IsFinished and right:GetCurrentPage()[1].value == 30)
        local empty = store:GetSortedAsync(true, 1, 100)
        assert(empty.IsFinished and #empty:GetCurrentPage() == 0)
        for _, bad in {0, 101, -1, 0.5, math.huge} do
            assert(not pcall(function() store:GetSortedAsync(true, bad) end))
        end
        print("ok")
    "#,
        0,
        &["ok"],
    );
}

#[test]
fn page_snapshots_retire_when_handles_and_dom_references_are_gone() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Script",
        r#"
        local map = game:GetService("MemoryStoreService"):GetHashMap("Pages")
        map:SetAsync("one", { n = 1 }, 60)
        shared.keep = map:ListItemsAsync(1)
        shared.ref = Instance.new("ObjectValue")
        shared.ref.Value = map:ListItemsAsync(1)
        for _ = 1, 20 do map:ListItemsAsync(1) end
    "#,
        None,
    )
    .unwrap();
    let ids: Vec<_> = {
        let w = rt.world();
        w.dom
            .journal()
            .since(0)
            .iter()
            .filter_map(|c| match c {
                rook_dom::Change::Created(id)
                    if w.dom.class_name(*id) == "MemoryStoreHashMapPages" =>
                {
                    Some(*id)
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(ids.len(), 22);
    let collect = || {
        let mut n = 0;
        for _ in 0..3 {
            rt.lua().gc_collect().unwrap();
            let end = rt.world().dom.journal().end();
            n += rt
                .trim_journal(end)
                .iter()
                .filter(|id| ids.contains(id))
                .count();
        }
        n
    };
    assert_eq!(collect(), 20);
    rt.run_source(
        "Script",
        r#"
        assert(shared.keep:GetCurrentPage()[1].value.n == 1)
        assert(shared.ref.Value:GetCurrentPage()[1].value.n == 1)
        shared.ref.Value = nil
        shared.keep = nil
    "#,
        None,
    )
    .unwrap();
    assert_eq!(collect(), 2);
    assert!(rt.take_log().is_empty());
}

#[test]
fn distributed_counter_increments_expires_and_isolates() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local counter = service:GetDistributedCounter("counter_main")
        print(counter.ClassName, counter.Name, counter == service:GetDistributedCounter("counter_main"))
        print("initial", counter:GetAsync())
        print("inc", counter:IncrementAsync(5, 60))
        print("get", counter:GetAsync())
        print("dec", counter:IncrementAsync(-2, 60))
        local other = service:GetDistributedCounter("counter_other")
        print("other", other:GetAsync(), counter:GetAsync())
        other:IncrementAsync(10, 60)
        print("isolated", other:GetAsync(), counter:GetAsync())
        counter:IncrementAsync(1, 2)
        print("t0", counter:GetAsync())
        task.wait(1)
        print("t1", counter:GetAsync())
        task.wait(1.5)
        print("t2", counter:GetAsync())
        print("restart", counter:IncrementAsync(3, 60))
        "#,
        240,
        &[
            "MemoryStoreDistributedCounter counter_main true",
            "initial 0",
            "inc 5",
            "get 5",
            "dec 3",
            "other 0 3",
            "isolated 10 3",
            "t0 4",
            "t1 4",
            "t2 0",
            "restart 3",
        ],
    );
}

#[test]
fn distributed_counter_invalid_inputs_and_limits() {
    expect(
        r#"
        local service = game:GetService("MemoryStoreService")
        local counter = service:GetDistributedCounter("counter_invalid")
        local function check(label, fragment, f)
            local ok, e = pcall(f)
            print(label, ok, type(e) == "string" and string.find(e, fragment, 1, true) ~= nil)
        end
        check("service_empty", "InvalidRequest", function() service:GetDistributedCounter("") end)
        check("service_missing", "Argument 1", function() service:GetDistributedCounter() end)
        check("inc_missing_delta", "Argument 1", function() counter:IncrementAsync() end)
        check("inc_missing_expiration", "Argument 2", function() counter:IncrementAsync(1) end)
        check("inc_delta_type", "int64", function() counter:IncrementAsync("x", 60) end)
        check("inc_expiration_zero", "InvalidExpirationTime", function() counter:IncrementAsync(1, 0) end)
        check("inc_expiration_high", "InvalidExpirationTime", function() counter:IncrementAsync(1, 3888001) end)
        print("unchanged", counter:GetAsync())
        counter:IncrementAsync(9223372036854775807, 60)
        check("overflow", "Increment overflow", function() counter:IncrementAsync(1, 60) end)
        print("after_overflow", counter:GetAsync() > 0)
        "#,
        0,
        &[
            "service_empty false true",
            "service_missing false true",
            "inc_missing_delta false true",
            "inc_missing_expiration false true",
            "inc_delta_type false true",
            "inc_expiration_zero false true",
            "inc_expiration_high false true",
            "unchanged 0",
            "overflow false true",
            "after_overflow true",
        ],
    );
}

#[test]
fn distributed_counter_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "memory_guard_counter",
        "setup",
        r#"
        memory_counter = game:GetService("MemoryStoreService"):GetDistributedCounter("guard")
        memory_counter:IncrementAsync(1, 30)
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "memory_guard_counter",
        "client",
        r#"
        local calls = {
            function() game:GetService("MemoryStoreService"):GetDistributedCounter("client") end,
            function() memory_counter:GetAsync() end,
            function() memory_counter:IncrementAsync(1, 30) end,
        }
        for _, call in calls do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "MemoryStoreService must be called from server.", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, vec!["false true"; 3]);
}
