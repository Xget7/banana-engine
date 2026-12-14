# Banana interface

Keep the world in view.
A builder should be able to give an instruction, see who took it and review the result without leaving the scene.

Use the shared type roles in [player/design.css](player/design.css).
Verify live worker state in the running editor.
The standalone board only knows saved data.

| Change | Design contract |
| --- | --- |
| Prompt position, panels, colors or responsive layout | [Editor and board surfaces](docs/editor/surfaces.md) |
| Text size, weight or hierarchy | [Shared type roles](docs/editor/typography.md) |
| Transitions, reduced motion or sound | [Movement and feedback](docs/editor/feedback.md) |
| Builder assignment, pause, review or persistence | [Quest and job ownership](docs/editor/quests.md) |

## Verification

Run `npm run check` for the typography rules and structural tests.
Run `node player/tests/composer.mjs` for centering, keyboard controls, resizing and immersive mode.
Run `npm --prefix player test` for ownership, 3D preview lifetime, crew simulation and sound preferences.
Run `node player/tests/tickets.mjs` for in-world review, board updates, card surfaces, reduced motion and layouts from 320 to 1280 px.
Run `node player/tests/crew.mjs` for review actions, prompt styling and camera movement.
See [player setup](player/README.md) for local fixtures and build steps.
