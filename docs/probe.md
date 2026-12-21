# Package and verify a Banana Engine probe

The [packaging CLI](../scripts/bundle.mjs) copies the [Node entry point](../engine/probe.mjs) and a matched pair of simulation files into one directory.
The harness can run that directory with Node independently of the editor, browser, renderer and source checkout.

## Create a bundle

Use a Git checkout and the [simulation toolchain](web/setup.md).
Run these commands from the engine repository root with a fresh destination.

```sh
npm run build:sim -- out/simulation
SIM="$PWD/out/simulation" npm run bundle:probe -- out/probe-v1
npm run verify:probe -- out/probe-v1
```

To package an existing local simulation, omit the build step and set `SIM` to its directory.
The default is `web/`.
The destination must be new.
The package contains exactly four files.

| File | Role |
| --- | --- |
| `manifest.json` | Format version 1, protocol `banana-probe-v1`, provenance and exact byte count and SHA-256 for each payload |
| `engine/probe.mjs` | Standalone entry point |
| `web/browser.js` | Emscripten loader |
| `web/browser.wasm` | Uncompressed simulation module |

`engineRevision` identifies the engine checkout's HEAD during packaging.
`probeTracked` reports whether the packaged entry point matches the bytes at that revision.
The packager treats the simulation as a separate prebuilt input.
It records `simulationSource` as `prebuilt` and `simulationRevision` as `null` because compilation provenance cannot be inferred from a file location.
Keep build records with the release.

## Verify before execution

Both commands print `banana-probe-v1 manifest_sha256=<digest>` on success.
Record the digest in trusted release metadata outside the bundle.
Before deploying an unpacked copy, supply that independently obtained digest to the verifier.

```sh
npm run verify:probe -- out/probe-v1 "$EXPECTED_MANIFEST_SHA256"
```

Verification checks the expected file set, manifest, payload sizes and hashes, and WebAssembly validity without running the supplied code.
Missing files, symbolic links in the bundle, unexpected entries, incompatible versions or a digest mismatch produce a nonzero exit.
Without an external digest the check establishes internal consistency only.
The host must trust the release and run its behavior tests before enabling the bundle.
Use `npm run test:bundle` to exercise packaging failures with synthetic files.

## Runtime protocol

Point `BANANA_ENGINE_PROBE` at the absolute path of the verified entry point when starting a compatible harness.
To invoke the probe directly, provide a binary RBXL candidate on stdin and host-selected Luau assertions.

```sh
node out/probe-v1/engine/probe.mjs banana-probe-v1 server.luau client.luau < candidate.rbxl
```

The server probe is required.
The client probe is optional.
The engine advances 60 simulation steps before starting the probes and 120 more to complete them.
Every requested probe must return true.
Success requires exit code zero and the exact final stdout line `banana-probe-v1 behavior=passed steps=180 server=passed client=passed`.
Server-only calls omit the final ` client=passed` field.

The host enforces its own timeout, output limit and edit authorization.
A failed check must leave the original session intact.
The simulation discards its runtime state.
It provides evidence for the supplied assertions only.

## Distribution to the harness

