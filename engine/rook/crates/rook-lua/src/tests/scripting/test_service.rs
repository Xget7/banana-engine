use crate::tests::*;

fn normalize(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .map(|line| match line.rfind(" in ") {
            Some(at) if line.ends_with("ms") => format!("{} in Xms", &line[..at]),
            _ => line,
        })
        .collect()
}

#[track_caller]
fn expect_tests(source: &str, frames: u32, lines: &[&str]) {
    let out = normalize(run(source, frames));
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn test_service_registers_lists_and_runs() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        print(ts.ClassName, ts.Enabled, ts.TestCount)
        local a = ts:RegisterTest("adds", function(test)
            test:Check(1 + 1, 2)
            test:Check("a", "b", "letters differ")
        end)
        print(a.ClassName, a.TestName, a.SuiteName, a.TimeoutSec, a.TestId)
        local suite = ts:RegisterSuite("Math", { Tags = { "math" }, TimeoutSec = 10 })
        print(suite.ClassName, suite.SuiteName, suite.TimeoutSec, table.concat(suite:GetTestTags(), ","))
        local b = suite:RegisterTest("multiplies", function(test)
            test:Check(2 * 3, 6)
        end)
        print(b.SuiteName, b.TimeoutSec, table.concat(b:GetTestTags(), ","))
        print(ts.TestCount, #ts:ListTests())
        local result = ts:RunTestsAsync()
        print(result.ClassName, result.Status.Name, result.Total, result.Passed, result.Failed, result.Skipped)
        for _, r in result:GetTests() do
            print(r.TestId, r.Status.Name, r.PassedChecks, r.FailedChecks, r.UncaughtError == "")
            for _, f in r:GetFailures() do
                print(f.Message, f.Matcher, f:GetActual(), f:GetExpected(), f.Line > 0, f.StackTrace == "")
              end
        end
        print(ts.TestCount)
        "#,
        60,
        &[
            "TestService true 0",
            "TestCase adds Default 30 Default/adds",
            "TestSuite Math 10 math",
            "Math 10 math",
            "2 2",
            "1 passed, 1 failed, 0 skipped (2 total) in Xms",
            "Default/adds: letters differ",
            "TestRunResult Fail 2 1 1 0",
            "Default/adds Fail 1 1 true",
            "letters differ equal a b true true",
            "Math/multiplies Pass 1 0 true",
            "2",
        ],
    );
}

#[test]
fn test_service_propagates_skip_require_and_errors() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("skips", function(test, ctx) ctx:Skip("not here") end)
        ts:RegisterTest("requires", function(test)
            test:Require(1, 2, "must match")
            test:Check(true, true)
        end)
        ts:RegisterTest("throws", function(test) error("boom", 0) end)
        ts:RegisterTest("after", function(test) test:Check(1, 1) end)
        local result = ts:RunTestsAsync()
        print(result.Status.Name, result.Passed, result.Failed, result.Skipped, result.Total)
        for _, r in result:GetTests() do
            print(r.TestName, r.Status.Name, r.UncaughtError == "", r.UncaughtError:find("boom") ~= nil, r.PassedChecks, r.FailedChecks)
        end
        "#,
        60,
        &[
            "1 passed, 2 failed, 1 skipped (4 total) in Xms",
            "Default/requires: must match",
            "Default/throws: boom",
            "Fail 1 2 1 4",
            "skips Skipped true false 0 0",
            "requires Fail true false 0 1",
            "throws Fail false true 0 0",
            "after Pass true false 1 0",
        ],
    );
}

#[test]
fn test_service_filters_a_run() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local suite = ts:RegisterSuite("Door", { Tags = { "gameplay" } })
        suite:RegisterTest("opens", function() end, { Tags = { "slow" } })
        ts:RegisterTest("other", function() end)
        local function run_filter(filter)
            local result = ts:RunTestsAsync(filter)
            return result.Total, result.Status.Name
        end
        print(run_filter({ Suite = "Door" }))
        print(run_filter({ IncludeTags = { "slow" } }))
        print(run_filter({ NamePattern = "the" }))
        print(run_filter({ TestId = "Default/other" }))
        print(run_filter({ Suite = "Nope" }))
        print(run_filter({ IncludeTags = { "gameplay" }, NamePattern = "open" }))
        "#,
        60,
        &[
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 Pass",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 Pass",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 Pass",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 Pass",
            "0 passed, 0 failed, 0 skipped (0 total) in Xms",
            "0 NoTests",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 Pass",
        ],
    );
}

