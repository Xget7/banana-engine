use crate::tests::*;

/// Which tables `JSONEncode` writes as arrays, measured in Studio 0.748: the
/// length decides, so an empty table is `[]` (a web API given `{}` for an
/// empty list refuses it) and a mixed one keeps only its array part.
#[test]
fn json_encode_arrays_by_length() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        local gap = { 1, 2 }
        gap[4] = 4
        local only2 = {}
        only2[2] = "b"
        for _, t in { {}, { a = {} }, { {}, {} }, { 1, x = 2 }, gap, { nil, 2 }, only2, { [0] = 1 } } do
            print(http:JSONEncode(t))
        end
        print(http:JSONEncode(http:JSONDecode("{}")))
        "#,
        0,
        &[
            "[]",
            r#"{"a":[]}"#,
            "[[],[]]",
            "[1]",
            "[1,2,null,4]",
            "[null,2]",
            r#"{"2":"b"}"#,
            r#"{"0":1}"#,
            "[]",
        ],
    );
}

/// How `JSONEncode` writes numbers, values JSON has no form for, and
/// object keys, measured in Studio 0.748.
#[test]
fn json_encode_writes_studio_forms() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        for _, v in { -0, 2 ^ 53, 2 ^ 63, 1e21, 1e-7, 1 / 3, 0.000001, math.huge, 0 / 0 } do
            print(http:JSONEncode(v))
        end
        print(http:JSONEncode({ buffer.fromstring("hi!?") }))
        print(http:JSONEncode({ [1.5] = 1 }), http:JSONEncode({ [-math.huge] = 1 }))
        print(http:JSONEncode({ [Vector3.one] = 1 }))
        print(pcall(http.JSONEncode, http, { [true] = 1 }))
        print(pcall(http.JSONEncode, http, "\255"))
        print(pcall(http.JSONEncode, http))
        print(http:JSONEncode("\1/\127"))
        "#,
        0,
        &[
            "-0",
            "9007199254740992",
            "9223372036854776000",
            "1e21",
            "1e-7",
            "0.3333333333333333",
            "0.000001",
            r#"{"m":null,"t":"numeric","v":"inf"}"#,
            r#"{"m":null,"t":"numeric","v":"nan"}"#,
            r#"[{"m":null,"t":"buffer","base64":"aGkhPw=="}]"#,
            r#"{"1":1} {"-9223372036854775808":1}"#,
            r#"{"<Vector3> (1, 1, 1)":1}"#,
            "false Invalid table key type used",
            "false Can't convert to JSON",
            "false Argument 1 missing or nil",
            "\"\\u0001/\u{7f}\"",
        ],
    );
}

/// What `JSONDecode` reads, measured in Studio 0.748: bytes kept as they
/// are, standard JSON only, `-0` as 0.
#[test]
fn json_decode_reads_studio_forms() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        print(http:JSONDecode('"\255"') == "\255", http:JSONDecode('"\\ud83d\\ude00"') == "😀")
        print(http:JSONDecode("-0"), http:JSONDecode("1e-999"), http:JSONDecode("9007199254740993"))
        local t = http:JSONDecode("[1,null,3]")
        print(t[1], t[2], t[3], #http:JSONDecode({}))
        for _, s in { "01", "+1", ".5", "[1,]", '"\\ud83d"', '"a\nb"', "1e999", "[1] // x", "" } do
            print(pcall(http.JSONDecode, http, s))
        end
        "#,
        0,
        &[
            "true true",
            "0 0 9007199254740992",
            "1 nil 3 0",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
        ],
    );
}

/// `UrlEncode` works on a string's bytes, so invalid UTF-8 and NUL survive
/// (inference: as `JSONDecode` keeps them); other values are read as
/// `string` reads them.
#[test]
fn url_encode_keeps_string_bytes() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        print(http:UrlEncode("é😀"))
        print(http:UrlEncode("\0\255"))
        print(http:UrlEncode("Az09"))
        print(pcall(http.UrlEncode, http))
        print(pcall(http.UrlEncode, http, true))
        "#,
        0,
        &[
            "%C3%A9%F0%9F%98%80",
            "%00%FF",
            "Az09",
            "false Argument 1 missing or nil",
            "false invalid argument #1 to 'UrlEncode' (string expected, got boolean)",
        ],
    );
}

