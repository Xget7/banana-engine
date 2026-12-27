use crate::SERVICES;
use crate::tests::*;

fn expect_core(source: &str, lines: &[&str]) {
    let out = run_core(source, 0);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn stats_internal_members_are_denied_to_game_scripts() {
    expect(
        r#"
        local stats = game:GetService("Stats")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("names", function() return stats:GetMemoryCategoryNames() end)
        report("all", function() return stats:GetMemoryUsageMbAllCategories() end)
        report("quality", function() return stats:GetHarmonyQualityLevel() end)
        report("set", function() return stats:SetHarmonyMemoryTarget(64) end)
        report("reset", function() return stats:ResetHarmonyMemoryTarget() end)
        "#,
        0,
        &[
            "names false The current thread cannot call 'GetMemoryCategoryNames' (lacking capability InternalTest)",
            "all false The current thread cannot call 'GetMemoryUsageMbAllCategories' (lacking capability InternalTest)",
            "quality false The current thread cannot call 'GetHarmonyQualityLevel' (lacking capability InternalTest)",
            "set false The current thread cannot call 'SetHarmonyMemoryTarget' (lacking capability InternalTest)",
            "reset false The current thread cannot call 'ResetHarmonyMemoryTarget' (lacking capability InternalTest)",
        ],
    );
}

#[test]
fn stats_memory_values_come_from_the_runtime() {
    expect_core(
        r#"
        local stats = game:GetService("Stats")
        print("enabled", stats.MemoryTrackingEnabled)
        local names = stats:GetMemoryCategoryNames()
        local values = stats:GetMemoryUsageMbAllCategories()
        print("aligned", #names == #values and #names >= 1)
        local sum = 0
        local finite = true
        for i = 1, #values do
            sum += values[i]
            finite = finite and values[i] >= 0 and values[i] < math.huge
        end
        local total = stats:GetTotalMemoryUsageMb()
        print("finite", finite and total > 0 and total < math.huge)
        print("sum matches total", math.abs(sum - total) <= 0.5)
        local heap = stats:GetMemoryUsageMbForTag(Enum.DeveloperMemoryTag.LuaHeap)
        print("heap tracked", table.find(names, "LuaHeap") ~= nil, heap > 0)
        local internal = stats:GetMemoryUsageMbForTag(Enum.DeveloperMemoryTag.Internal)
        print("internal", internal >= 0)
        print("untracked", stats:GetMemoryUsageMbForTag(Enum.DeveloperMemoryTag.Script))
        "#,
        &[
            "enabled true",
            "aligned true",
            "finite true",
            "sum matches total true",
            "heap tracked true true",
            "internal true",
            "untracked 0",
        ],
    );
}

#[test]
fn stats_lua_heap_follows_a_controlled_allocation() {
    expect(
        r#"
        local stats = game:GetService("Stats")
        local before = stats:GetMemoryUsageMbForTag(Enum.DeveloperMemoryTag.LuaHeap)
        local held = {}
        for i = 1, 20000 do
            held[i] = { i, tostring(i), string.rep("x", 100) }
        end
        local after = stats:GetMemoryUsageMbForTag(Enum.DeveloperMemoryTag.LuaHeap)
        print("grew", after > before, #held)
        "#,
        0,
        &["grew true 20000"],
    );
}

#[test]
fn stats_harmony_target_changes_the_measured_quality() {
    expect_core(
        r##"
        local stats = game:GetService("Stats")
        print("initial", stats:GetHarmonyQualityLevel())
        print("reset without set", select("#", stats:ResetHarmonyMemoryTarget()))
        local heap = stats:GetMemoryUsageMbForTag(Enum.DeveloperMemoryTag.LuaHeap)
        stats:SetHarmonyMemoryTarget(math.ceil(heap) + 64)
        local reduced = stats:GetHarmonyQualityLevel()
        print("reduced", reduced < 100, reduced >= 0)
        stats:SetHarmonyMemoryTarget(4096)
        print("raised", stats:GetHarmonyQualityLevel() >= reduced)
        print("reset", select("#", stats:ResetHarmonyMemoryTarget()))
        print("restored", stats:GetHarmonyQualityLevel())
        "##,
        &[
            "initial 100",
            "reset without set 0",
            "reduced true true",
            "raised true",
            "reset 0",
            "restored 100",
        ],
    );
}

#[test]
fn stats_harmony_target_limits_the_lua_heap() {
    expect_core(
        r##"
        local stats = game:GetService("Stats")
        local heap = stats:GetMemoryUsageMbForTag(Enum.DeveloperMemoryTag.LuaHeap)
        stats:SetHarmonyMemoryTarget(math.ceil(heap) + 2)
        local ok = pcall(function() return #string.rep("x", 8 * 1024 * 1024) end)
        stats:ResetHarmonyMemoryTarget()
        print("limited", ok)
        print("restored", #string.rep("x", 8 * 1024 * 1024))
        "##,
        &["limited false", "restored 8388608"],
    );
}

#[test]
fn stats_harmony_arguments_are_checked() {
    expect_core(
        r#"
        local stats = game:GetService("Stats")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("missing target", function() stats:SetHarmonyMemoryTarget() end)
        report("table target", function() stats:SetHarmonyMemoryTarget({}) end)
        report("zero target", function() stats:SetHarmonyMemoryTarget(0) end)
        report("negative target", function() stats:SetHarmonyMemoryTarget(-5) end)
        report("missing tag", function() stats:GetMemoryUsageMbForTag() end)
        report("bad tag", function() stats:GetMemoryUsageMbForTag("Nope") end)
        report("other enum", function() stats:GetMemoryUsageMbForTag(Enum.Material.Wood) end)
        report("wrong caller", function() stats.GetMemoryUsageMbForTag(workspace) end)
        "#,
        &[
            "missing target false Argument 1 missing or nil",
            "table target false Unable to cast Array to int",
            "zero target false targetMB must be a positive whole number of megabytes",
            "negative target false targetMB must be a positive whole number of megabytes",
            "missing tag false Argument 1 missing or nil",
            "bad tag false Unable to cast string to DeveloperMemoryTag",
            "other enum false Unable to cast Material to DeveloperMemoryTag",
            "wrong caller false Expected ':' not '.' calling member function GetMemoryUsageMbForTag",
        ],
    );
}

#[test]
fn stats_harmony_state_is_isolated_between_runtimes() {
    let first = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let second = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();

    first
        .run_source_in(
            "CommandBar",
            "CommandBar",
            r#"
            local stats = game:GetService("Stats")
            stats:SetHarmonyMemoryTarget(4096)
            print("first set", stats:GetHarmonyQualityLevel())
            "#,
        )
        .unwrap();
    second
        .run_source_in(
            "CommandBar",
            "CommandBar",
            r#"
            local stats = game:GetService("Stats")
            print("second initial", stats:GetHarmonyQualityLevel())
            stats:ResetHarmonyMemoryTarget()
            print("second reset", stats:GetHarmonyQualityLevel())
            "#,
        )
        .unwrap();

    assert_eq!(
        first.world().area[SERVICES].stats.harmony_target,
        Some(4096)
    );
    assert_eq!(first.world().area[SERVICES].stats.saved_limit, Some(0));
    assert_eq!(second.world().area[SERVICES].stats.harmony_target, None);
    assert_eq!(second.world().area[SERVICES].stats.saved_limit, None);

    first
        .run_source_in(
            "CommandBar",
            "CommandBar",
            r#"
            local stats = game:GetService("Stats")
            stats:SetHarmonyMemoryTarget(2048)
            stats:ResetHarmonyMemoryTarget()
            print("first reset", stats:GetHarmonyQualityLevel())
            "#,
        )
        .unwrap();

    assert_eq!(first.world().area[SERVICES].stats.harmony_target, None);
    assert_eq!(first.world().area[SERVICES].stats.saved_limit, None);

    let out: Vec<String> = second.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["second initial 100", "second reset 100"]);
}
