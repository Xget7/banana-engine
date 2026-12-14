# Banana interface

Keep the world in view.
A builder should be able to give an instruction, see who took it and review the result without leaving the scene.

## Hierarchy by surface

| Surface | First read | Second read | Supporting detail |
| --- | --- | --- | --- |
| Editor | World and centered build prompt | Project and active workers | Session and key hints |
| Worker row | Quest title or recipe | Builder and quest ID | Current step, progress and pause state |
| Build in progress | Quest name and worker | Description and recipe steps | Pause and cancel |
| Ready plan | Miniature above its owner | Title, Test, Edit and Accept | Expand the title for notes, steps and Reject |
| Quest board | One page heading and add action | Stage names and counts | Filters, view switch and examples |
| Quest card | Title | Owner and progress | Live state and action menu |
| Quest details | Editable name or live build title | Plan or review controls | Notes and comments |

Center both the command bar and its text field on the **viewport** when the editor opens.
Give the grip and submit button equal space, regardless of the rail width.
Leave room below the prompt for the game hotbar.
Keep a deliberate drag through immersive mode and reset it on reload.
Start with the rail folded at 920 px and below.
Keep long titles readable in details and let secondary controls collapse before shrinking text.

## Typography

Use the system sans-serif stack and the roles in [player/design.css](player/design.css) across the editor and the board iframe.
Use `font: var(--type-item)` for a card title and `font: inherit` for a control that follows its parent.
Keep the browser root size intact so rem values follow the user's text preferences.

| Role | Size at a 16 px root | Weight | Use |
| --- | --- | --- | --- |
| page | 28–40 px | 700 | Board heading |
| title | 22 px | 700 | Dialog heading and loading message |
| section | 18 px | 700 | Column names and Banana wordmark |
| item | 16 px | 600 | Project, quest and selected build names |
| input | 16 px | 400 | Prompt and editable titles |
| body | 14 px | 400 | Descriptions and comments |
| label | 14 px | 600 | Controls and field labels |
| meta | 12 px | 400 | IDs, counts and supporting text |
| tag | 12 px | 600 | Status badges, compact actions and tabs |

Prefer spacing and grouping before adding emphasis.
Keep each role in the shared stylesheet and change its contract and tests together.
The loading mascot uses em units for drawing geometry only.

## Editor surfaces

Treat the **prompt card** as the reference for every floating editor panel.
Use its shared surface in [planner.css](player/planner.css) for the planner, worker controls, build picker and model menu.
Keep the 19 px corners, translucent slate, subtle outline and shadow together in one rule.
Use the prompt's two rows for a worker plan.
Put the portrait, title and close control first and keep one yellow primary action below.
Render text and controls at browser resolution.
Let the game camera project each worker's head and lift the 3D miniature clear of the panel.
Keep the title and result visible.
Expand the title to read notes, inspect steps or reject the build.
Show batch controls only while work can be paused or resumed.
Keep idle labels to names and avoid a second feed repeating the worker list.

## Color, surfaces and motion

- Keep editor panels dark slate so the world stays prominent.
  Pair Banana yellow `#ffda58` with dark ink `#172338` on primary actions.
  Use `#ffe48a` for hover.
- Use the curved Banana mark, crew portraits and a sky background to add character.
  Keep reading surfaces quiet.
  Separate white quest cards with space and a tinted tray.
  Omit inner frames, inset strokes and raised bottom edges.
- Reserve outlines for focus and selection.
  Pair state colors with visible words or icons.
  Support keyboard actions alongside dragging.
- Keep the scene visible while a plan is open.
  Keep the rail clear of the selected character and restore it on dismissal.

## Movement and sound

| Interaction | Response |
| --- | --- |
| Hover or press | Small lift or compression over 140 ms |
| Switch views or open the rail | Slide from the direction of the selected view over 180 ms |
| Open the board | Fade and travel up to 8 px over 200 ms |
| Move a quest | Carry the card from its previous slot to its destination over 240 ms |
| Finish building | Raise the miniature into place once over 320 ms |
| Open a plan | Lift the controls above the owner over 140 ms |

Prefer position and opacity changes that preserve the layout.
Keep progress updates still and silent.
Honor reduced motion in the editor, board iframe and 3D previews.
Allow a short tap on deliberate actions, a rising interval on review and a resolving chord on acceptance.
Use the shared [feedback module](player/feedback.js) and respect the speaker switch on reload.
Do not change game audio when the interface is muted.

## One quest, one live build

Use the saved quest ID to link the editor and board.
Render a single card for a linked build, retaining the author's title.
Use the session job ID for actions.
The assigned builder owns review unless the user chooses Pixel as the quest helper.
In that case the free builder performs the work and Pixel owns review.
A worker may handle many builds over time, so a name cannot identify a job.

| Runtime event | Board | Editor |
| --- | --- | --- |
| Build starts | Building | Show the assigned worker and actual steps |
| Builder or crew pauses | Building, paused | Keep the last step and offer resume |
| Work reaches review | Try it | Show a miniature and open test, accept, edit and reject above the owner |
| Accepted | Done! | Move the result to Builds |
| Rejected or removed | Ideas | Clear the active assignment |

The running scene owns progress.
Select a working builder to see live details in the editor.
When the job is ready, replace those details with a [3D miniature](player/review-models.luau) made from the completed parts.
Keep every miniature local, nonblocking and free of lights or executable children.
Anchor the [review controls](player/planner.js) to the [projected head position](player/crew-review.luau) and keep them out of the sidebar, even if the owner leaves the camera view.
Offer a directional hint and restore the pinned plan when its owner is visible again.
The standalone board shows saved plans and outcomes for this browser origin.
Only the board opened inside the scene can report that session's live jobs.
For future remote workers, validate the session, job and quest IDs together and discard stale updates by sequence number.
Show when the connection is lost and wait for a fresh snapshot before enabling actions.

## Verification

Run `npm run check` for the typography rules and structural tests.
Run `node player/tests/composer.mjs` for centering, keyboard controls, resizing and immersive mode.
Run `npm --prefix player test` for ownership, 3D preview lifetime, crew simulation and sound preferences.
Run `node player/tests/tickets.mjs` for in-world review, board updates, card surfaces, reduced motion and layouts from 320 to 1280 px.
Run `node player/tests/crew.mjs` for review actions, prompt styling and camera movement.
See [player setup](player/README.md) for local fixtures and build steps.