/// `JSONEncodeAsync` and `JSONDecodeAsync` are RobloxScriptSecurity (API
/// dump): a game script is denied, and Roblox's own code gets the sync
/// result one task step later (the yield is inferred from the dump's
/// Yields tag and the other local Yields calls).
#[test]
fn json_async_variants_are_core_only() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        print(pcall(function() return http:JSONEncodeAsync({ 1 }) end))
        print(pcall(function() return http:JSONDecodeAsync("[1]") end))
        "#,
        0,
        &[
            "false The current thread cannot call 'JSONEncodeAsync' (lacking capability RobloxScript)",
            "false The current thread cannot call 'JSONDecodeAsync' (lacking capability RobloxScript)",
        ],
    );
    // Nothing after the first async call runs without a task step.
    assert_eq!(
        run_core(
            r#"
            local http = game:GetService("HttpService")
            print("before")
            print(http:JSONEncodeAsync({ 1 }))
            print("after")
            "#,
            0,
        ),
        ["before"]
    );
    let out = run_core(
        r#"
        local http = game:GetService("HttpService")
        print("before")
        print(http:JSONEncodeAsync({ a = "é", n = 1.5 }))
        print(http:JSONDecodeAsync('{"a":[true,null,2]}').a[3])
        print(pcall(http.JSONEncodeAsync, http))
        print(pcall(http.JSONDecodeAsync, http, "{"))
        print("after")
        "#,
        5,
    );
    assert_eq!(
        out,
        [
            "before",
            r#"{"a":"é","n":1.5}"#,
            "2",
            "false Argument 1 missing or nil",
            "false Can't parse JSON",
            "after",
        ]
    );
}

/// Strings cross JSON by their bytes: UTF-8 encodes as it is, `\u` escapes
/// build UTF-8 on decode, and bytes that aren't UTF-8 decode but can't
/// encode. Measured in Studio 0.748 except the lone low surrogate
/// (inference, like the guide).
#[test]
fn json_unicode_and_invalid_utf8() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        local text = "héllo 😀 日本語"
        local back = http:JSONDecode(http:JSONEncode(text))
        print(back == text, #back)
        print(http:JSONDecode('"\\u00e9\\ud83d\\ude00"'))
        print(http:JSONDecode('"\\u0000"') == "\0", #http:JSONDecode('"\\u0000"'))
        print(http:JSONDecode('"\255"') == "\255", #http:JSONDecode('"\255"'))
        for _, s in { '"\\ud83d"', '"\\ude00"', '"\\u12"', '"\\uZZZZ"', '"\\q"' } do
            print(pcall(http.JSONDecode, http, s))
        end
        print(pcall(http.JSONEncode, http, "\255"))
        "#,
        0,
        &[
            "true 21",
            "é😀",
            "true 1",
            "true 1",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't convert to JSON",
        ],
    );
}

/// Truncated, misspelt and trailing input raises `Can't parse JSON`
/// (measured in Studio 0.748 for the shapes the guide lists).
#[test]
fn json_decode_rejects_malformed_input() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        for _, s in { '{"a":1', "[1,2", '"abc', "tru", "nul", "{} {}", "[1] [2]", '{"a" 1}', "[,]", "{,}" } do
            print(pcall(http.JSONDecode, http, s))
        end
        "#,
        0,
        &[
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
            "false Can't parse JSON",
        ],
    );
}

/// Nested tables round trip up to the documented depth limits, each decode
/// is a fresh table, and encoding leaves its input alone (measured in
/// Studio 0.748 except the exact depth limits, which are approximations).
#[test]
fn json_nests_and_copies() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        local deep = {}
        local at = deep
        for i = 1, 60 do
            at.next = { i = i }
            at = at.next
        end
        local text = http:JSONEncode(deep)
        local back = http:JSONDecode(text)
        local n = 0
        while back.next do
            n += 1
            back = back.next
        end
        print(n, http:JSONEncode(back), #text == #http:JSONEncode(http:JSONDecode(text)))

        local source = { list = { 1, 2 }, nested = { x = true } }
        local before = http:JSONEncode(source)
        http:JSONEncode(source)
        print(http:JSONEncode(source) == before, #source.list, source.nested.x)

        local one = http:JSONDecode('{"list":[1,2]}')
        local two = http:JSONDecode('{"list":[1,2]}')
        one.list[1] = 99
        two.list[2] = 88
        print(one.list[1], one.list[2], two.list[1], two.list[2])
        print(one ~= two, one.list ~= two.list)

        local cyclic = {}
        cyclic.self = cyclic
        print(pcall(http.JSONEncode, http, cyclic))
        print(pcall(http.JSONDecode, http, string.rep("[", 129) .. string.rep("]", 129)))
        print(type(http:JSONDecode(string.rep("[", 128) .. string.rep("]", 128))))
        "#,
        0,
        &[
            r#"60 {"i":60} true"#,
            "true 2 true",
            "99 2 1 88",
            "true true",
            "false Can't convert to JSON",
            "false Can't parse JSON",
            "table",
        ],
    );
}

/// `UrlEncode` keeps only letters and digits, and `GenerateGUID` is
/// lowercase and casts its argument, measured in Studio 0.748.
#[test]
fn url_encode_and_guids() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        print(http:UrlEncode("a-_.~ b"))
        local g = http:GenerateGUID(false)
        print(#g, g == g:lower(), g:sub(15, 15), #http:GenerateGUID(nil))
        print(pcall(http.GenerateGUID, http, "x"))
        "#,
        0,
        &[
            "a%2D%5F%2E%7E%20b",
            "36 true 4 38",
            "false Unable to cast string to bool",
        ],
    );
}
