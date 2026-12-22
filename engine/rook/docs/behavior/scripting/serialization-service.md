# SerializationService

On 2026-12-20, two Studio 0.751.0.7511598 Play sessions measured the instance methods' game-script capability denial.
On 2026-12-21, two Studio 0.751.0.7511598 Play sessions measured the value methods, `SerializationFormat` and the binary value bytes.
The rest was written from the local Creator Hub snapshot on 2026-12-19 (reflection 0.744.0.7441077); anything not measured is marked Inference.

## Sources

The local Creator Hub snapshot is 2026-12-18T21:25:37Z.

- `engine-api/classes/SerializationService.md` (SHA-256 `bd200839790d360cd5d31d58eeabd2b3fb1192c8e6206593fd0d1440e87c0408`) declares `SerializeInstancesAsync` and `DeserializeInstancesAsync` with `Yields`, `Security: None` and `Capabilities: PluginOrOpenCloud`, and `SerializeValue` and `DeserializeValue` with `Security: None` and an optional `format` defaulting to `Binary`.
- `engine-api/enums/SerializationFormat.md` (SHA-256 `36f79d39f5aba751bbc1eef5b7ce0478b36f48007baa958641a143cf91779110`) lists `Binary` 0, `Json` 1 and `Luau` 2 and says only `Binary` is supported.
- Release notes version 746 (SHA-256 `644c4bf2af6e0b5f52bac950f91a71adc5325beeac1b8911bbdfa51d89f87b3a`) introduced the value methods; version 750 (SHA-256 `0d01160601c21d6489e74305486c477314a405c9c19a86b6ba7613abd8a62050`) made them callable by experience scripts.

Studio comparisons are stored in Banana Harness under `out/relay-coverage/world-batches`:

- `access-play`: game-script instance method denials on server and client (2026-12-20).
- `night1/value-binary-live`: Studio 0.751.0.7511598 value methods, enum and byte capture, recorded before Rook exposed the members or enum.
- `night1/value-format-items` and `night1/value-format-fixed`: the enum was absent in the first native run and matched Studio in the second.
- `night1/value-binary-fixed` and `night1/value-binary-final`: the rebuilt native runner matched the value sample capture on both sides.
- `night1/value-codec-live` and `night1/value-codec-fixed`: the first codec run differed on empty-table, boolean-key and nil-gap rows; the fixed codec matched Studio on all rows on both sides.
- `night1/value-types-live`: Studio 0.751.0.7511598 accepted `buffer`, `Vector2`, `Color3`, `UDim`, `UDim2`, `Rect`, `NumberRange`, `CFrame`, `BrickColor`, `EnumItem` and `Ray` values and rejected `DateTime`; the native runner rejected all twelve cases, so the eleven accepted formats remain open.

## Identity, reflection and access

Creator-docs mark `SerializationService` NotCreatable and Service.
Rook's `game:GetService("SerializationService")` returns it; `Instance.new` denies the class.

The pinned 0.744 reflection lists only `SerializeInstancesAsync` and `DeserializeInstancesAsync`, both security None with the `PluginOrOpenCloud` capability.
`SerializeValue`, `DeserializeValue` and the `SerializationFormat` enum are newer than that reflection and absent from it.
The Creator Hub snapshot and Studio 0.751.0.7511598 include them: Studio game scripts on server and client read both members as functions and use `Enum.SerializationFormat.Binary`.
Rook adds `SerializationFormat` to its reflection database when missing (`Binary` 0, `Json` 1, `Luau` 2), appended to preserve existing enum IDs, and exposes the two value methods on `SerializationService`.

Studio 0.751.0.7511598 denies ordinary game scripts both instance methods with `The current thread cannot call 'SerializeInstancesAsync' (lacking capability PluginOrOpenCloud)` and the `DeserializeInstancesAsync` equivalent, on server and client.
A privileged Studio call was not measured.
Like ScriptContext coverage and Animator:StepAnimations, Rook grants that capability to its command bar and compiled Roblox code and denies game scripts with the same message.
The value methods have no capability gate: Creator Hub says any script can call them, and Studio measured successful calls from game scripts.
Rook exposes them to ordinary game scripts, command bar and compiled code.

## SerializeInstancesAsync

`SerializeInstancesAsync(inputInstances)` takes a table sequence of Instances and returns a `buffer` holding Rook's binary `.rbxm` model content (through `rook-formats`).
The input list must be a table, and each item must be an Instance; missing or malformed arguments use the [standard argument errors](argument-casts.md) (`Argument 1 missing or nil`, `Expected table argument, got number`, `Unable to cast value to Object`).