#[test]
fn test_service_validates_registration_and_filters() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("empty suite", function() ts:RegisterSuite("") end)
        report("bad tags", function() ts:RegisterSuite("S", { Tags = { 1 } }) end)
        report("dict tags", function() ts:RegisterSuite("S", { Tags = { A = "a" } }) end)
        report("bad timeout", function() ts:RegisterSuite("S", { TimeoutSec = -1 }) end)
        report("string timeout", function() ts:RegisterSuite("S", { TimeoutSec = "10" }) end)
        report("empty test", function() ts:RegisterTest("", function() end) end)
        report("missing callback", function() ts:RegisterTest("t") end)
        report("bad callback", function() ts:RegisterTest("t", 1) end)
        ts:RegisterTest("dup", function() end)
        report("duplicate", function() ts:RegisterTest("dup", function() end) end)
        report("unknown filter", function() ts:RunTestsAsync({ Nope = 1 }) end)
        report("empty suite filter", function() ts:RunTestsAsync({ Suite = "" }) end)
        report("empty tags filter", function() ts:RunTestsAsync({ IncludeTags = {} }) end)
        report("bad tags filter", function() ts:RunTestsAsync({ IncludeTags = { 1 } }) end)
        report("bad test id filter", function() ts:RunTestsAsync({ TestId = 5 }) end)
        report("filter not a table", function() ts:RunTestsAsync("x") end)
        "#,
        60,
        &[
            "empty suite false TestService:RegisterSuite: the suite name must not be empty.",
            "bad tags false TestService registration: every entry in 'Tags' must be a string.",
            "dict tags false Tags must be an array of strings",
            "bad timeout false TestService registration: 'TimeoutSec' must be from 0 to 86400 seconds (0 means TestService sets no timeout; the place's script timeout still applies).",
            "string timeout false TimeoutSec must be a number from 0 to 86400",
            "empty test false RegisterTest: the test name must not be empty.",
            "missing callback false Argument 2 missing or nil",
            "bad callback false Unable to cast double to Function",
            "duplicate false RegisterTest: duplicate TestId 'Default/dup'",
            "unknown filter false TestService:RunTestsAsync: unknown filter field 'Nope'. Valid fields: Suite, TestId, NamePattern, IncludeTags.",
            "empty suite filter false TestService:RunTestsAsync: filter field 'Suite' must not be empty.",
            "empty tags filter false TestService:RunTestsAsync: filter field 'IncludeTags' must not be empty.",
            "bad tags filter false TestService:RunTestsAsync: every entry in filter 'IncludeTags' must be a string.",
            "bad test id filter false TestService:RunTestsAsync: filter field 'TestId' must be a string.",
            "filter not a table false Unable to cast string to Dictionary",
        ],
    );
}

#[test]
fn test_service_suite_reuse_and_reset() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local suite = ts:RegisterSuite("Door", { Tags = { "a", "b" }, TimeoutSec = 5 })
        local again = ts:RegisterSuite("Door")
        print(suite == again)
        local ok, err = pcall(function()
            ts:RegisterSuite("Door", { Tags = { "b", "a" }, TimeoutSec = 5 })
        end)
        print(ok)
        ok, err = pcall(function() ts:RegisterSuite("Door", { Tags = { "a" } }) end)
        print(ok, err)
        ts:RegisterTest("kept", function() end)
        ts:ResetTestRegistry()
        print(#ts:ListTests(), ts.TestCount)
        local held = suite:RegisterTest("after reset", function(test) test:Check(1, 1) end)
        print(held.SuiteName, #ts:ListTests())
        local fresh = ts:RegisterSuite("Door")
        print(fresh ~= suite, fresh.SuiteName)
        local result = ts:RunTestsAsync({ Suite = "Door" })
        print(result.Total, result.Passed)
        "#,
        60,
        &[
            "true",
            "true",
            "false TestService:RegisterSuite('Door') was already registered with different options.",
            "0 0",
            "Door 1",
            "true Door",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 1",
        ],
    );
}

