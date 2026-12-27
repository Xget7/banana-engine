use crate::tests::api::*;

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
