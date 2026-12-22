# Studio models in BananaEngine

Open [the local player](http://127.0.0.1:4173/?play) and select **Import 3D** in the sidebar or the plus menu.
Choose a local model file, drop it onto the panel, or enter a Roblox model ID or asset link.
For a wearable used as a simple light, **Import gear as a light** imports only the handle.

The local Rust inspector reads XML and binary files using Rook's format and reflection crates.
Expand **Compatibility report** to inspect the root objects, class counts, script count, asset references, unrecognized properties and unresolved links.
A class name in the database says the engine recognizes its serialized identity.
Check gameplay separately.

**Insert ahead** moves the group together in front of the player.
**Keep saved coordinates** preserves authored positions, useful for structures designed for a specific world.
Top-level Tools go to the backpack and top-level ScreenGuis go to PlayerGui.
Other roots go to Workspace.
Nested items stay with their parents.
Missing dependencies, permissions and differences in simulated services can affect behavior.

Scripts are blocked by default.
**Run trusted scripts** retains authored enabled states.
Imported scripts share the current simulation and may change objects outside the imported tree.
**Remove** destroys the imported roots.
Reload the tab to reset the session.
This player does not write changes into the source map.

Local uploads are limited to 32 MiB.
The server retains the last four inspected models in memory for up to five minutes.
Select the file again if its inspection has expired.
The runtime diagnostics use root names and asset IDs to match messages, so they can miss indirect dependencies or show an unrelated message with the same name.

## Verification

In the [BananaEngine player directory](../../player), use the following checks.

- `cargo test --offline --manifest-path model-inspect/Cargo.toml -- --nocapture` checks reference diagnostics and the XML and binary class-name round trips into Rook's instance tree.
- `node --test tests/model-server.test.mjs` checks the running player, invalid files and byte preservation.
- `bash models-test.sh` runs the browser integration test with a small baseplate.
  Set WORLD to a place's absolute path to use that world.
  It uses the shared web runner with an isolated test add-on, exercises both script settings and loads a binary R6 model.
  The published-ID response is a local fixture.
- `sh start-city.sh` builds the inspector and starts the local player in place of the one that is running.