#[test]
fn test_service_times_out_a_yielding_test() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("hangs", function(test) task.wait(1) end, { TimeoutSec = 0.05 })
        ts:RegisterTest("next", function(test) test:Check(true, true) end)
        ts:RegisterTest("no timeout", function(test)
            task.wait(0.1)
            test:Check(1, 1)
        end, { TimeoutSec = 0 })
        local result = ts:RunTestsAsync()
        print(result.Status.Name, result.Failed, result.Passed)
        local hung = result:GetTests()[1]
        print(hung.Status.Name, hung.UncaughtError)
        print(result:GetTests()[2].Status.Name, result:GetTests()[3].Status.Name)
        "#,
        60,
        &[
            "2 passed, 1 failed, 0 skipped (3 total) in Xms",
            "Default/hangs: Test timed out after 0.05 seconds",
            "Fail 1 2",
            "TimedOut ",
            "Pass Pass",
        ],
    );
}

#[test]
fn test_service_registries_are_isolated_between_runtimes() {
    let source = r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("one", function() end)
        print(#ts:ListTests())
    "#;
    expect_tests(source, 1, &["1"]);
    expect_tests(source, 1, &["1"]);
}

#[test]
fn test_service_failure_source_is_the_running_script() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let ws = rt.world_mut().dom.get_service("Workspace").unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    rt.world_mut()
        .dom
        .set_name(script, "TestRunner".to_owned())
        .unwrap();
    rt.world_mut().dom.set_parent(script, Some(ws)).unwrap();
    let source = r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("fails", function(test) test:Check(1, 2, "nope") end)
        local result = ts:RunTestsAsync()
        local failure = result:GetTests()[1]:GetFailures()[1]
        print(failure:GetSource() == script, failure.Line > 0)
    "#;
    rt.world_mut()
        .dom
        .set_property_by_name(script, "Source", rook_types::Value::String(source.into()))
        .unwrap();
    assert!(rt.run_script(script));
    for _ in 0..10 {
        step(&rt);
    }
    let log: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert!(log.contains(&"true true".to_owned()), "{log:?}");
}

#[test]
fn test_failure_source_follows_identity_not_the_script_name() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let ws = rt.world_mut().dom.get_service("Workspace").unwrap();
    let source = r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest(script:GetAttribute("Test"), function(test)
            test:Check(1, 2, "nope")
        end)
        local result = ts:RunTestsAsync()
        for _, failure in result:GetTests()[#result:GetTests()]:GetFailures() do
            print(script:GetAttribute("Test"), failure:GetSource() == script)
        end
    "#;
    let scripts: Vec<_> = [("Foo.Bar", "dotted"), ("Twin", "first"), ("Twin", "second")]
        .into_iter()
        .map(|(name, test)| {
            let mut world = rt.world_mut();
            let script = world.dom.create_by_name("Script").unwrap();
            world.dom.set_name(script, name.to_owned()).unwrap();
            world.dom.set_parent(script, Some(ws)).unwrap();
            world
                .dom
                .set_property_by_name(script, "Source", rook_types::Value::String(source.into()))
                .unwrap();
            world
                .dom
                .set_attribute(script, "Test", Some(rook_types::Value::String(test.into())))
                .unwrap();
            script
        })
        .collect();
    for script in scripts {
        assert!(rt.run_script(script));
        for _ in 0..10 {
            step(&rt);
        }
    }
    let log: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    for test in ["dotted", "first", "second"] {
        let found = log
            .iter()
            .filter(|l| l.starts_with(test))
            .collect::<Vec<_>>();
        assert_eq!(found, [&format!("{test} true")], "{log:?}");
    }
}

#[test]
fn test_service_refuses_a_second_run_and_a_reset_during_a_run() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("reenters", function(test)
            local ok, err = pcall(function() ts:RunTestsAsync() end)
            print(ok, err)
            local ok2, err2 = pcall(function() ts:ResetTestRegistry() end)
            print(ok2, err2)
            test:Check(true, true)
        end)
        local result = ts:RunTestsAsync()
        print(result.Status.Name, result.Passed, result.Failed)
        local failure = result:GetTests()[1]:GetFailures()[1]
        print(failure)
        "#,
        60,
        &[
            "false TestService:RunTestsAsync request dropped: a test run is already in progress.",
            "false TestService:ResetTestRegistry cannot be called while a test run is in progress.",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "Pass 1 0",
            "nil",
        ],
    );
}

