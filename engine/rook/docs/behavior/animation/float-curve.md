# FloatCurve and FloatCurveKey

Checked against Studio Edit 0.751.0.7511598 on 2026-12-20 for the members marked Measured below, and against Play on 2026-12-22 for non-finite times (harness `out/relay-coverage/close-recheck/float-nonfinite`).
The rest is written from creator-docs, the API dump and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference or Approximation.

`FloatCurve` is an `Instance` holding a sorted list of `FloatCurveKey` values, one numerical value per time.
`FloatCurveKey` is a datatype value, not an Instance.
The implementation lives in `rook_lua`'s `types::float_curve` (the datatype) and `rook_lua_characters`'s `methods::animation::float_curve` (the curve's keys and sampling), `properties::float_curve` (`Length`) and `tests::animation::float_curve`.

## Members

Creator Hub documents these seven methods and the `Length` property on `FloatCurve`; the API dump declares the same seven methods plus `Length`.

| Member | Behavior |
| --- | --- |
| `Length` | Number of keys. |
| `GetKeyAtIndex(index)` | Copy of the 1-based key at `index`. |
| `GetKeyIndicesAtTime(time)` | Two 1-based indices of the segment bracketing `time`. |
| `GetKeys()` | Copy of every key, in time order. |
| `GetValueAtTime(time)` | Sampled value, or nil when the curve has no key. |
| `InsertKey(key)` | Adds or replaces at the key's time; returns `{added, index}`. |
| `RemoveKeyAtIndex(start, count?)` | Removes up to `count` keys from `start`; returns how many. |
| `SetKeys(keys)` | Replaces every key from an array; returns how many were kept. |

## Index bases

- `GetKeyAtIndex` takes a 1-based index (Confirmed: Creator Hub calls it "One-based index of the key to retrieve"; Measured: index 1 returned the first key, and 0 or `Length + 1` raised).
- `InsertKey` returns a 0-based index, even though `GetKeyAtIndex` is 1-based (Measured).
  With keys inserted at times 0, 2 and 1 the returned indices were 0, 1 and 1, and a duplicate at time 1 returned `{false, 1}`.
  Creator Hub only says "the index at which the marker was added", so the base is not documented.
- `RemoveKeyAtIndex` takes a 1-based `startingIndex` (Confirmed: Creator Hub names it `startingIndex`; the existing remove tests index the first key as 1).

## Tick times

Measured in Studio Edit 0.751.0.7511598 on 2026-12-20 from the two identical detached Edit runs in harness `out/relay-coverage/tick-controls` (38 rows per case: `studio1.txt` matches `studio2.txt`, and `edges1.txt` matches `edges2.txt`; controls are `cases/curve/times.luau`, `cases/curve/edges.luau` and `expected/curve/*.txt`):

- A curve key's `Time` has single-precision (`f32`) resolution, and keys are stored on the 2400 ticks-per-second grid rounded to the nearest signed `i32` tick.
  Tick 239 prints as `0.09958334` in `string.format("%.8f")`, the `f32` value of `239 / 2400`; the exact `f64` quotient would print `0.09958333`.
- `InsertKey` quantizes the incoming key to its nearest tick before comparing with existing keys.
  A key on an occupied tick replaces the existing key at that index, even when the raw times differ; a key on another tick is inserted in order.
  Starting from a key at `0.1`, inserting `0.1001` or `0.1002` replaces it on tick 240 (`0.10000000`), `0.10021` creates tick 241 (`0.10041667`), and `0.101` rounds to tick 242 (`0.10083333`).
- `SetKeys` sorts the incoming keys by their `f32` times, keeps the first key of each group whose later time is within one tick (`1 / 2400` s) of the previous kept key, and quantizes the survivors to the nearest tick.
  With keys at `0.1` and `t`, the later key is dropped through `t = 0.10041666667` and kept at `t = 0.10042`.
  Below `0.1`, `0.0996` drops the `0.1` key and keeps the earlier `0.0996` key quantized to tick 239 (`0.09958334`), while `0.0994` keeps both ticks 239 and 240.
  With equal times, the first key in the caller's array survives; this reverses the earlier Inference that the later duplicate survived.
- Negative times are accepted. `-0.1` is tick `-240` (`-0.10000000`) and `-0.1003` rounds to tick `-241` (`-0.10041667`); both `InsertKey` and `SetKeys` produce `[-0.10041667=2, 0.10000000=1]` in the controls.
  `signed.luau` inserts `-0.1003`, `0.1`, `0.1001` and `0.1005`: the `0.1` and `0.1001` insertions share tick 240 with the later value kept, leaving ticks `-241, 240, 241`.
  `signed.rbxm` (SHA-256 `b7e5f7f9c5dea640e3d72c93ad941ff807790217105c06469c80a8a58874c23e`) and `signed.json` record the serialized curve and its deserialized copy both returning `-0.10041667=-10.03`, `0.10000000=10.01`, `0.10041667=10.05`.

## GetKeyIndicesAtTime

Measured in Studio Edit 0.751.0.7511598:

- An empty curve returns `{0, 0}`.
- A single key returns `{1, 1}` at every time.
- With two or more keys the pair names the 1-based segment that brackets `time`: the first index is the last key at or before `time`, at least 1 and at most `Length - 1`, and the second is that index plus one.
  For keys at times 0, 1 and 2 the pairs were `1,2` for `time <= 0`, `2,3` for `0 < time <= 1`, and `2,3` for `time >= 1`.
- Creator Hub's prose instead says the first index is the last key at or before `time` and the second is the first key at or after it.
  That matches only strictly between two keys.
  At an exact key time, and past the last key, Studio returns the following segment (documentation disagreement, recorded from the measurement rather than inferred).

## Stored state

- The keys are runtime state kept by instance id, as Path2D keeps its control points; they are not a DOM property.
  `Length` reads that state, and a write to `Length` is left to the stored property, so it does not change the keys (Inference: the Creator Hub page marks it ReadWrite without saying what a write does).
- `InsertKey` quantizes the key to the nearest 2400 Hz tick, keeps the list sorted by ascending time, replaces a key already on that tick and returns `{false, index}`; otherwise it inserts the key and returns `{true, index}` (Confirmed: Creator Hub describes replacement; Measured: the index base and tick rounding above).
- `SetKeys` clears the old keys first, sorts the new ones by their `f32` times, keeps the first key of each group whose later time is within one 2400 Hz tick of the previous kept key, and quantizes the kept keys to ticks (Measured: the tick-controls rows above).
  The count returned is the number of kept keys.
- `RemoveKeyAtIndex` clamps to the available keys: a start outside `1..Length` or a non-positive count removes nothing and returns 0 (Inference: Creator Hub only says it removes `count` keys from `startingIndex`).
- A destroyed curve's keys are forgotten with the instance.
- `FloatCurve` also declares a hidden, non-scriptable, serializable `ValuesAndTimes` property of type `BinaryString`; `Length` is `Int32`, read-only, not replicated and does not serialize (Evidence: pinned reflection database `database.msgpack`).
  An unset curve reads the database default 16 bytes `02 00 00 00 00 00 00 00 01 00 00 00 00 00 00 00`.
  In the synthetic binary and XML fixture pair the binary file carries that default on `Unset`, the XML file omits the property, and both load the same runtime default.
- Studio Edit 0.751.0.7511598 serialized actual model files are saved under harness `out/relay-coverage/studio-float`: `run1.rbxm` and `run2.rbxm` are byte-identical (`dd225f82c41f6fa61dca18d3419b5775e9469e2979b266bef3878438b324df20`) and `samples.rbxm` has SHA-256 `6c302e4e01c7004d23342584943be6c24264ca3f450676646d5249a81d3bfb1b`.
  Their `ValuesAndTimes` payloads establish format version `2` in little-endian `u32`, then the key count `u32`.
  Each key record is 14 bytes: one interpolation-mode byte matching `KeyInterpolationMode`, one flags byte whose low bit marks a visible `LeftTangent` and whose second bit marks a visible `RightTangent`, then `f32` value, left tangent and right tangent fields.
  The trailer is `u32` marker `1`, `u32` time count equal to the key count, then one little-endian 32-bit signed tick per key in ascending key order; time is ticks divided by 2400 seconds and is kept at `f32` precision.
  The signed Studio `signed.rbxm` payload has ticks `-241, 240, 241` as two's-complement `i32` values (`0f ff ff ff`, `f0 00 00 00`, `f1 00 00 00`); `signed.json` and the Rook test show the byte-identical round trip.
  A payload is accepted only when it has version 2, at most 1,000,000 keys, exactly `16 + 18 * count` bytes, known interpolation modes, no unknown flag bits, the marker, matching time count and signed ticks.
  Ticks need not increase, because `SetKeys` with a NaN time leaves such a list.
  Malformed, truncated, oversized or unknown payloads decode to no keys and keep their bytes unchanged.
- Loaded keys are decoded at runtime start from each DOM `FloatCurve`, when `SerializationService:DeserializeInstancesAsync` copies instances, and when `Instance:Clone` copies a curve (Measured: Studio's loaded `Empty`, `Studio`, `Single` and `Cubic1` to `Cubic5` rows and their clones, and Rook's actual-file tests below).
  The stored left and right tangent fields are used for sampling even when the visibility flags hide them from `GetKeys` (Measured: Studio loaded `Cubic5` reports nil tangents on every key and still samples with the middle key's stored tangent `1.3429118394851685`).
  A visible tangent flag returns the stored field from `GetKeys` (Measured: loaded `Cubic2` left `0`, `Cubic3` right `-5.5`, `Cubic4` left `1.75` and right `-5.5`, and `Cubic1` nil for both).
- Script calls replace the runtime keys and write them back into `ValuesAndTimes` only when the resulting key list can be serialized: `InsertKey`, a `RemoveKeyAtIndex` that removed at least one key, and `SetKeys` including an empty array.
  Reads, failed calls, removals that remove nothing and rejected mutations leave both the runtime keys and the stored bytes untouched, and untouched opaque, short, truncated or default payloads survive binary and XML save/load and DOM clone byte-for-byte.
  The encoder uses the measured version 2 layout with sorted keys, the key's visible tangents for the two visibility bits, its stored sampling tangents (falling back to visible tangents or 0) in the `f32` tangent fields, `f32` value fields and nearest signed `i32` ticks for `time * 2400` (Measured: negative ticks survive in `signed.rbxm`; tick rounding is measured in the controls above).
  A candidate payload is written only when every key is representable: at most 1,000,000 keys, a known interpolation mode, and finite `f32` value and tangent fields; a time always has a tick (see [Non-finite times](#non-finite-times)).
  Otherwise the mutation raises `FloatCurve:<method>: keys cannot be serialized`, and neither the runtime keys nor the previous `ValuesAndTimes` bytes change (Inference: Studio's behavior and error wording for truly unrepresentable scripted keys and values are unmeasured; measured rounded-tick collisions are resolved by `InsertKey` replacement or `SetKeys` collapsing before encoding).
  A rejected mutation therefore cannot leave runtime keys that differ from the stored bytes or disappear on reload, and a later representable mutation proceeds from the unchanged state.
  Clone copies the written bytes and decodes them independently, so a clone of a scripted curve keeps its keys and editing either curve does not change the other (Measured: Studio's `run1` and `run2` payloads contain script-created keys; loaded clones match their sources).
- Re-encoding keys decoded from the measured Studio payloads reproduces `run1` `Empty`, `Studio`, `Single` and `samples` `Empty`, `Cubic1` to `Cubic5` byte-for-byte, including the hidden stored tangents on `Cubic5` and the hidden `Linear` tangent fields on `run1` `Studio`.
  Script-created single-key curves with no automatic tangent match Studio's `run1` `Single` and `samples` `Cubic1` and `Cubic4` payload bytes exactly.
  Studio's scripted three-key `Studio` payload and `Cubic2`/`Cubic3` payloads contain tangent fields Studio rewrote itself (`Linear` stored tangents `1`, `Constant` left `0`, single-key partial tangents), while Rook keeps the tangents the script set and writes 0 for nil tangents other than the left one of a [Linear key](#automatic-left-tangent-of-a-linear-key), so Rook does not claim byte parity for those automatic tangent rewrites.
  Decoding and re-encoding the measured `signed.rbxm` `ValuesAndTimes` payload reproduces its 70 bytes exactly, including the negative first tick and the stored automatic tangent `0.7808258533477783` on its hidden middle key; scripted Rook keys still write only their script-set tangents or 0, so scripted `signed.luau` rows match Studio without claiming its automatic tangent bytes.

## SetKeys validation

Measured in Studio Edit 0.751.0.7511598 through Play server and client traces in harness `out/relay-coverage/rotation-play` (`expected/server/probes/setkeys_error_state.txt`, `expected/client/probes/setkeys_error_state.txt` and `setkeys_arguments.txt`; both sides agreed):

- Missing or nil argument raises `Argument 1 missing or nil`.
- A non-table argument raises `Unable to cast string to Array`, `Unable to cast double to Array` or `Unable to cast bool to Array` for string, number and boolean respectively.
- A non-empty table with no first entry, such as `{ target = FloatCurveKey.new(2, 50) }`, raises `Unable to cast Dictionary to Array`.
- An array entry that is not a `FloatCurveKey`, including a number, string, `RotationCurveKey` or a later wrong entry, raises `Variant cast failed`.
- Every rejected call leaves `Length`, `GetKeys()` and sampled values unchanged; a later `InsertKey` proceeds from the preserved keys.
- Valid arrays, including empty, single, unsorted, duplicate-time, mixed-mode and replacement arrays, are accepted: they sort by `f32` time, keep the first duplicate, quantize to ticks and return the number of kept keys, while an empty array returns 0 and clears the curve.

## Sampling

- An empty curve returns nil from `GetValueAtTime`, and a single key gives its value at every time, NaN included (Measured in Play).
- Before the first key and after the last, the end values hold (Measured in Play).
- In a segment the key on the left chooses the mode (Confirmed: Creator Hub):
  - `Constant` holds the left key's value until the next key's time.
  - `Linear` interpolates between the two values.
  - `Cubic` is a cubic Hermite spline from the left value and right tangent to the right value and left tangent, with the tangent scaled by the segment's time span.
- A tangent left nil evaluates as 0 when no stored sampling tangent exists, but for the left one of a [Linear key](#automatic-left-tangent-of-a-linear-key) (Confirmed: Creator Hub says an uninitialized tangent uses an effective value of 0).
  Decoded `ValuesAndTimes` keys instead carry stored sampling tangents from their record fields, which Studio uses even when the visibility flags report nil (Measured on loaded `Cubic5`).
  The same page also calls it "automatically computed", and a Vector3Curve example calls the result "auto tangents"; what automatic rules produce those stored values is unresolved.
- Cubic Hermite evaluation uses single-precision `f32` arithmetic and returns the resulting value as a number (Measured: all five loaded `Cubic5` samples and every loaded `Cubic1` to `Cubic4` sample match Studio Edit 0.751 byte for byte).
  Linear uses `f32` too: between a key of value 4 at 2 and one of value 7 at the last tick, time 5 reads `4.000010013580322` (Measured in Play).
- The position within the segment is held between 0 and 1, so a segment whose right key has the earlier time gives the left key's value past it (Measured after `SetKeys` with a NaN time).
- At a key's exact time the segment starting at that key is used, so the sampled value is that key's value.

## Non-finite times

Measured in Studio 0.751.0.7511598 Play on server and client, 2026-12-22 (harness `out/relay-coverage/close-recheck/float-nonfinite`):

- Asking for a NaN `time` gives nil on an empty curve, the key's value on a single key, and NaN between Cubic or Linear keys.
  A Constant key gives its own value (Inference: only Cubic and Linear were asked).
  `GetKeyIndicesAtTime` gives `{1, 2}` for it.
- `math.huge` and `-math.huge` give the last and first key's values.
- `InsertKey` stores a NaN key time as 0 and `math.huge` as the last `i32` tick, and neither raises.
  A NaN key therefore replaces the key at 0 and returns `{false, 0}`.
- `SetKeys` sorts a NaN time last and then stores it as 0, so the last key of the list has the earliest time.
  Setting times 0, 2 and NaN keeps three keys, and time 5 reads the value of the key at 2.
- A finite time beyond the tick range is stored at the nearest tick (Inference from the infinite one).

After the NaN key of value 9 replaced the key at 0 and the infinite key joined, `GetValueAtTime(1)` is `6.499999046325684`, because a Linear key has an [automatic left tangent](#automatic-left-tangent-of-a-linear-key).

## Automatic left tangent of a Linear key

A Linear key whose `LeftTangent` is nil still has one for the Cubic segment before it: the slope of the Linear segment after it.
`GetKeys` keeps showing nil.
Two captures agree on it: the row above, where the slope from (2, 4) to the last tick turns 6.5 into `6.499999046325684`, and the `Studio` payload of `run1.rbxm`, which stores 1 for a Linear key followed by a slope of 1.
The last key has no segment after it and uses 0, as the row before the infinite key shows.
Rook writes the same tangent into `ValuesAndTimes`, so a saved curve samples as it did before.
A slope that is not finite counts as 0 (Inference).

## GetKeyAtIndex errors

An out-of-range `GetKeyAtIndex` raises exactly `FloatCurve index is out of range` (Measured: index 0 and index `Length + 1`).
The message names the class only, without the method.

## FloatCurveKey

- `FloatCurveKey.new(time, value, interpolation?)` defaults `interpolation` to `Cubic` (Confirmed: Creator Hub; the 750 release note records the same default).
  Missing or unreadable `time` and `value` arguments read as 0, following the datatype-constructor convention in `Args::Num`.
- `Time`, `Value`, `Interpolation`, `LeftTangent` and `RightTangent` are readable; they are settable except as noted below.
- `LeftTangent` and `RightTangent` start nil.
- `RightTangent` can be set only while `Interpolation` is `Cubic`; otherwise it raises an error (Confirmed: Creator Hub).
- Setting `Interpolation` to a non-cubic mode clears `RightTangent` (Confirmed: Creator Hub).
- `LeftTangent` can be set on any key (Confirmed: Creator Hub).
- Keys compare equal when all five fields are equal (Inference).

## Known limits

- Studio evidence covers `GetKeyIndicesAtTime`, the `InsertKey` index base, the `GetKeyAtIndex` error text, loaded `ValuesAndTimes` keys and clones from Edit-mode probes in Studio Edit 0.751.0.7511598, including the actual `run1.rbxm`, `run2.rbxm` and `samples.rbxm` files in harness `out/relay-coverage/studio-float`; plus the two identical tick-controls Edit runs in harness `out/relay-coverage/tick-controls` with their signed Studio file `signed.rbxm` and `signed.json`.
  Play server and client traces in harness `out/relay-coverage/rotation-play` also cover `FloatCurve:SetKeys` valid array cases and invalid argument, dictionary and entry errors with unchanged state.
  Other server and client checks remain unmeasured, and the server and client traces for this case are identical to each other.
- `GetValueAtTime` on fresh script-only curves, `RemoveKeyAtIndex`, `Length` writes and `FloatCurveKey` construction are still not compared with Studio; `SetKeys` is compared for tick timing and duplicate handling in tick-controls and for Play server/client argument validation and empty, single, unsorted, duplicate, mixed-mode and replacement arrays in rotation-play, but automatic tangent synthesis and other wider key/value cases are not.
- The error wording for a non-cubic `RightTangent` write and for a bad interpolation value is Inference; the tests assert only that the call fails.
- `SetKeys` chains of three or more keys each within one tick of the previous survivor, and the comparison operator at an exact tick midpoint, are unmeasured; Rook compares each later key against the last kept key with `<= 1 / 2400` after `f32` conversion.
- Only the measured `ValuesAndTimes` version 2 layout is decoded and encoded.
  Studio reading Rook's scripted and edited writeback output is pending independent verification; the deterministic fixture, payload hex and expected rows are under harness `out/relay-coverage/go-float-writeback`.
  The automatic tangent rule that produced the stored `1.3429118394851685` on `Cubic5` is not derived here; decoded and edited payloads carry their stored sampling tangent fields, and script-created keys write only tangents the script set plus 0 for nil tangents.
  Studio's rewrite of scripted non-cubic or partial tangents in `run1` `Studio` and `samples` `Cubic2`/`Cubic3` is also not reproduced.
  Malformed payload recovery in Studio is unmeasured; Rook preserves malformed or opaque bytes while untouched and rejects invalid payloads as empty.
  Whether Studio accepts payloads with other versions, other marker values, ticks outside signed `i32` or more than 1,000,000 keys is unmeasured; Rook's decoder accepts only its bounded measured layout, and Rook's mutation methods reject a candidate list that cannot be fully encoded instead of leaving stale bytes.
  Nearest-tick rounding and negative signed ticks around `0.1` are measured as above; exact half-tick ties, finite times beyond the signed `i32` tick limits and non-finite stored fields are unmeasured in Studio.
  Studio behavior for truly unrepresentable scripted keys (non-finite or out-of-`f32`-range values or tangents, unknown interpolation modes and more than 1,000,000 keys) is unmeasured; Rook rejects the whole mutation with an error and leaves both keys and bytes unchanged.
  A decoded payload with non-finite `f32` fields still decodes as keys because the decoder validates layout, modes, flags, marker and ticks only; a later mutation whose result keeps such a key is rejected, while removing those keys or removing every key can succeed.
  A curve added to a running DataModel by paths other than `Instance:Clone`, `SerializationService:DeserializeInstancesAsync` and load is not decoded until the next runtime load.

## Verification

`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --offline -j 3 -p rook-lua-characters --lib float_curve` covers key construction and properties, insertion and replacement order, the 0-based `InsertKey` index, removal, `SetKeys` sorting and first-duplicate retention, `SetKeys` rejection of missing, nil, non-table, dictionary and wrong-entry arguments with exact error text and preserved keys plus later accepted and empty-array calls, segment bracketing for empty, one, two and three keys, the `GetKeyAtIndex` error text, invalid inputs, independent numerical expectations for Constant, Linear and Cubic (smoothstep `0.15625 0.5 0.84375` with unset tangents, and `0.296875 0.625` with tangents `m0 = 1`, `m1 = 0` on a unit span), NaN and infinite query-time sampling on empty, single and multi-key curves, the captured Studio rows for NaN and infinite key times, opaque, short and truncated `ValuesAndTimes` payloads through binary and XML save/load, DOM clone, Lua `Clone` and scripted `SetKeys`, decoder rejection of malformed, truncated, unknown and oversized payloads, and the captured Studio `run1.rbxm` and `samples.rbxm` bytes loaded directly and through `SerializationService:DeserializeInstancesAsync` against the Studio loaded and clone rows.
It also covers both full tick-controls conformance cases (all 16 `times` rows and all 22 `edges` rows), plus the signed Studio file `signed.rbxm` loaded by `SerializationService`, its rows matching `signed.json`, its hidden automatic tangent preserved and its `ValuesAndTimes` payload re-encoded byte-for-byte, and scripted `signed.luau` insertion rows.
It also covers `InsertKey`, replace, `RemoveKeyAtIndex`, `SetKeys` clear, clone isolation and saved/reloaded binary and XML and `SerializationService` round trips for written keys, exact byte round trips of every measured Studio payload, scripted byte matches for `run1` `Single` and `samples` `Cubic1`/`Cubic4`, hidden tangent preservation through runtime edit and clone, signed-tick writeback with negative and tick-rounded keys through binary and XML reload with opaque controls, and atomic rejection with unchanged runtime keys and bytes for truly unrepresentable scripted keys (infinite, NaN or `f32`-overflow values and tangents), plus a loaded-key `RemoveKeyAtIndex` whose result would keep a non-finite key.

Date 2026-12-20 in the shared checkout with the default target: `float_curve` 29 passed, 0 failed, 2 ignored; `animation` 136 passed, 0 failed, 2 ignored; full `rook-lua --lib` 836 passed, 0 failed, 2 ignored; `xtask conformance --dir $HARNESS_ROOT/out/relay-coverage/rotation-play run` 8 passed, 0 failed; `xtask conformance --dir $HARNESS_ROOT/out/relay-coverage/tick-controls run` 2 passed, 0 failed (`curve/edges`, `curve/times`).
Before the `SetKeys` validation repair, the rotation-play run reported 6 passed, 2 failed: the client and server `setkeys_error_state` FloatCurve rows cleared keys on a dictionary argument and used different argument and entry error text; after the repair both match, plus both `setkeys_arguments` cases.
The ignored `float_curve_write_fixtures` test writes the deterministic fixture files when `ROOK_FLOAT_CURVE_FIXTURE_DIR` names an output directory, and `float_curve_write_writeback_fixture` writes `writeback-curves.rbxl`, `writeback-curves.rbxlx` and `expected.txt` when `ROOK_FLOAT_WRITEBACK_DIR` names one.
Studio capture bytes and logs are under harness `out/relay-coverage/studio-float`; `run1.json` and `run2.json` match, and `samples.json` records the loaded and clone rows.
Red and green writeback check logs and the independent Studio verification package are under harness `out/relay-coverage/go-float-writeback`.

Before this change the cycle 4 Rook trace reported `InsertKey` as `true/1 true/2 true/2 false/2` against Studio's `true/0 true/1 true/1 false/1`, `GetKeyIndicesAtTime` as `1/1` at exact key times and ends against Studio's `1/2` or `2/3`, and `GetKeyAtIndex` as `FloatCurve:GetKeyAtIndex index out of range` against Studio's `FloatCurve index is out of range`.

Additional measurements still needed: the same probes in a running server and client, the remaining `FloatCurve` and `FloatCurveKey` members, `Length` writes, exact half-tick ties and extreme times, Studio reading Rook's new writeback output, and the automatic tangent behavior Studio applies on scripted keys.