Every listed instance and descendant must be a creatable class: services, non-creatable classes and unknown classes throw `SerializationService: cannot serialize non-creatable class "<Class>"`.
Destroyed or missing instances also throw.
An empty list returns a valid empty model buffer that deserializes to an empty list.
Serialization does not change the original instances or their parents, and multiple roots come back in the same order.

## DeserializeInstancesAsync

`DeserializeInstancesAsync(buffer)` takes a `buffer` and returns an `Instances` array of fresh, detached copies (each `Parent` is nil) with names, properties, attributes and descendants restored.
It raises `Argument 1 missing or nil` when the buffer is absent or another type (Inference from `EncodingService:Base64Encode`), and `SerializationService: buffer is empty` for an empty buffer.
Invalid or truncated `.rbxm` content raises a `SerializationService:` decoding error.
Any service, non-creatable or unknown class in the buffer raises `SerializationService: cannot deserialize non-creatable class "<Class>"`.

The returned copies are new instances (not the serialized ones); their creation is not journaled, so no creation or property signals fire during the call.
The binary content is portable bytes; server and client DataModels keep independent instance trees and buffers can move between them.
Both methods perform their work synchronously in the call rather than yielding despite the API's `Yields` tag.

## Value methods (measured 2026-12-21)

### Which members and formats do scripts see?

Studio 0.751.0.7511598 exposes `SerializeValue` and `DeserializeValue` to server and client game scripts, and `Enum.SerializationFormat` has three items: `Binary` 0, `Json` 1 and `Luau` 2.
`Binary` is an `EnumItem` of `SerializationFormat`; an unknown item name raises.
Both capture runs agree with Rook in `night1/value-format-fixed`.
`SerializeValue(value)` and `SerializeValue(value, Enum.SerializationFormat.Binary)` produce identical bytes.
`Json` and `Luau` are rejected for serialization and `DeserializeValue(..., Json)` is rejected too.
Creator Hub says only `Binary` is supported.
Rook rejects non-Binary formats with its own message (Inference: exact Studio error text was not captured).

### What tags and types does the binary format use?

The measured tags from `night1/value-binary-live`, `night1/value-codec-fixed` and `night1/value-types-live` are:

| Tag | Type | Payload |
| --- | --- | --- |
| `0x01` | array hole | no payload, inside an array |
| `0x02` | string | `u32` little-endian byte length, raw bytes |
| `0x03` | boolean | one byte, `0` or `1` |
| `0x06` | number | IEEE-754 `f64`, little-endian |
| `0x07` | array | `u32` little-endian element count, elements in order |
| `0x08` | dictionary | `u32` little-endian entry count, then `u32` key length, key bytes, value |
| `0x09` | UDim | scale and signed offset |
| `0x0a` | UDim2 | X and Y dimensions |
| `0x0b` | Ray | origin and direction vectors |
| `0x0e` | BrickColor | four-byte palette number |
| `0x0f` | Color3 | three `f32` components |
| `0x10` | Vector2 | two `f32` components |
| `0x11` | Vector3 | three IEEE-754 `f32` components, little-endian |
| `0x14` | CFrame | position, rotation ID, nine matrix components when ID is zero |
| `0x15` | EnumItem | length-prefixed enum type name and four-byte value |
| `0x1b` | NumberRange | minimum and maximum |
| `0x1c` | Rect | minimum and maximum vectors |
| `0x28` | buffer | `u32` little-endian byte length, raw bytes |

- Boolean: `false` is `0300`, `true` is `0301`.
- Number: `0` is `060000000000000000`, `-7` is `060000000000001cc0`, `1.25` is `06000000000000f43f`; Luau integers encode as `f64`.
- String: empty is `0200000000`, `A\0B` is `0203000000410042`.
- Vector3: `(1, 2, 3)` is `110000803f0000004000004040`.
- Array: `{42}` is `0701000000060000000000004540`; `{1, nil, 3}` is `070300000006000000000000f03f01060000000000000840`, with `01` for the hole.
- Empty table: `0700000000`, an array of length 0.
- Dictionary: `{a = true}` is `080100000001000000610301`.
- Mixed table: `{42, a = true}` keeps only its array entries and encodes as `0701000000060000000000004540`.
- Numeric key: `{[2] = 5}` converts key `2` to the string `"2"` and encodes as `08010000000100000032060000000000001440`.
- Boolean key: `{[true] = 1}` is rejected by Studio and Rook.
- Metatables are not saved: `setmetatable({a = 1}, {__index = {b = 2}})` encodes as `{a = 1}` and decodes without its metatable.
- A table referenced twice is accepted and deserializes to separate independent tables; each `DeserializeValue` call returns new tables.
- `nil`, functions, instances, cyclic tables (including mutual cycles) and unsupported table keys are rejected by Rook.