#[test]
fn test_failure_values_are_converted_for_display() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("display", function(test)
            test:Check({ 1, "a", extra = true }, {})
            test:Check({ x = 2, y = { z = 1 } }, {})
            local cyclic = {}
            cyclic.self = cyclic
            test:Check(cyclic, {})
            test:Check(coroutine.running(), 1)
            test:Check(workspace, Instance.new("Part"))
        end)
        local r = ts:RunTestsAsync():GetTests()[1]
        local failures = r:GetFailures()
        local array = failures[1]:GetActual()
        print(#array, array[1], array[2], array.extra)
        local dictionary = failures[2]:GetActual()
        local keys = {}
        for k in dictionary do table.insert(keys, k) end
        table.sort(keys)
        print(table.concat(keys, ","), dictionary.x, dictionary.y.z)
        print(failures[3]:GetActual())
        print(failures[4]:GetActual())
        print(failures[5]:GetActual() == workspace, failures[5]:GetExpected() == workspace)
        "#,
        60,
        &[
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Default/display: Values are not equal",
            "2 1 a nil",
            "x,y 2 1",
            "<table>",
            "nil",
            "true false",
        ],
    );
}

#[test]
fn test_failure_values_stay_readable_after_reset() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("keeps", function(test) test:Check({ 1, 2 }, { 3 }) end)
        local failure = ts:RunTestsAsync():GetTests()[1]:GetFailures()[1]
        print(#failure:GetActual(), failure:GetExpected()[1])
        ts:ResetTestRegistry()
        print(#failure:GetActual(), failure:GetExpected()[1])
        "#,
        60,
        &[
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Default/keeps: Values are not equal",
            "2 3",
            "2 3",
        ],
    );
}

#[test]
fn test_result_failures_and_tags() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local suite = ts:RegisterSuite("T", { Tags = { "suite" } })
        suite:RegisterTest("mixed", function(test)
            test:Check(1, 2)
            test:Check(true, true)
            test:Require(2, 3, "stop")
        end, { Tags = { "own" } })
        ts:RegisterTest("throws", function() error("boom", 0) end)
        local result = ts:RunTestsAsync()
        local mixed = result:GetTests()[1]
        print(mixed.Status.Name, mixed.PassedChecks, mixed.FailedChecks, #mixed:GetFailures())
        local tags = mixed:GetTestTags()
        tags[1] = "changed"
        print(table.concat(mixed:GetTestTags(), ","))
        local thrown = result:GetTests()[2]
        print(thrown.Status.Name, #thrown:GetFailures(), thrown.UncaughtError)
        "#,
        60,
        &[
            "0 passed, 2 failed, 0 skipped (2 total) in Xms",
            "T/mixed: Values are not equal",
            "Default/throws: boom",
            "Fail 1 2 2",
            "suite,own",
            "Fail 0 boom",
        ],
    );
}

#[test]
fn test_uncaught_errors_and_skip_reasons_are_reported() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("table", function() error({}) end)
        ts:RegisterTest("empty", function() error("", 0) end)
        ts:RegisterTest("number", function() error(42, 0) end)
        ts:RegisterTest("skips", function(test, ctx) ctx:Skip("why") end)
        ts:RegisterTest("silent", function(test, ctx) ctx:Skip() end)
        ts:RegisterTest("caught", function(test, ctx) pcall(ctx.Skip, ctx, "caught why") end)
        ts:RegisterTest("failed", function(test, ctx)
            test:Check(1, 2)
            ctx:Skip("too late")
        end)
        ts:RegisterTest("passes", function() end)
        for _, r in ts:RunTestsAsync():GetTests() do
            print(r.TestName, r.Status.Name, `[{r.UncaughtError}] [{r.SkipReason}]`)
        end
        "#,
        60,
        &[
            "1 passed, 4 failed, 3 skipped (8 total) in Xms",
            "Default/table: Test callback raised a non-string error value; no message could be extracted. Throw a string to report a failure message.",
            "Default/empty: Test callback raised a non-string error value; no message could be extracted. Throw a string to report a failure message.",
            "Default/number: 42",
            "Default/failed: Values are not equal",
            "table Fail [Test callback raised a non-string error value; no message could be extracted. Throw a string to report a failure message.] []",
            "empty Fail [Test callback raised a non-string error value; no message could be extracted. Throw a string to report a failure message.] []",
            "number Fail [42] []",
            "skips Skipped [] [why]",
            "silent Skipped [] []",
            "caught Skipped [] [caught why]",
            "failed Fail [] []",
            "passes Pass [] []",
        ],
    );
}

