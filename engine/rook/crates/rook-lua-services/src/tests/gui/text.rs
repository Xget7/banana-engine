use crate::tests::*;

#[test]
fn filter_and_translate_passes_text_through_offline() {
    expect(
        r#"
        local text = game:GetService("TextService")
        local result = text:FilterAndTranslateStringAsync("hello", 5, { "fr-fr", "ja-jp" })
        print(result.ClassName, result.SourceLanguage, result.SourceText:GetNonChatStringForBroadcastAsync())
        print(result:GetTranslationForLocale("fr-fr"))
        print(next(result:GetTranslations()))
        for _, call in {
            function() text:FilterAndTranslateStringAsync() end,
            function() text:FilterAndTranslateStringAsync("hello") end,
            function() text:FilterAndTranslateStringAsync("hello", 5) end,
            function() text:FilterAndTranslateStringAsync("hello", 5, "fr-fr") end,
            function() text:FilterAndTranslateStringAsync("hello", 5, { 1 }) end,
            function() text:FilterAndTranslateStringAsync("hello", 5, {}, "nope") end,
        } do
            print(select(2, pcall(call)))
        end
        "#,
        1,
        &[
            "TextFilterTranslatedResult en-us hello",
            "nil",
            "nil",
            "Argument 1 missing or nil",
            "Argument 2 missing or nil",
            "Argument 3 missing or nil",
            "Unable to cast string to Array",
            "Unable to cast double to string",
            "Unable to cast string to TextFilterContext",
        ],
    );
}