The private [engine-split-v1 release](https://github.com/Xget7/banana-engine/releases/tag/engine-split-v1) contains the current and previous probe archives.
Each archive contains the four files above.
The harness records the archive and manifest digests in its [probe lock](https://github.com/Xget7/banana-harness/blob/main/engine-probe.lock.json).
The [installation and rollback procedure](https://github.com/Xget7/banana-harness/blob/main/docs/contributing/repository-split.md) selects a verified release without cloning engine sources.
Keep existing release assets immutable.
Publish new revisions under new tags.

## Game script API inventory

The [inventory exporter](../scripts/api-inventory.mjs) runs a Rust test against the compiled Rook dispatcher.
It emits one JSON file with the reflection version, engine checkout revision, dirty working tree flag, game identity and direct members by class.

```sh
mkdir -p out
node scripts/api-inventory.mjs > out/engine-api.json
BANANA_ENGINE_PROBE="$PWD/out/probe-v1/engine/probe.mjs" npm run test:probe
```

The harness can compare this file with its local Creator Hub snapshot.
It resolves inherited names to the declaring class.
A native or Luau handler may implement only some inputs.
Registered events and callbacks establish visibility only.
Property routes identify access in the member table.
Neither the inventory nor its Git revision authenticates a prebuilt WASM binary.

The [raycast](../scripts/fixtures/raycast.luau), [shapecast](../scripts/fixtures/shapecast.luau), [contact](../scripts/fixtures/contacts.luau) and [assembly velocity](../scripts/fixtures/assembly-velocity.luau) probes run independently in the server and client runtimes.
The [impulse](../scripts/fixtures/impulse.luau) probe exercises a server-owned cube.
The assertions compare local results to geometric and mechanical expectations.
A current Studio comparison requires the same scene, script and execution side with a separately recorded Studio build.

The local simulator accepts direct joins.
Its teleport data and arriving GUI readers return nil.
This covers the direct-join client case only.
Cross-place transfers and server-side reader behavior remain unverified.

## Runtime API verification on 2026-12-18

### Can a local server and client agree on a part’s inertia?

The [BasePart torque contract](https://create.roblox.com/docs/reference/engine/classes/BasePart#AngularAccelerationToTorque) defines world-space torque for an assembly.
The [geometry probe](../scripts/fixtures/basepart-geometry.luau) rotates a uniform 2 × 4 × 6 stud box 90 degrees around Y.
For mass m, the expected world-space inertia diagonal is (20, 40, 52) × m / 12.
The first build produced the expected torque on the server and zero on the client.
Rapier treats a remotely controlled body as kinematic, so its solver inverse inertia can be zero.
Both conversions now rotate the assembly’s local mass properties into world space.
The rebuilt WASM passed on both sides with relative torque error below 0.002 and inverse acceleration error below 0.001.
The probe also checks an interior point, an exterior corner, and the fixed face during resize.
Oversized negative resize clamping still needs a Studio measurement.

### Do game scripts observe the same state as physics and rendering?

| Contract and local input | Observed in Banana | Remaining comparison |
| --- | --- | --- |
| [Terrain channels](https://create.roblox.com/docs/reference/engine/classes/Terrain#WriteVoxelChannels) with [solid and liquid cells](../scripts/fixtures/terrain-channels.luau) | Invalid arrays leave the region intact. A solid edit changes raycasts after a frame. Mixed occupancy survives SmoothGrid encoding and decoding. | Custom material slots, exact rounding at the dry threshold and Studio collision timing |
| [TextService](https://create.roblox.com/docs/reference/engine/classes/TextService#GetTextBoundsAsync) with [local fonts and asynchronous responses](../engine/rook/crates/rook-engine/src/tests/gui/text_service.rs) | Two callers share one pending family request. A missing face raises a catchable error. Wrapping and rich text passed on server and client with Source Sans Pro mounted. | Hosted asset delivery, font substitution and Studio pixel measurements |
| [Animator lookup](https://create.roblox.com/docs/reference/engine/classes/Animator#GetTrackByAnimationId) with [duplicate tracks](../scripts/fixtures/animator-tracks.luau) | Lookup returns the first loaded match and skips destroyed tracks. Game scripts cannot call StepAnimations. | Stopped tracks, marker timing and joint velocity transfer against Studio |
| [Player removal](https://create.roblox.com/docs/reference/engine/classes/Player#Kick) during a [joined session](../scripts/fixtures/player-kick.luau) | The server observes one CreatorKick removal and an empty player list. The client assertion runs before the kick. | Verify disconnect presentation, message limits and removal timing in Studio |

The offline package contains the simulator and probe entry point.
The probe entry point mounts local client packages listed under `ROBLOX_PACKAGES`, or `~/Library/Application Support/Rook/content/packages` by default, at the host's package root before loading a place.
It mirrors the browser worker's lazy file mount and copies no package files into the bundle or output.
A missing package directory leaves the probe usable without fonts.
The [regression fixture](../scripts/fixtures/headless-fonts.luau) checks text extent relationships rather than sized measurements, and a control with an empty package directory verifies that it fails when no fonts are mounted.
The Studio comparison will use the same fixtures, input values and execution sides, with separate build identifiers and observations.

## Studio physics measurements on 2026-12-18

### Which results differ between Banana and Studio 0.751.0.7511587?

Roblox Studio Play Solo on macOS ran synthetic scripts in ServerScriptService and ReplicatedFirst.
The [Studio MCP launcher](https://create.roblox.com/docs/studio/mcp) responded to initialization but returned an empty window list.
The measurements below came from Studio output during local play, with server diagnostics also relayed through ReplicatedStorage.
They are independent of the MCP recorder and the historical expected files.

| Input | Studio observation | Previous Banana result |
| --- | --- | --- |
| [Shapecast](https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Shapecast) from Y = 10 toward a top face at Y = 1, empty MeshPart of height 1.2 | Server and client hit at 8.3999996 studs in Workspace and WorldModel | No hit |
| Welded equal cubes at X = 10 and 14, first anchored after welding | Both sides retained [AssemblyCenterOfMass](https://create.roblox.com/docs/reference/engine/classes/BasePart#AssemblyCenterOfMass) at X = 12, including after a step. At the second cube, velocity was (1, 2, -1) studs/s | Center X = 10 and velocity (1, 2, -5) |
| Server cube with [ApplyImpulse](https://create.roblox.com/docs/reference/engine/classes/BasePart#ApplyImpulse) of mass times unit X | X velocity stayed zero during the call and reached 1 stud/s after a simulation step | X velocity immediately became 1 |
| Two anchored cubes with 0.1 stud overlap | The 0.099 and 0.101 stud thresholds separated contact and clearance on both sides | Same result |

The NaN direction probe established that Shapecast did not throw.
Banana returns nil before querying the spatial index.
The precise Studio return value remains unmeasured.
The server impulse repeat explicitly assigned server ownership.
Gravity affects Y between samples, so the linear assertions compare horizontal velocity only.
The diagnostics measured individual values after earlier assertions failed.
They do not establish a full pass of the revised suite.

### Isolated capture and replay

From the engine root, the [capture generator](../scripts/studio-physics.mjs) creates a new directory with the synthetic world `BananaPhysics.rbxlx`, fixture hashes, five server cases and four client cases.
The recording target is one uniquely matching scratch window with Studio MCP enabled.
The verifier rejects changed inputs, missing or failed observations and mixed build numbers.

```sh
node scripts/studio-physics.mjs out/physics-capture
(cd engine/rook && ROOK_STUDIO=BananaPhysics cargo xtask conformance record --dir ../../out/physics-capture)
node scripts/studio-physics.mjs out/physics-capture --verify
(cd engine/rook && cargo xtask conformance run --dir ../../out/physics-capture)
```

The native replay uses a fresh Rook session.
The WASM probe can load the exact scratch file.
The next comparison must capture all nine revised cases in Studio and repeat after reopening the place.

## Place portability on 2026-12-18

### Does a decoded reference survive the server to client boundary?

The synthetic binary and XML places contain a forward ObjectValue reference to a Camera and a backward reference to a Part.
The first WASM run failed on both clients when the test attempted to index the server's Camera.
[Camera](https://create.roblox.com/docs/reference/engine/classes/Camera) carries the NotReplicated tag in the Creator Hub snapshot.
The corrected [runtime assertions](../scripts/fixtures/place-portability.luau) require the server to resolve the original camera and the client to see no such child and a nil reference.
Both sides must resolve the Part, preserve tags, binary attributes, Unicode and CRLF text, and read the expected UI size and one occupied Grass voxel.

The [portability tests](../scripts/place-portability.test.mjs) passed for all four outputs of the offline fixture writer using WASM manifest `3bc78ab7acef07053d2ebd9b464a097ef326a3b78b5730a52b760fb48e2cc9dc`.
The [future class test](../scripts/fixtures/place-future.luau) checks the class name and two instances.
It does not exercise future class methods or guarantee that Studio preserves unknown objects.

```sh
(cd engine/rook && cargo test --offline -p rook-formats --test synthetic_places -- --ignored write_studio_fixture)
node --test scripts/place-portability.test.mjs
```

The test uses the same BANANA_ENGINE_PROBE selection as the main probe suite.
The remaining Studio checks are opening each file, inspecting script sources and references, saving separate copies and comparing the reloaded trees.

## Virtual input on 2026-12-18

### Does releasing a key after unbinding produce a second terminal event?

The [input probe](../scripts/fixtures/virtual-input.luau) binds Q, holds it for 0.05 simulated seconds, unbinds the action and releases the key.
The server must reject [CreateVirtualInput](https://create.roblox.com/docs/reference/engine/classes/UserInputService#CreateVirtualInput).
On the client, the key state must clear and the action must receive exactly Begin followed by Cancel.
The previous physics bundle failed at client creation.
The BE-011 WASM bundle passed both sides.
The next comparison requires the same sequence in Studio.
Real keyboards, gamepads, haptic motors and VR tracking remain separate device tests.

## Offline storage on 2026-12-18

### Does the browser build preserve values larger than a 32-bit integer?

The first WASM build rejected native 64-bit integers in the GUI inspection event, storage user IDs and JSON conversion.
The corrected build converts values through mlua and widens integer arguments before validating IDs.
The [storage fixture](../scripts/fixtures/storage-roundtrip.luau) uses 4,294,967,313 as both a value and a user ID.
It checks [GlobalDataStore](https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore) reads, writes, increments, conflicting updates and removal, then checks descending [OrderedDataStore](https://create.roblox.com/docs/reference/engine/classes/OrderedDataStore) results.
A write inside the first update callback forces a retry.
The result must include both updates.
The client must fail to open the store.
Each invocation leaves a key behind so the next fresh process must start without it.

The probe covers isolated offline sessions.
It cannot establish durable saves, cross-server delivery, Roblox request budgets or callback timing under network load.

## Audio graph verification on 2026-12-19

### Can game scripts observe filter response and wire changes in WASM?

The prior storage build raised an unimplemented error on [AudioFilter:GetGainAt](https://create.roblox.com/docs/reference/engine/classes/AudioFilter#GetGainAt).
The [audio graph probe](../scripts/fixtures/audio-graph.luau) checks a 6 dB peak at 1 kHz and a 12.0412 dB drop from 20 to 40 kHz for a second-order low-pass filter with Q = 1/√2.
The high frequencies test the analytic response only.
Connecting an AudioPlayer to an AudioEmitter, selecting a missing pin, restoring Input and destroying the wire must emit four [WiringChanged](https://create.roblox.com/docs/reference/engine/classes/AudioEmitter#WiringChanged) events with the correct endpoints.
Both sides passed on the rebuilt WASM package.
The probe opens no device and measures no rendered audio.
Separate Studio measurements are still needed for filter curves and event order.

## Shared table verification on 2026-12-19

### Does SharedTableRegistry replace the fallback errors with real behavior?

Before this slice, an offline `rook-lua` regression run logged `false SharedTableRegistry:GetSharedTable is not implemented in Rook yet` and the same error for `SharedTableRegistry:SetSharedTable`.
The implementation now creates, registers, replaces and unregisters SharedTables and adds the SharedTable datatype.
The offline tests cover registry identity and replacement, server/client DataModel isolation, argument errors, supported and rejected keys and values, nested table construction, shallow and deep clones, frozen clones and mutation errors, increment, update callbacks with retry on self-modification, recursive graphs and iteration.
The [shared tables behavior page](../engine/rook/docs/behavior/scripting/shared-tables.md) records the rules and the limits.

```sh
(cd engine/rook && cargo test --offline -p rook-lua shared_table)
(cd engine/rook && cargo clippy --offline -p rook-lua --lib -- -D warnings)
```

All 11 `shared_table` tests passed on 2026-12-19 in the native `rook-lua` harness.
No WASM package or Studio comparison was run for this slice, so exact Studio error texts, iteration order, `tostring`, missing-key update behavior and true cross-thread atomicity remain unverified.
Cyclic SharedTable graphs hold reference cycles until the process exits.

## Custom events verification on 2026-12-19

### Do CustomEvent and CustomEventReceiver replace their fallback errors?

Before this slice, an offline `rook-lua` regression run logged `false CustomEvent:GetAttachedReceivers is not implemented in Rook yet` and `false CustomEvent:SetValue is not implemented in Rook yet`.
The implementation adds per-DataModel event values, receiver `Source` attachment tracking from the DOM journal, `SourceValueChanged` notifications for live attached receivers, connection and disconnection signals, destruction cleanup and `CustomEventReceiver:GetCurrentValue`.
The offline tests cover attach/detach and switching sources, ignored re-assignment, receiver/event connection order, `SetValue` return values and argument errors, attached-only notification, `GetCurrentValue` defaults and updates, receiver and event destruction cleanup, client access and per-DataModel isolation.
The [custom events behavior page](../engine/rook/docs/behavior/scripting/custom-events.md) records the rules and limits.

```sh
(cd engine/rook && cargo test --offline -p rook-lua custom_event)
```

All 8 `custom_event` tests passed on 2026-12-19 in the native `rook-lua` harness.
`CustomEventReceiver:GetCurrentValue` is covered for valid reads, source switching, non-event and nil sources, return arity and wrong-class self rejection.
No WASM package or Studio comparison was run for this slice, so connection-event ordering, exact Studio error texts, float32 rounding, non-CustomEvent `Source` handling, recovery of the old source on replicated changes and true parallel behaviour remain unverified.

## Custom log verification on 2026-12-19

### Does CustomLog replace its fallback errors with real file behavior?

Before this slice, an offline `rook-lua` regression run logged `CustomLog:GetLogPath is not implemented in Rook yet`, `CustomLog:Open is not implemented in Rook yet`, `CustomLog:WriteAppend is not implemented in Rook yet` and `CustomLog:Close is not implemented in Rook yet`, and CustomLog instances could be parented or contain children.
The implementation adds per-DataModel CustomLog path/open state, InternalTest capability checks for the command bar and compiled code (denying ordinary game scripts), real file creation/truncation/appending through the platform files, parent/child rejection and destroy cleanup.
The offline tests cover game-script denials for all four members, open/truncate/write/close/reopen with file-content assertions, validation errors (empty name, path escape, not open, missing/table argument, already open), missing host logs directory, destroy cleanup, parent/child rejection through Parent and Instance.new, and a client command bar writing its own isolated file.
The [custom log behavior page](../engine/rook/docs/behavior/scripting/custom-log.md) records the rules and limits.

```sh
(cd engine/rook && cargo test --offline -p rook-lua custom_log)
```

All 6 `custom_log` tests passed on 2026-12-19 in the native `rook-lua` harness.
No WASM package or Studio comparison was run for this slice, so exact Studio error wording, path retention after Close, numeric coercion, creating the logs directory and WASM filesystem behavior remain unverified.

## Browser numeric checks on 2026-12-19

The [Path2D probe](../scripts/fixtures/path2d.luau) checks a 240-pixel cubic arch, a 420-pixel closed path and an unevenly parameterized straight segment.
The [SharedTable probe](../scripts/fixtures/shared-keys.luau) checks keys 0 and 4294967295 and rejects a negative, fractional or overflowing index.
The first browser build failed to compare a 32-bit Lua integer with a 64-bit upper bound.
The binding now checks whether the integer converts to an unsigned 32-bit key on the target platform.
These are server and client script checks inside WASM.
They do not measure rendered pixels.

## ServerScriptService verification on 2026-12-19

### Does ServerScriptService keep its identity and expose LoadStringEnabled?

The pinned 0.744 reflection database marked `ServerScriptService.LoadStringEnabled` non-scriptable even though Creator Hub snapshot 2026-12-18 lists it ReadWrite with None security, Basic capability and default false; probing `sss.LoadStringEnabled` logged `LoadStringEnabled is not a valid member of ServerScriptService "ServerScriptService"`, and `IsPropertyModified("LoadStringEnabled")` raised `LoadStringEnabled is not a valid property name.`.
The implementation exposes it as a late scriptable property, keeps the service NotCreatable/Service/NotReplicated identity and locked parent, adds a `loadstring` wrapper returning nil plus error on syntax failure, and synchronizes the global from LoadStringEnabled on scripted writes, ResetPropertyToDefault, host set_property and DataModel start, only for server DataModels.
The offline tests cover service identity, GetService/index equality, Instance.new denial, locked Parent denial, default false/read type, truthy boolean coercion, property-change signal and Changed ordering, loadstring enable/disable/compile/syntax-error behavior, reset, repeated writes, client denial, and an engine DataModel script using loadstring when the host enabled the property.
The [ServerScriptService behavior page](../engine/rook/docs/behavior/scripting/server-script-service.md) records the rules and limits.

```sh
(cd engine/rook && cargo test --offline -p rook-lua server_script_service)
(cd engine/rook && cargo test --offline -p rook-engine load_string_enabled_controls_server_loadstring)
```

All 3 `server_script_service` tests and the engine `load_string_enabled_controls_server_loadstring` test passed on 2026-12-19.
No WASM package or Studio comparison was run for this slice, so exact Studio error text, mid-run toggle timing, per-script capabilities/Sandboxed restrictions, loaded chunk environment and replication observation remain unverified.

## Attachment lifecycle on 2026-12-19

### Can a destroyed hinge remain in a new constraint list?

The [attachment probe](../scripts/fixtures/attachment-lifecycle.luau) holds a reference to a hinge after destroying it.
The original WASM lookup still returned the destroyed instance because the reverse reference index retained its attachment properties.
[GetConstraints](https://create.roblox.com/docs/reference/engine/classes/Attachment#GetConstraints) now excludes destroyed holders when collecting a new list.
The test requires both endpoints to return empty lists and the previous snapshot to retain the original hinge.

The same probe checks perpendicular attachment axes and a fourfold increase in modeled drag when speed doubles from 5 to 10 studs per second.
These are local invariants.
Studio lifecycle timing and absolute aerodynamic forces remain unmeasured.

## UniqueIdLookupService verification on 2026-12-19

### Does UniqueIdLookupService replace its fallback error?

Before this slice, an offline `rook-lua` regression run logged `false UniqueIdLookupService:GetOrCreateUniqueIdRemoteCommand is not implemented in Rook yet`; the probes confirmed `GetOrCreateUniqueId` stayed denied as `lacking capability RobloxScript` and reading `part.UniqueId` stayed denied the same way.
The implementation adds the remote command with required-Instance validation, returns existing UniqueIds, generates missing ones for the instance and its descendants via `rbx_types::UniqueId::now()` stored in the DOM property without journaling, and returns the 32-digit lowercase hex display string.
The offline tests cover graph generation and uniqueness, repeated-call stability, preservation of loaded UniqueIds with missing descendants filled, argument errors, service identity/GetService/Instance.new/Parent denials, sibling and UniqueId property RobloxScript denials, and client DataModel access.
The [UniqueIdLookupService behavior page](../engine/rook/docs/behavior/scripting/unique-id-lookup-service.md) records the rules and limits.

```sh
(cd engine/rook && cargo test --offline -p rook-lua unique_id)
```

All 4 `unique_id` tests passed on 2026-12-19 in the native `rook-lua` harness.
No WASM package or Studio comparison was run for this slice, so whether Studio's RFC-4122 string hyphenates the 32 digits, descendant generation order, signals/persistence and destroyed-instance behavior remain unverified.

## SerializationService verification on 2026-12-19

### Does SerializationService add the reflected instance methods without inventing unlisted ones?

Before this slice, an offline `rook-lua` regression run logged `false SerializationService:SerializeInstancesAsync is not implemented in Rook yet`, `false SerializationService:DeserializeInstancesAsync is not implemented in Rook yet`, and `SerializeValue is not a valid member of SerializationService "SerializationService"`.
The implementation adds the two reflected methods through `rook-formats` binary `.rbxm` serialization, gates them on the `PluginOrOpenCloud` capability (command bar/core allowed, game scripts denied), validates argument lists, buffers and non-creatable/service/unknown classes, returns detached fresh copies with their properties/attributes/descendants, and leaves the unlisted `SerializeValue`/`DeserializeValue` members and absent `SerializationFormat` enum unbound.
The offline tests cover capability denials and unlisted-member errors, service identity and Instance.new denial, multi-root roundtrip with Model/Part/Folder properties, attributes, parent detachment and separate identities, empty-list roundtrip, argument/buffer/truncated/garbage validation, service-class rejection in both serialize and prebuilt deserialize buffers, and client command bar access.
The [SerializationService behavior page](../engine/rook/docs/behavior/scripting/serialization-service.md) records the rules and limits.

```sh
(cd engine/rook && cargo test --offline -p rook-lua serialization)
```

All 6 `serialization` tests passed on 2026-12-19 in the native `rook-lua` harness.
No WASM package or Studio comparison was run for this slice, so exact Studio error text, binary cross-engine fidelity, wider property/attribute coverage, yielding timing and the unlisted value methods/enum remain unverified.

## ProceduralModel verification on 2026-12-19

### Do ProceduralModel and GeneratedFolder replace their fallback errors?

Before this slice, an offline `rook-lua` regression run logged `false ProceduralModel:ForceGeneration is not implemented in Rook yet` and `false ProceduralModel:WaitForGenerationAsync is not implemented in Rook yet`, while creating/reading/defaults for ProceduralModel and GeneratedFolder were accepted from the pinned reflection.
The implementation adds dirty tracking from Generator/Size/attribute/module input changes through the DOM journal, once-per-frame generation through `step_run_service_simulation`, synchronous ForceGeneration and WaitForGenerationAsync, generator module `Attributes` defaults and `OnGenerate` invocation with `Attributes`/`Size`/`Pause` and a detached GeneratedFolder target, migration into a reused model GeneratedFolder, GeneratedFolder:SetPrimaryPart validation and PrimaryPart assignment, GenerationError updates (exposed ReadWrite per docs despite the pinned read-only flag), error placeholder clearing and re-queuing on forced failure.
The offline tests cover generation/defaults, ignored re-generation when nothing is pending, scheduled frame generation after attribute/Size/generator Source changes, forced success/failure/recovery and failed-generation requeue, ForceGeneration inside OnGenerate raising, invalid generator classes/callbacks/module syntax, argument validation for SetPrimaryPart and unparented WaitForGenerationAsync errors.
The [ProceduralModel behavior page](../engine/rook/docs/behavior/scripting/procedural-model.md) records the rules and limits.

```sh
(cd engine/rook && cargo test --offline -p rook-lua procedural_model)
```

All 6 `procedural_model` tests passed on 2026-12-19 in the native `rook-lua` harness.
No WASM package or Studio comparison was run for this slice, so yielding/timeout/undo behavior, stale attribute cleanup, exact error placeholder contents, sandbox capabilities and Studio edit-time rendering remain unverified.

## 2026-12-19 WASM mesh queries and serialization access

Can game scripts recover the same triangle from a surface projection and a ray hit?
Direct construction of four Lua integer values in `surface_hit_tuple` failed to compile on wasm32 because the mesh IDs use i64.
After conversion through mlua, the [mesh probe](../scripts/fixtures/mesh-hit.luau) passed on server and client with an EditableMesh loaded from XML.
Both queries returned the expected face and three vertex IDs, with barycentric reconstruction error below 0.00001 studs.
A ray outside the triangle missed.
The tested build rejected `AssetService:CreateEditableMesh` as unimplemented.
Test that constructor independently when available.

The [serialization probe](../scripts/fixtures/serialization-access.luau) confirmed that both game contexts reject instance serialization and deserialization with a PluginOrOpenCloud capability error.
Privileged round trips remain covered by native tests.
Neither probe establishes Studio equivalence.

## 2026-12-19 Local AssetService copies in WASM

Does a local asset copy remain usable after the source is destroyed?
The [local asset probe](../scripts/fixtures/local-assets.luau) failed at `CreateEditableMesh` on bundle `c3020519` and passed on server and client on bundle `f61638ea` (manifest SHA-256 prefixes).
A fixed-size mesh copy rejected a new vertex and returned the expected ray hit after source destruction.
The image copy retained all 24 RGBA bytes across two rows, including the untouched pixels.
A short write failed without changing the destination.
This verifies local storage and queries.
Projected painting, rendered pixels and Studio behavior require separate comparisons.

## 2026-12-19 NetworkReplicator identity

Does each simulated endpoint resolve the same joined player in its own DataModel?
The [connection probe](../scripts/fixtures/replicator.luau) found exactly one ServerReplicator on the server and one ClientReplicator on the client in WASM bundle `f61638ea`.
Each [GetPlayer](https://create.roblox.com/docs/reference/engine/classes/NetworkReplicator#GetPlayer) result matched the sole player in that context.
The client also matched LocalPlayer.
The native replication suite covers multiple clients and reconnects.
Live transport, distance-based streaming and Studio comparison remain open.
