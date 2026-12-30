# VideoPlayer

Checked against Studio 0.751 Edit on 2026-12-20 for the pins and the default state (harness `out/relay-coverage/cycle8/run1` and `run2`, identical).
The rest is written from creator-docs, the pinned reflection database and local tests, marked Inference where it is not measured.

`VideoPlayer` is an `Instance` that plays a video asset.
A `Wire` carries its stream to a `VideoDisplay` (video) or to audio instances such as `AudioEmitter` (the audio track).
Rook has no media pipeline, so it implements the pins, the wiring, the lifecycle state and the scriptable properties, and never fetches, decodes or plays media.

The implementation lives in `rook_lua_space`'s `audio_api` (pins), `api/methods/audio/audio_api.rs` (the lifecycle methods), `audio_api/ranges.rs` (property ranges) and `tests/audio_api.rs`.

## Members

Creator Hub documents the members below; the pinned reflection database (`members.json`) declares the same functions and events, and marks `AutoLoadInStudio` and `AutoPlayInStudio` as writable only with `RobloxScriptSecurity`.

| Member | Behavior |
| --- | --- |
| `GetInputPins()` | Empty list: a VideoPlayer receives no Wires (Measured). |
| `GetOutputPins()` | `{"Output"}` (Measured). |
| `GetConnectedWires(pin)` | The connected Wires on `pin`, or an empty list for a pin that does not exist (Measured with no Wires). |
| `LoadAsync()` | Raises `VideoPlayer:loadAsync is not enabled` (Measured 0.751). |
| `Play()` | Plays from `TimePosition`. |
| `Pause()` | Pauses where `TimePosition` is. |
| `Unload()` | Sets `IsLoaded` false and stops playing; a player that never loaded keeps `TimePosition` (Measured). |
| `DidEnd`, `DidLoop`, `PlayFailed`, `WiringChanged` | Events. `WiringChanged` fires for each connection or disconnection on a pin. |
| `IsLoaded`, `IsPlaying` | Read-only to scripts. `IsLoaded` is true once the content is ready; `IsPlaying` says whether it plays. |
| `Looping`, `PlaybackSpeed`, `Volume`, `VideoContent`, `TimePosition` | Read-write. `PlaybackSpeed` is 0 to 1 and `Volume` 0 to 3 (creator-docs). |
| `Resolution`, `TimeLength` | Read-only: the source resolution and length in seconds, 0 until loaded. |
| `MaximumResolution` | Hidden, `VideoSampleSize`; game scripts can neither read nor write it ("lacking capability InternalTest"). Not implemented beyond the stored property. |
| `AutoLoadInStudio`, `AutoPlayInStudio` | Not available to ordinary scripts: reading raises "not a valid member" (Recorded in Rook; the reflection database gives the write `RobloxScriptSecurity`). |

## Offline lifecycle

Creator Hub describes the members as operating on loaded media.
Rook has no decoder and makes no network request, so the state machine is the honest subset (Inference where Studio is unmeasured):

- `LoadAsync` raises, as in Studio, and leaves `IsLoaded` false.
  Nothing is fetched or decoded, and no success is faked.
- `Play` sets `IsPlaying` true only when `IsLoaded` is true.
  Rook never loads content, so in practice `Play` changes nothing and `IsPlaying` stays false.
- `Pause` sets `IsPlaying` false.
- `Unload` sets `IsPlaying` and `IsLoaded` false and `TimePosition` to 0 (Confirmed: creator-docs states the last two).
- `TimePosition` is stored as written and never advances, because no clock runs without media.
- `DidEnd`, `DidLoop` and `PlayFailed` never fire, because nothing plays and nothing fails to fetch.

## Wiring

VideoPlayer follows the audio graph's general Wire rules (`audio-api.md`): both ends and the Wire must be in the DataModel, the pin names must exist and be case-sensitive, a Wire cannot join an instance to itself or close a loop.

- `Output` is the only pin, so only Wires whose `SourceInstance` is the VideoPlayer can connect to it.
- `WiringChanged(connected, pin, wire, instance)` fires once per end and change: `connected` true on connection, false on disconnection, `pin` "Output", and `instance` the other end.
- A Wire with an invalid `SourceName` disconnects, and its `Connected` reads false.
- Unparenting and reparenting the Wire disconnects and reconnects it.
- Each instance keeps its own state: a second VideoPlayer reports no Wires for the first one's connections.
- Destroying the Wire fires the disconnection; destroying the VideoPlayer leaves other instances and their wiring untouched.

## VideoService

`VideoService:CreateVideoSamplerAsync` and `VideoSampler` are on [services Rook cannot reach](../scripting/offline-services.md#videoservice-and-videosampler).

## Property ranges

`PlaybackSpeed` clamps to 0 to 1 and `Volume` to 0 to 3, as the other audio classes' ranges do (creator-docs give the ranges; Inference for the clamping, Studio unmeasured).

## Limits

- No playback, decoding or remote media is implemented or simulated.
- The Studio comparison covers the pins, `GetConnectedWires` on an unwired player and the default state of `IsPlaying`, `IsLoaded`, `TimeLength` and `TimePosition`.
  Studio's `Play`, `Pause` and `Unload` of loaded media, range clamping, invalid-pin Wires and property denials are unmeasured.

## Evidence

- Studio capture: `out/relay-coverage/cycle8/run1/studio/player.txt` and `run2/studio/player.txt` (identical): `inputs true `, `outputs true Output`, each tested pin 0 Wires, and the four state properties at their defaults.
- Rook before the change: `out/relay-coverage/cycle8/run1/observed/probes/player.txt`: `GetInputPins`, `GetOutputPins` and `GetConnectedWires` raised "not implemented in Rook yet".
- Rook after the change: `cargo test --offline --locked -j 3 -p rook-lua-space --lib audio_api` runs `video_player_probe_matches_studio` (the Studio probe replayed line for line) and `video_player_pins_wiring_lifecycle_and_state` (pins, connect, disconnect, invalid pin, isolation, destruction, lifecycle and state).
  The full rook-lua suite is 728 passed, and `rook-engine`'s 14 `audio::audio_api` tests pass.
