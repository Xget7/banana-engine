# Banana interface

Keep the world in view.
Creators can start a build, follow its progress and review the result without leaving the scene.

Use the shared type roles in [player/design.css](player/design.css).
Verify previews and queued work in the running editor.
The standalone board only knows saved data.

| Change | Design contract |
| --- | --- |
| Prompt position, panels, colors or responsive layout | [Editor and board surfaces](docs/editor/surfaces.md) |
| Text size, weight or hierarchy | [Shared type roles](docs/editor/typography.md) |
| Transitions, reduced motion or sound | [Movement and feedback](docs/editor/feedback.md) |
| Saved tasks and queued work | [Tasks and queued work](docs/editor/quests.md) |

## Verification

Run `npm run check` for the typography rules and structural tests.
Run `node player/tests/composer.mjs` for centering, keyboard controls, resizing and immersive mode.
Run `npm --prefix player test` for single-player startup, point selection, saved tasks and sound preferences.
Run `node player/tests/tickets.mjs` for the empty board, task updates, card surfaces, reduced motion and layouts from 320 to 1280 px.
Run `node player/tests/omnibox.mjs` for requests, previews, approval and undo with a simulated host.
See [player setup](player/README.md) for local fixtures and build steps.
