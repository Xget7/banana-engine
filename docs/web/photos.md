# Photograph pending work

[`web/photos/photograph.mjs`](../../web/photos/photograph.mjs) plays a private copy of a place with the pending work in it and returns up to four 640x360 PNG photos.

```js
photograph({ place, model, shots, signal, deadline }) // [{ png, width, height, at }]
```

```sh
node web/photos/photograph.mjs web/baseplate.rbxlx --model work.rbxmx --out out/photos
```

| Option | Value |
| --- | --- |
| `place` | `.rbxl` or `.rbxlx`, read and never written |
| `model` | Optional `.rbxm` or `.rbxmx` |
| `shots` | One to four `{ t, camera }` with `t` rising from 0 to 30 seconds, by default 1, 2, 3 and 4 |
| `camera` | Optional `{ position, lookAt, fov }`, otherwise the third-person camera facing the work |
| `deadline` | Milliseconds for the whole set, by default 90000 |

## In the editor

The editor passes `photograph` to a [control adapter](../../player/README.md#optional-ai-control-adapter) that exports `openPhotos`.
The adapter decides what to photograph, keeps the photos and serves them.

## One set

1. `photograph.mjs` starts `booth.mjs` in its own process group with a temporary folder and an environment without keys.
2. The booth opens the [web player](setup.md) in headless Chrome through `web/tab.mjs`.
3. When the place is ready, `stage.luau` revives the avatar if needed, inserts the model as Accept does and stands the avatar beside it.
4. `page.js` stops the simulation at each shot time, so the photo shows that step.
5. The process group and the folder are removed after success, failure, abort or the deadline.

Time zero is the step at which the work enters the place.
`at` is the simulated second of the photo, up to 3 seconds later than asked when content is still loading.

## Limits on the scripts

The scripts run in WebAssembly inside Chrome's sandbox.
The booth, its server and Chrome get no API key or token from the environment.
Chrome reaches no name or address except `127.0.0.1`, `HttpService` requests are refused, and the relay forwards only Roblox content and avatar reads.
A script still chooses which Roblox assets are asked for, and can load whatever the shared relay cache holds, including assets an earlier keyed run fetched.
`CHROME_SANDBOX=off` removes the outer sandbox, so do not use it for generated scripts.