#[test]
fn test_result_counts_all_failed_checks_but_keeps_the_first_thousand() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("many", function(test)
            for i = 1, 1001 do
                test:Check(0, 1)
            end
        end)
        local r = ts:RunTestsAsync():GetTests()[1]
        print(r.FailedChecks, r.PassedChecks, #r:GetFailures())
        "#,
        60,
        &[
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Default/many: Values are not equal",
            "1001 0 1000",
        ],
    );
}

#[test]
fn test_result_tags_and_run_results_survive_later_runs_and_resets() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local suite = ts:RegisterSuite("T", { Tags = { "suite" } })
        suite:RegisterTest("one", function(test) test:Check(1, 2) end, { Tags = { "own" } })
        ts:RegisterTest("two", function() end)
        local first = ts:RunTestsAsync()
        local tests = first:GetTests()
        print(#tests, tests[1].TestName, tests[2].TestName)
        local tags = tests[1]:GetTestTags()
        tags[1] = "changed"
        print(table.concat(tests[1]:GetTestTags(), ","), tests[1].TestId, #tests[1]:GetFailures())
        tests[1] = nil
        print(#first:GetTests())
        local second = ts:RunTestsAsync()
        print(#first:GetTests(), #second:GetTests(), first:GetTests()[1].TestName)
        ts:ResetTestRegistry()
        print(#first:GetTests(), #second:GetTests())
        local empty = ts:RunTestsAsync()
        print(empty.Status.Name, #empty:GetTests(), empty.Total)
        "#,
        60,
        &[
            "1 passed, 1 failed, 0 skipped (2 total) in Xms",
            "T/one: Values are not equal",
            "2 one two",
            "suite,own T/one 1",
            "2",
            "1 passed, 1 failed, 0 skipped (2 total) in Xms",
            "T/one: Values are not equal",
            "2 2 one",
            "2 2",
            "0 passed, 0 failed, 0 skipped (0 total) in Xms",
            "NoTests 0 0",
        ],
    );
}

#[test]
fn test_failure_source_is_nil_after_the_script_is_destroyed() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let ws = rt.world_mut().dom.get_service("Workspace").unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    rt.world_mut()
        .dom
        .set_name(script, "TestRunner".to_owned())
        .unwrap();
    rt.world_mut().dom.set_parent(script, Some(ws)).unwrap();
    let source = r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("fails", function(test) test:Check(1, 2, "nope") end)
        local failure = ts:RunTestsAsync():GetTests()[1]:GetFailures()[1]
        print(failure:GetSource() == script)
        script:Destroy()
        print(failure:GetSource() == nil, failure.Line > 0)
    "#;
    rt.world_mut()
        .dom
        .set_property_by_name(script, "Source", rook_types::Value::String(source.into()))
        .unwrap();
    assert!(rt.run_script(script));
    for _ in 0..10 {
        step(&rt);
    }
    let log: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert!(log.contains(&"true".to_owned()), "{log:?}");
    assert!(log.contains(&"true true".to_owned()), "{log:?}");
}

#[test]
fn test_case_check_message_must_be_a_string_number_or_nil() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("messages", function(test)
            local ok, err = pcall(function() test:Check(1, 1, true) end)
            print(ok, err)
            local ok2, err2 = pcall(function() test:Require(1, 1, {}) end)
            print(ok2, err2)
            test:Check(1, 2, 4.5)
        end)
        local r = ts:RunTestsAsync():GetTests()[1]
        print(r.FailedChecks, r:GetFailures()[1].Message)
        "#,
        60,
        &[
            "false invalid argument #3 to 'Check' (string expected, got boolean)",
            "false invalid argument #3 to 'Require' (string expected, got table)",
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Default/messages: 4.5",
            "1 4.5",
        ],
    );
}

#[test]
fn test_skip_after_a_failure_or_a_caught_skip() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("after fail", function(test, ctx)
            test:Check(1, 2)
            ctx:Skip("late")
        end)
        ts:RegisterTest("caught then error", function(test, ctx)
            pcall(function() ctx:Skip("caught") end)
            error("other", 0)
        end)
        ts:RegisterTest("caught then return", function(test, ctx)
            pcall(function() ctx:Skip("caught") end)
        end)
        local result = ts:RunTestsAsync()
        for _, r in result:GetTests() do
            print(r.TestName, r.Status.Name, r.FailedChecks, r.UncaughtError == "")
        end
        print(result.Status.Name, result.Passed, result.Failed, result.Skipped)
        ts:ResetTestRegistry()
        ts:RegisterTest("only skip", function(test, ctx) ctx:Skip() end)
        local all = ts:RunTestsAsync()
        print(all.Status.Name, all.Skipped, all.Total)
        "#,
        60,
        &[
            "0 passed, 2 failed, 1 skipped (3 total) in Xms",
            "Default/after fail: Values are not equal",
            "Default/caught then error: other",
            "after fail Fail 1 true",
            "caught then error Fail 0 false",
            "caught then return Skipped 0 true",
            "Fail 0 2 1",
            "0 passed, 0 failed, 1 skipped (1 total) in Xms",
            "Skipped 1 1",
        ],
    );
}

