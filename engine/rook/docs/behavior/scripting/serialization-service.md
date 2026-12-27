# SerializationService

Checked against Studio 0.751 on 2026-12-22, in two Play sessions, server and client.
On 2026-12-20, two Studio 0.751.0.7511598 Play sessions measured the instance methods' game-script capability denial.
On 2026-12-21, two Studio 0.751.0.7511598 Play sessions measured the value methods, `SerializationFormat` and the binary value bytes.
On 2026-12-22, two Studio 0.751 Play sessions measured the other datatypes, the refusals and their texts, the table keys and the compact rotations.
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
- `night1/value-types-live`: Studio 0.751.0.7511598 accepted `buffer`, `Vector2`, `Color3`, `UDim`, `UDim2`, `Rect`, `NumberRange`, `CFrame`, `BrickColor`, `EnumItem` and `Ray` values and rejected `DateTime`.

The captures of 2026-12-22 are under `out/relay-coverage/studio-queue/serialization`: `value_types`, `value_refusals` and `compact_rotation`.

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
Both instance methods raise past Rook's own limit on [generated mesh geometry](../content/place-formats.md) in one buffer, 600,000 vertices or 200,000 triangles.

## DeserializeInstancesAsync

`DeserializeInstancesAsync(buffer)` takes a `buffer` and returns an `Instances` array of fresh, detached copies (each `Parent` is nil) with names, properties, attributes and descendants restored.
It raises `Argument 1 missing or nil` when the buffer is absent or another type (Inference from `EncodingService:Base64Encode`), and `SerializationService: buffer is empty` for an empty buffer.
Invalid or truncated `.rbxm` content raises a `SerializationService:` decoding error.
Any service, non-creatable or unknown class in the buffer raises `SerializationService: cannot deserialize non-creatable class "<Class>"`.

The returned copies are new instances (not the serialized ones); their creation is not journaled, so no creation or property signals fire during the call.
The binary content is portable bytes; server and client DataModels keep independent instance trees and buffers can move between them.
Both methods perform their work synchronously in the call rather than yielding despite the API's `Yields` tag.

## Value methods (measured 2026-12-21 and 2026-12-22)

### Which members and formats do scripts see?

Studio 0.751.0.7511598 exposes `SerializeValue` and `DeserializeValue` to server and client game scripts, and `Enum.SerializationFormat` has three items: `Binary` 0, `Json` 1 and `Luau` 2.
`Binary` is an `EnumItem` of `SerializationFormat`; an unknown item name raises.
Both capture runs agree with Rook in `night1/value-format-fixed`.
`SerializeValue(value)` and `SerializeValue(value, Enum.SerializationFormat.Binary)` produce identical bytes.
`Json` is refused with `SerializationService:SerializeValue: SerializationFormat.Json is not yet implemented` (measured).
Inference: `Luau` and `DeserializeValue` use the same text with their own names.

### What tags and types does the binary format use?

All of these tags and payloads are measured.
Integers are little-endian, `f32` and `f64` are IEEE-754, and "bytes" is a `u32` length followed by that many bytes.

| Tag | Type | Payload |
| --- | --- | --- |
| `0x01` | nil | none |
| `0x02` | string | bytes |
| `0x03` | boolean | one byte, `0` or `1` |
| `0x06` | number | `f64` |
| `0x07` | array | `u32` element count, elements in order |
| `0x08` | dictionary | `u32` entry count, then key bytes and value for each |
| `0x09` | UDim | `f32` scale, `i32` offset |
| `0x0a` | UDim2 | X and Y as UDim |
| `0x0b` | Ray | origin and direction, three `f32` each |
| `0x0c` | Faces | `u32` bits: Right 1, Top 2, Back 4, Left 8, Bottom 16, Front 32 |
| `0x0d` | Axes | `u32` bits: X 1, Y 2, Z 4 |
| `0x0e` | BrickColor | `u32` palette number |
| `0x0f` | Color3 | three `f32` |
| `0x10` | Vector2 | two `f32` |
| `0x11` | Vector3 | three `f32` |
| `0x12` | Vector2int16 | two `i16` |
| `0x13` | Vector3int16 | three `i16` |
| `0x14` | CFrame | position, rotation ID, nine `f32` matrix components when the ID is zero |
| `0x15` | EnumItem | enum type name bytes, `u32` value |
| `0x17` | NumberSequence | `u32` count, then keypoints |
| `0x18` | NumberSequenceKeypoint | `f32` envelope, time, value |
| `0x19` | ColorSequence | `u32` count, then keypoints |
| `0x1a` | ColorSequenceKeypoint | `f32` zero, time, R, G, B |
| `0x1b` | NumberRange | `f32` minimum and maximum |
| `0x1c` | Rect | minimum and maximum, two `f32` each |
| `0x1d` | PhysicalProperties | byte `0` for the default, or byte `1`, then `f32` density, friction, elasticity, friction weight, elasticity weight, acoustic absorption |
| `0x1f` | Region3 | minimum and maximum corners, three `f32` each |
| `0x20` | Region3int16 | minimum and maximum, three `i16` each |
| `0x21` | Font | `u16` weight, `u8` style, family bytes, cached face id bytes |
| `0x22` | SecurityCapabilities | `u64` bits |
| `0x23` | Path2DControlPoint | position, left and right tangents as UDim2 |
| `0x24` | TweenInfo | `f32` time, `f32` delay, `i32` repeat count, `u32` easing style, `u32` easing direction, one byte for reverses |
| `0x28` | buffer | bytes |

