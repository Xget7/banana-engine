# Module ownership

This repository contains the runtime, web player and editor.
The initial extraction ends at [source revision d619fcc](https://github.com/Xget7/banana-harness/tree/d619fccdae17eea7aa22c708dce49c99b46c7387), corresponding to engine revision `ec7f7ef`.
The subsequent [graphics update through 30e584f](https://github.com/Xget7/banana-harness/tree/30e584f5ebe01d79b7cc488748cec8c856f7c137) maps to `8a008d1`.
The final migration includes [the seven remaining graphics and editor commits](https://github.com/Xget7/banana-harness/compare/30e584f...114761e) through `114761e`, mapped to `7d29f43`.
The runtime and web source trees match that revision.
The editor retains its explicit versioned control adapter.
Filtering changed commit identifiers.
Earlier hashes, deployment notes and local port assignments in experiment logs describe the original checkout.
Read the [current build instructions](contributing/setup.md) before using an older command.

## External interfaces

| Direction | Required input | Result |
| --- | --- | --- |
| Harness to engine | [Probe executable](probe.md), candidate place on stdin, server and optional client assertions | Evidence for 180 simulated steps or an unsuccessful exit. The host decides whether to commit. |
| Editor to harness | Explicit [control module](../player/README.md#optional-ai-control-adapter) chosen by the host, same-origin turn or event stream | Response or activity feed. An absent or incompatible module leaves offline commands available and AI routes return HTTP 503. |

The harness owns model selection, provider credentials, budget, tool access and offline revisions.
The engine owns simulation and frame timing.
The editor owns user interaction and approval.
Neither the engine nor the editor imports the backend source tree.
An offline probe cannot authorize a live editor action.

## Internal layers

A directory names a domain or a feature.
A filename states the responsibility, such as `player/quests/repo.js` for persistence.
New features use `<domain>/<feature>/<layer>.<extension>` or a directory for a layer with several files.
Create a layer only when it has work to do.

## Direct dependencies

| Caller | May import directly | Owns |
|---|---|---|
| types | none | Value contracts and decoders |
| config | types | Defaults and settings |
| repo | config | Persistence |
| providers | utils | Host and external adapters |
| utils | none | Pure, reusable operations |
| service | repo, providers | Business decisions |
| runtime | service | Session lifecycle and commands |
| ui | runtime | Input and presentation |
| app | providers, runtime | Composition |

Read each row from caller to direct dependency.
No transitive shortcuts or imports between feature internals are allowed.
The [policy](../scripts/quality/layers.mjs) assigns existing entry points to roles and lists the few allowed bridges.
HTML entry points may load their own UI.
Only the editor control loader may import the external host module.
Tests can use their domain internals and the listed test bridges.
Production cannot import tests.
In `web` and `player`, keep Node (`.mjs`) and browser (`.js` and `.html`) implementations separate.
Connect them through HTTP or worker messages.
The [world packer](../web/server/world-packs.mjs) and the worker share one [pack format and index decoder](../web/pack-client.js).
The policy names that specific import.

## Domain owners

- `web/server` owns the lab's asset manifest, add-on contract, packages and Roblox services.
  `web/scenarios` holds the Luau inputs, still served under their original public names.
  `web/tests` holds module tests and browser support, while `web/checks` groups graphics and loading experiments.
- `player/server` owns the editor's server adapters.
  `player/quests` owns saved quests, `ticket-model.js` exposes session behavior and `tickets.js` and `planner.js` render it.
- The engine owns the Rook ABI, simulation binaries and disposable behavior probe.
  The editor model inspector depends on the Rook format and reflection crates.

## Verification

Run `node scripts/quality/audit.mjs --check` for the working tree or add `--staged` for changed imports and broken incoming references in Git's index.
The checker inspects JS and TS imports, re-exports, literal loaders, workers, HTML scripts and resource paths.
It also checks recognizable repository paths in JavaScript file access and Rust string literals.
The [Cargo check](../scripts/quality/cargo.mjs) inspects local dependencies across Rook, web builds and editor model inspector during `npm run check`.
Register each new standalone Cargo workspace there.
Rook maintains its own internal source checks.
This static check cannot infer all dynamic behavior or validate Luau, external SDKs and generated bindings.
Keep the server and browser contract tests for those edges.