#[test]
fn test_name_pattern_is_case_sensitive_plain_text() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("a.b", function() end)
        ts:RegisterTest("axb", function() end)
        ts:RegisterTest("Upper", function() end)
        for _, filter in { { NamePattern = "a.b" }, { NamePattern = "a" }, { NamePattern = "upper" }, { NamePattern = "Upper" } } do
            local result = ts:RunTestsAsync(filter)
            print(result.Total, result.Status.Name)
        end
        "#,
        60,
        &[
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 Pass",
            "2 passed, 0 failed, 0 skipped (2 total) in Xms",
            "2 Pass",
            "0 passed, 0 failed, 0 skipped (0 total) in Xms",
            "0 NoTests",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "1 Pass",
        ],
    );
}

#[test]
fn test_suite_tags_timeouts_and_handles() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local suite = ts:RegisterSuite("S", { Tags = { "x" }, TimeoutSec = 7 })
        local tags = suite:GetTestTags()
        tags[1] = "changed"
        print(suite:GetTestTags()[1], suite.TimeoutSec)
        local a = suite:RegisterTest("same", function() end)
        local other = ts:RegisterSuite("S2")
        local b = other:RegisterTest("same", function() end, { TimeoutSec = 3 })
        print(a.TestId ~= b.TestId, a.SuiteName, b.SuiteName, a.TimeoutSec, b.TimeoutSec)
        local ok, err = pcall(function() suite:RegisterTest("same", function() end) end)
        print(ok, err)
        ts:ResetTestRegistry()
        print(suite.SuiteName, suite:GetTestTags()[1], #ts:ListTests())
        local c = suite:RegisterTest("after", function() end)
        print(c.SuiteName, c.TimeoutSec, #ts:ListTests(), ts:RegisterSuite("S") ~= suite)
        "#,
        60,
        &[
            "x 7",
            "true S S2 7 3",
            "false RegisterTest: duplicate TestId 'S/same'",
            "S x 0",
            "S 7 1 true",
        ],
    );
}

#[test]
fn test_case_checks_compare_documented_values() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("values", function(test)
            test:Check({ 1, 2, nested = { "a" } }, { 1, 2, nested = { "a" } })
            test:Check(1, 1.0)
            test:Check(0 / 0, 0 / 0)
            test:Check(1, "1")
            local part = Instance.new("Part")
            test:Check(part, part)
            test:Check(part, Instance.new("Part"))
            test:Check(1, 2, 42)
        end)
        local r = ts:RunTestsAsync():GetTests()[1]
        print(r.PassedChecks, r.FailedChecks)
        for _, f in r:GetFailures() do
            print(f.Message)
        end
        "#,
        60,
        &[
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Default/values: Values are not equal",
            "3 4",
            "Values are not equal",
            "Values are not equal",
            "Values are not equal",
            "42",
        ],
    );
}

#[test]
fn test_case_checks_outside_a_run_are_ignored() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local held
        ts:RegisterTest("spawns", function(test)
            held = test
            task.spawn(function()
                task.wait(0.05)
                print("late", pcall(function() test:Check(1, 2) end))
                print("late require", pcall(function() test:Require(1, 2) end))
            end)
        end)
        local result = ts:RunTestsAsync()
        print(result.Status.Name, result.Passed, result.Failed)
        task.wait(0.1)
        print("held", pcall(function() held:Check(1, 1) end))
        "#,
        60,
        &[
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "Pass 1 0",
            "late true",
            "late require true",
            "held true",
        ],
    );
}

#[test]
fn test_case_checks_stop_counting_after_a_reset() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local held
        ts:RegisterTest("keeps", function(test)
            held = test
            test:Check(1, 1)
        end)
        ts:RunTestsAsync()
        ts:ResetTestRegistry()
        print(held.TestName, held:GetTestTags()[1] == nil, pcall(function() held:Check(1, 2) end))
        "#,
        60,
        &[
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "keeps true true",
        ],
    );
}