- Boolean: `false` is `0300`, `true` is `0301`.
- Number: `0` is `060000000000000000`, `-7` is `060000000000001cc0`, `1.25` is `06000000000000f43f`; Luau integers encode as `f64`.
- String: empty is `0200000000`, `A\0B` is `0203000000410042`.
- Vector3: `(1, 2, 3)` is `110000803f0000004000004040`.
- Array: `{42}` is `0701000000060000000000004540`; `{1, nil, 3}` is `070300000006000000000000f03f01060000000000000840`, with `01` for the hole.
- Empty table: `0700000000`, an array of length 0.
- Dictionary: `{a = true}` is `080100000001000000610301`.
- Mixed table: `{42, a = true}` keeps only its array entries and encodes as `0701000000060000000000004540`.
- Numeric key: `{[2] = 5}` converts key `2` to the string `"2"` and encodes as `08010000000100000032060000000000001440`.
- Boolean key: `{[true] = 1}` is refused with `Invalid table key type used`.
- Other keys become the text a remote event gives them: `{[1.5] = 1}` uses `1.5`, a Vector3 key `<Vector3> (1, 2, 3)`, an enum item `<token> (Enum.Material.Wood)` and an Instance `<Instance> (Workspace)`.
- Metatables are not saved: `setmetatable({a = 1}, {__index = {b = 2}})` encodes as `{a = 1}` and decodes without its metatable.
- A table referenced twice is accepted and deserializes to separate independent tables; each `DeserializeValue` call returns new tables.

### Which values are refused?

`SerializeValue()` with nil raises `Argument 1 missing or nil`.
A function, an Instance, a signal, `Content`, `DateTime`, `RaycastParams`, `OverlapParams`, `Random`, `PathWaypoint` and `FloatCurveKey`, alone or inside a table, raise `SerializationService:SerializeValue: value contains a type that cannot be serialized`.
A table that holds itself raises `tables cannot be cyclic`.
A thread, a plain userdata, `Enum`, one of its enums and a `RotationCurveKey` are written as nil.

### Which rotations are compact?

A CFrame whose rotation maps every axis exactly onto an axis is written with a one-byte ID.
The ID is `6 * x + y + 1`, where `x` and `y` number the images of the X and Y axes: 0 to 2 for +X, +Y and +Z, 3 to 5 for their negatives.
The comparison is exact in `f32`: a component that is off by any amount makes the whole matrix be written.
The sign of the Z axis is not looked at, so a mirrored matrix gets an ID and reads back unmirrored.

### Which bit is each SecurityCapability?

The `u64` is the set as Roblox holds it, the same bits a place file keeps, and the bit of an item is not its `Enum.SecurityCapability` value (measured on 2026-12-22, every item and every bit).

| Bits | Items |
| --- | --- |
| 0 to 4 | Plugin, LocalUser, WritePlayer, RobloxScript, RobloxEngine |
| 8, 9, 11 | RunClientScript, RunServerScript, AccessOutsideWrite |
| 15 | Unassigned |
| 16 to 23 | AssetRequire and LoadUnownedAsset, LoadString, ScriptGlobals, CreateInstances, Basic, Audio, DataStore, Network |
| 24 to 31 | Physics, UI, CSG, Chat, Animation, Avatar and AvatarAppearance, Input, Environment |
| 32 to 35 | RemoteEvent, LegacySound, Players, CapabilityControl |
| 36 to 47 | AssetRead, AssetManagement, DynamicGeneration, PlatformAvatarEditing, AssetCreateUpdate, Capture, SensitiveInput, Monetization, LoadOwnedAsset, Social, ServerCommunication, Logging |
| 48 to 53 | PromptExternalPurchase, Groups, Teleport, Consequences, Material, AvatarBehavior |
| 59 to 62 | RemoteCommand, InternalTest, PluginOrOpenCloud, Assistant |

`tostring` lists the set bits from the lowest, joined by ` | `.
It prints nothing for bits 0 to 7, 15 and 59 to 63, and `Unknown` for any other bit without an item.
Where two items share a bit it prints the newer one, `LoadUnownedAsset` or `AvatarAppearance`.

