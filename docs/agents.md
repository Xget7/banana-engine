# Use Banana Engine with an agent

This guide is for an agent that builds or tests a Roblox place with Banana Engine.
To change the engine itself, follow [AGENTS.md](../AGENTS.md) and the [contribution steps](../CONTRIBUTING.md).

An agent needs a shell and access to the place file.
Banana Engine has no MCP server, and every tool here is a command.

## Give your agent these instructions

Copy this block into the `AGENTS.md` or `CLAUDE.md` of your game and replace both paths.

```md
## Testing with Banana Engine

The engine is at /absolute/path/to/banana-engine.
The place is /absolute/path/to/place.rbxlx.
Read docs/agents.md in the engine before the first check.

After each change to the place:

1. Write a Luau check for the behavior that changed, and see it fail before the change.
2. Run it with engine/probe.mjs and read the last line and the exit code.
3. Photograph the result when the change is visible, and open the pictures.
4. Look up an API that misbehaves in docs/differences.md before changing the game to work around it.

Report what you ran and what it printed.
Banana Engine covers part of Roblox, so say which behavior still needs a check in Roblox Studio.
```

## Prepare the engine

[Install and build it](../README.md#install) once.
The commands below need `web/browser.js` and `web/browser.wasm`, which `npm run build` creates.
Run them from the engine's root unless the example changes directory, and use absolute paths for your own files.

## Choose a command

| Question | Command |
| --- | --- |
| What is in this place? | [`cargo xtask dump`](#read-a-place) |
| What do its scripts print? | [`cargo xtask run-headless`](#run-its-scripts) |
| Does this behavior work? | [`node engine/probe.mjs`](#check-a-behavior) |
| How do 64 rendered clients perform in a synthetic battle? | [Fleet benchmark](../engine/rook/docs/roadmap/m21-performance-and-scale.md#multiplayer-stress-tests) |
| What does this model look like? | [`node web/photos/photograph.mjs`](#photograph-a-model) |
| How does it play? | [`npm start`](#play-it) |

## Read a place

```sh
cd engine/rook
cargo xtask dump /absolute/path/to/place.rbxlx --properties --depth 3
cargo xtask source /absolute/path/to/place.rbxlx DoorScript
```

`dump` prints the instance tree with its properties, and `source` prints every script whose full name contains the text you give.
The first run compiles the tools.

Banana Engine does not edit place files for you.
Edit an `.rbxlx` as XML or build the place with your own tools.
`cargo xtask roundtrip place.rbxlx` reports anything the engine would lose or change when it reads your file.

## Run its scripts

```sh
cd engine/rook
cargo xtask run-headless /absolute/path/to/place.rbxlx --seconds 10 --join
```

This runs the server scripts for ten seconds of game time and prints their output and errors.
`--join` adds a player and runs the client scripts.
`--script extra.luau` also runs a file on the server, and `--key One` or `--click 640,360` acts as the player.

## Check a behavior

```sh
node engine/probe.mjs banana-probe-v1 server.luau client.luau < /absolute/path/to/place.rbxlx
```

The place runs for one second of game time, the checks start, and the place runs for two more.
Each file is the body of a function that has to return `true` within those two seconds.
The client file is optional.

This server check drops a box on a pad that should open a door.

```lua
local door = workspace:WaitForChild("Door", 1)
local pad = workspace:WaitForChild("Pad", 1)
assert(door and pad, "the place has no Door or no Pad")
local box = Instance.new("Part")
box.Position = pad.Position + Vector3.new(0, 4, 0)
box.Parent = workspace
task.wait(1)
assert(door.CanCollide == false, "the door stayed closed")
return true
```

| Result | Last line | Exit code |
| --- | --- | --- |
| Passed | `banana-probe-v1 behavior=passed steps=180 server=passed client=passed` | 0 |
| Failed | `behavior=failed` and the reason | 1 |

An error in any script of the place also fails the check.
Lines that start with `[rook] WARN` report missing assets or web requests and do not fail it.

## Photograph a model

```sh
node web/photos/photograph.mjs /absolute/path/to/place.rbxlx --model /absolute/path/to/model.rbxmx --out out/photos
```

This adds the model to the place, runs it and writes four PNG files, one per second.
`--shots` sets up to four times and cameras.

```sh
node web/photos/photograph.mjs web/baseplate.rbxlx --model /absolute/path/to/model.rbxmx --out out/photos \
  --shots '[{"t":2,"camera":{"position":[30,20,30],"lookAt":[0,5,0],"fov":60}}]'
```

It needs [Chrome with WebGPU](../web/chrome.mjs).

## Play it

```sh
WORLD=/absolute/path/to/place.rbxlx npm start
```

Open `http://127.0.0.1:4173/?play&nocore` in a browser with WebGPU.
An agent with a browser tool can use the same address to walk, press keys and take screenshots.
Restart the command after changing the place file.

## MCP servers

| Server | Use |
| --- | --- |
| A browser server, such as [Playwright MCP](https://github.com/microsoft/playwright-mcp) | Play the place at the address above |
| [Roblox Studio MCP](https://create.roblox.com/docs/studio/mcp) | Compare a result with Studio, which decides when the two disagree |

Both are optional.

## Connect an agent to the editor

The editor can send its chat to a server module you write.
Start it with `CITY_CONTROL=/absolute/path/to/adapter.mjs` and follow the [adapter contract](../player/README.md#optional-ai-control-adapter).
The module makes the model calls and holds the credentials.
The engine runs without one.

## Limits

- Scripts run on your computer without a security sandbox, so use places you trust.
- A pass here does not prove the same result in Roblox, so check [known differences](differences.md) and test in Studio before publishing.
- Web requests, including avatars, do not work in `engine/probe.mjs`.
- Without the Roblox client packages, characters use a stand-in body and do not animate.