#[test]
fn test_case_require_inside_pcall_still_records_the_failure() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("caught", function(test)
            local ok, err = pcall(function() test:Require(1, 2, "nope") end)
            print(ok, err)
            test:Check(1, 2, 42)
            test:Check(true, true)
        end)
        local r = ts:RunTestsAsync():GetTests()[1]
        print(r.Status.Name, r.FailedChecks, r.PassedChecks, r.UncaughtError == "")
        for _, f in r:GetFailures() do
            print(f.Message)
        end
        "#,
        60,
        &[
            "false nope",
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Default/caught: nope",
            "Fail 2 1 true",
            "nope",
            "42",
        ],
    );
}

#[test]
fn test_case_compares_roblox_data_types_with_the_equality_operator() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("equal", function(test)
            test:Check(CFrame.new(1, 2, 3), CFrame.new(1, 2, 3))
            test:Check(CFrame.Angles(0, 1, 0), CFrame.Angles(0, 1, 0))
            test:Check(Color3.new(1, 0, 0), Color3.new(1, 0, 0))
            test:Check(UDim2.new(1, 2, 3, 4), UDim2.new(1, 2, 3, 4))
            test:Check(Vector2.new(1, 2), Vector2.new(1, 2))
            test:Check(BrickColor.new("Bright red"), BrickColor.new("Bright red"))
            test:Check({ at = CFrame.new(1, 2, 3) }, { at = CFrame.new(1, 2, 3) })
            test:Require(CFrame.new(1, 2, 3), CFrame.new(1, 2, 3))
        end)
        ts:RegisterTest("different", function(test)
            test:Check(CFrame.new(1, 2, 3), CFrame.new(1, 2, 4))
            test:Check(CFrame.new(), Color3.new())
            test:Check(CFrame.new(), workspace)
            test:Check({ at = CFrame.new(1, 2, 3) }, { at = CFrame.new() })
            local always = { __eq = function() return true end }
            test:Check(setmetatable({}, always), { 1 })
        end)
        for _, r in ts:RunTestsAsync():GetTests() do
            print(r.TestName, r.Status.Name, r.PassedChecks, r.FailedChecks, r.UncaughtError)
        end
        "#,
        60,
        &[
            "1 passed, 1 failed, 0 skipped (2 total) in Xms",
            "Default/different: Values are not equal",
            "equal Pass 8 0 ",
            "different Fail 0 5 ",
        ],
    );
}

#[test]
fn test_objects_are_objects_and_not_instances() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local suite = ts:RegisterSuite("Kinds")
        local context
        local case = suite:RegisterTest("kind", function(test, ctx)
            context = ctx
            test:Check(1, 2)
        end)
        local result = ts:RunTestsAsync()
        local one = result:GetTests()[1]
        for _, object in { suite, case, context, result, one, one:GetFailures()[1] } do
            print(typeof(object), type(object), object.ClassName, object:IsA("Object"), object:IsA("Instance"))
        end
        print(typeof(ts), typeof(workspace), case == ts:ListTests()[1], tostring(case))
        print(pcall(Instance.new, "TestExecutionContext"))
        "#,
        60,
        &[
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Kinds/kind: Values are not equal",
            "Object userdata TestSuite true false",
            "Object userdata TestCase true false",
            "Object userdata TestExecutionContext true false",
            "Object userdata TestRunResult true false",
            "Object userdata TestResult true false",
            "Object userdata TestFailure true false",
            "Instance Instance true TestCase",
            "false Unable to create an Instance of type \"TestExecutionContext\"",
        ],
    );
}