### Which faces do fonts carry?

A Font made by `Font.fromEnum`, and the default `FontFace` of a text object, carry the cached face of their family, weight and style.
`Font.new` and `Font.fromName` carry none.
Studio wrote the faces of `Arial`, `GothamBold`, `SourceSans`, `SourceSansItalic`, `BuilderSans` and `RobotoMono`.
Inference: the other items take the face their family file names for that weight and style.

### What limits and malformed inputs apply?

Creator Hub documents three limits, and Rook enforces them on encode and decode:

- Tables nest up to 100 levels deep (the top-level table is level 1), measured in Studio as `depth100` accepted and `depth101` rejected.
- A value holds up to 250,000 table entries in total, nested ones included (measured).
- A value holds up to 4,194,304 bytes of strings, buffers and dictionary keys together (measured).
  Inference: `Font` and enum type names count as well.

Decoding rejects empty, truncated, malformed, extra-byte and oversized buffers without trusting declared lengths for allocation.
Studio also read these payloads without raising: an unknown Enum type or value gives nil, an unknown BrickColor number gives Medium stone grey, extra Faces and Axes bits are ignored, and a NumberSequence of fewer than two keypoints reads as zero at both ends.
Studio reads a Font of an unknown weight as a Font with an empty weight, which Rook cannot hold, so Rook refuses it.
Tags `0x04`, `0x05`, `0x1e`, `0x26`, `0x27` and `0x2a` are known to Studio but their payloads are not measured; Rook answers as Studio did to the tag alone and to the tag followed by 64 zeros.

| Case | Text |
| --- | --- |
| over 4 MiB | `SerializationService:SerializeValue: value has more than the maximum of 4194304 bytes of strings, buffers and keys` |
| over 250,000 entries | `SerializationService:SerializeValue: value has more than the maximum of 250000 table entries` |
| empty or cut buffer | `Unexpected end of file while reading bytes` |
| bytes after the value | `SerializationService:DeserializeValue: buffer has data after the serialized value` |
| unknown tag | `Unknown serialization type` |
| a string or array longer than the buffer | `VariantSerializer length exceeds remaining data` |
| a boolean byte above 1 | `VariantSerializer bool is not 0 or 1` |
| an unknown rotation ID | `VariantSerializer CFrame orientation is invalid` |
| an unknown Font style | `VariantSerializer Font has an invalid weight or style` |
| tables nested too deep, reading | `VariantSerializer nesting exceeds the maximum depth` |
| tables nested too deep, writing | `SerializationService:SerializeValue: value has tables nested deeper than the maximum of 100` |
| tag `0x16` | `VariantSerializer Instance values cannot be deserialized` |
| tag `0x25` | `InstanceRef deserialization requires an ExpandedSerializer` |
| a string instead of a buffer | `Unable to cast string to buffer` |

## Native tests

`crates/rook-lua-services/src/tests/scripting/serialization.rs` holds the serialization tests:

- `serialization_service_exposes_binary_values_to_game_scripts` checks ordinary game-script `SerializeValue` and `DeserializeValue` with explicit `Binary` format (`{42}` returns a 14-byte buffer and `42`).
- `serialization_service_requires_plugin_or_open_cloud_for_instance_methods`, `serialization_service_identity_and_creation_denial`, `serialization_service_round_trips_instances_and_detaches_copies`, `serialization_service_validates_arguments_buffers_and_classes`, `deserialize_rejects_non_creatable_classes_in_a_buffer` and `serialization_service_works_in_a_client_command_bar` cover the instance methods.
- `serialization_value_matches_studio_byte_pins`, `serialization_value_round_trips_nested_tables_without_aliasing`, `serialization_value_table_rules_and_metatables`, `serialization_value_rejects_cycles`, `serialization_value_format_defaults_and_binary_only`, `serialization_value_decoder_rejects_malformed_and_truncated_buffers` and `serialization_value_enforces_variable_and_entry_limits` cover the value codec.
- `serialization/values.rs` holds the bytes and texts Studio printed on 2026-12-22.

## Limits and pending checks

- Studio measured the instance methods only through game-script capability denials; privileged `PluginOrOpenCloud` calls remain covered by native tests, not Studio.
- Exact Studio error wording for the instance methods is Inference except the measured capability denial.
- Binary `.rbxm` byte-for-byte compatibility with Roblox, wider property and attribute coverage beyond Part/Model/Folder, and Async yielding timing are unmeasured; Rook runs both Async methods synchronously.
- Not measured: the payloads of tags `0x04`, `0x05`, `0x1e`, `0x26`, `0x27` and `0x2a`, and a ColorSequence of fewer than two keypoints.
- A 2026-12-19 WASM fixture verified game-script denial for both instance methods; WASM coverage of the new value methods and `SerializationFormat` is not yet recorded.