Studio encoded `buffer.fromstring("A\0B")` as `2803000000410042` in `night1/value-types-live`.
Rook now supports that buffer tag.
Both engines rejected `DateTime`.
Both engines also round-tripped `Vector2`, `Color3`, `UDim`, `UDim2`, `Rect`, `NumberRange`, `CFrame`, `BrickColor`, `EnumItem` and `Ray`.
On 2026-12-21, runner `2833b5d8` and Studio 0.751.0.7511598 produced identical bytes and readbacks twice on server and client in `night1/value-extended-2833-early` and `night1/value-basis-2833-early`.
The probes covered an empty buffer, 24 axis-aligned CFrame rotations and one rotation carried as a full matrix.
They did not measure the threshold for choosing the compact rotation encoding.
Other datatypes listed by Creator Hub (sequences, `Font`, `PhysicalProperties`, `TweenInfo`, `Axes`, `Faces`, `SecurityCapabilities`, `Path2DControlPoint`, integer vector and region variants and so on) also remain unsupported, and their bytes were not measured in Studio.
Inference: Creator Hub says other key types convert to strings, while Rook converts strings, integers and numbers and rejects other key types; Studio only measured the numeric and boolean key cases.

### What limits and malformed inputs apply?

Creator Hub documents three limits, and Rook enforces them on encode and decode:

- Tables nest up to 100 levels deep (the top-level table is level 1), measured in Studio as `depth100` accepted and `depth101` rejected.
- A value holds up to 250,000 table entries in total; native tests cover this boundary, which Studio did not measure.
- A value holds up to 4 MiB of variable-length data (strings, buffers, `Font` names and keys); Rook charges strings, buffers and dictionary keys, and native tests cover this boundary, which Studio did not measure.

Decoding rejects empty, truncated, malformed, extra-byte and oversized buffers without trusting declared lengths for allocation.
Studio measured rejection of an empty buffer, truncated number, unknown tag `0x00`, invalid boolean byte and trailing bytes, and native tests cover those plus truncated strings/vectors/arrays/dictionaries, oversized counts and depth 101.
Exact error wording for these rejections is Rook's own Inference; Studio captured only whether the calls failed.

## Native tests

`crates/rook-lua/src/tests/scripting/serialization.rs` holds the serialization tests:

- `serialization_service_exposes_binary_values_to_game_scripts` checks ordinary game-script `SerializeValue` and `DeserializeValue` with explicit `Binary` format (`{42}` returns a 14-byte buffer and `42`).
- `serialization_service_requires_plugin_or_open_cloud_for_instance_methods`, `serialization_service_identity_and_creation_denial`, `serialization_service_round_trips_instances_and_detaches_copies`, `serialization_service_validates_arguments_buffers_and_classes`, `deserialize_rejects_non_creatable_classes_in_a_buffer` and `serialization_service_works_in_a_client_command_bar` cover the instance methods.
- `serialization_value_matches_studio_byte_pins`, `serialization_value_round_trips_nested_tables_without_aliasing`, `serialization_value_table_rules_and_metatables`, `serialization_value_rejects_cycles_and_unsupported_values`, `serialization_value_format_defaults_and_binary_only`, `serialization_value_decoder_rejects_malformed_and_truncated_buffers` and `serialization_value_enforces_variable_and_entry_limits` cover the value codec.

The last recorded slice run was `CARGO_INCREMENTAL=0 cargo test --locked --offline -j 3 -p rook-lua --lib serialization` on the default target, with 14 passed and 0 failed (BE-250 note, 2026-12-21 08:52 ART).
After that run the codec and method lookup changed for the `night1/value-codec-fixed` capture; a fresh native test result for the final shared tree is still pending in BE-250.

## Limits and pending checks

- Studio measured the instance methods only through game-script capability denials; privileged `PluginOrOpenCloud` calls remain covered by native tests, not Studio.
- Exact Studio error wording for invalid arguments, classes, buffers and format or limit rejections is Inference except the measured instance capability denial.
- Binary `.rbxm` byte-for-byte compatibility with Roblox, wider property and attribute coverage beyond Part/Model/Folder, and Async yielding timing are unmeasured; Rook runs both Async methods synchronously.
- Creator Hub lists many value datatypes and `buffer`; Rook implements only the measured tags above and rejects the rest.
- Studio did not measure the 250,000-entry or 4 MiB boundaries or the exact limit errors.
- A 2026-12-19 WASM fixture verified game-script denial for both instance methods; WASM coverage of the new value methods and `SerializationFormat` is not yet recorded.
- Paired `night1/value-binary-final` and `night1/value-codec-fixed` captures match Studio on server and client, while fresh native test output, WASM bundle behavior and the eleven additional datatypes in `night1/value-types-live` remain pending in BE-250.