#[test]
fn test_skip_takes_any_reason_and_raises_it() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local kept
        ts:RegisterTest("number", function(_, ctx) kept = ctx ctx:Skip(5) end)
        ts:RegisterTest("nil", function(_, ctx) ctx:Skip(nil) end)
        ts:RegisterTest("table", function(_, ctx) ctx:Skip({}) end)
        ts:RegisterTest("function form", function(_, ctx) ctx.Skip() end)
        ts:RegisterTest("from thread", function(test, ctx)
            task.spawn(function() print(pcall(ctx.Skip, ctx, "from a thread")) end)
            test:Check(1, 1)
        end)
        ts:RegisterTest("other context", function(test)
            print(pcall(kept.Skip, kept, "not mine"))
            test:Check(1, 1)
        end)
        local result = ts:RunTestsAsync()
        for _, r in result:GetTests() do
            print(r.TestName, r.Status.Name, r.PassedChecks, `[{r.SkipReason}] [{r.UncaughtError}]`)
        end
        print(pcall(kept.Skip, kept, "too late"))
        "#,
        60,
        &[
            "false Test skipped: from a thread",
            "false Test skipped: not mine",
            "1 passed, 1 failed, 4 skipped (6 total) in Xms",
            "Default/function form: Expected ':' not '.' calling member function Skip",
            "number Skipped 0 [5] []",
            "nil Skipped 0 [] []",
            "table Skipped 0 [{}] []",
            "function form Fail 0 [] [Expected ':' not '.' calling member function Skip]",
            "from thread Skipped 1 [from a thread] []",
            "other context Pass 1 [] []",
            "false Test skipped: too late",
        ],
    );
}

#[test]
fn test_checks_need_both_values() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("one value", function(test) test:Check(1) end)
        ts:RegisterTest("explicit nil", function(test) test:Check(nil, nil) end)
        for _, r in ts:RunTestsAsync():GetTests() do
            print(r.Status.Name, r.FailedChecks, r.PassedChecks, r.UncaughtError)
        end
        "#,
        60,
        &[
            "1 passed, 1 failed, 0 skipped (2 total) in Xms",
            "Default/one value: TestCase:Check requires an actualValue and an expectedValue.",
            "Fail 0 0 TestCase:Check requires an actualValue and an expectedValue.",
            "Pass 0 1 ",
        ],
    );
}

#[test]
fn test_failure_values_name_the_type_of_an_instance_key() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local folder = Instance.new("Folder")
        folder.Name = "Value"
        ts:RegisterTest("key", function(test) test:Check({ [folder] = 1 }, {}) end)
        local failure = ts:RunTestsAsync():GetTests()[1]:GetFailures()[1]
        for key, value in failure:GetActual() do print(typeof(key), key, value) end
        "#,
        60,
        &[
            "0 passed, 1 failed, 0 skipped (1 total) in Xms",
            "Default/key: Values are not equal",
            "string <Instance> (Value) 1",
        ],
    );
}

#[test]
fn test_objects_name_only_their_class() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        local function name(object)
            local ok, message = pcall(function() return object.Name end)
            print(tostring(object), ok, (string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
        ts:RegisterTest("values", function(test, context)
            name(test)
            name(context)
        end)
        local result = ts:RunTestsAsync()
        name(result)
        name(result:GetTests()[1])
        name(game:GetService("AssetService"):CreateEditableMesh())
        "#,
        60,
        &[
            "TestCase false Name is not a valid member of TestCase",
            "TestExecutionContext false Name is not a valid member of TestExecutionContext",
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "TestRunResult false Name is not a valid member of TestRunResult",
            "TestResult false Name is not a valid member of TestResult",
            "EditableMesh false Name is not a valid member of EditableMesh",
        ],
    );
}

#[test]
fn test_skip_text_tags_and_boolean_keys_read_as_in_studio() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("skip", function(_, context)
            local _, plain = pcall(function() context:Skip() end)
            print((string.gsub(plain, "^[^%s]+:%d+: ", "")))
        end)
        ts:RegisterTest("key", function(test) test:Check({ [true] = 1 }, 0) end)
        for _, entry in ts:RunTestsAsync():GetTests() do
            for _, failure in entry:GetFailures() do
                print(typeof(failure:GetActual()), failure:GetActual())
            end
        end
        print(pcall(ts.RunTestsAsync, ts, { IncludeTags = { 5 } }))
        "#,
        60,
        &[
            "Test skipped",
            "0 passed, 1 failed, 1 skipped (2 total) in Xms",
            "Default/key: Values are not equal",
            "string <table>",
            "false TestService:RunTestsAsync: every entry in filter 'IncludeTags' must be a string.",
        ],
    );
}

#[test]
fn test_service_run_duration_covers_a_yielding_test() {
    expect_tests(
        r#"
        local ts = game:GetService("TestService")
        ts:RegisterTest("yields", function(test)
            task.wait(0.4)
            test:Check(1, 1)
        end)
        local started = time()
        local result = ts:RunTestsAsync()
        print(result.Duration > 0.3, result.Duration < time() - started + 0.1)
        "#,
        60,
        &[
            "1 passed, 0 failed, 0 skipped (1 total) in Xms",
            "true true",
        ],
    );
}
