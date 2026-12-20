# Editor and board layout

## Hierarchy by surface

| Surface | First read | Second read | Supporting detail |
| --- | --- | --- | --- |
| Editor | World and centered prompt | Banana sidebar and game toolbar | Session profile and sound |
| Game idea | First idea or current question | Answer field and optional example | Brief history, undo and edit |
| Robots | Game Interviewer and task states | Task goal and open questions | Edit goal or confirm cancellation |
| Game toolbar | Freeze Game and Export | Place or brief download | Drag grip |
| Build row | Quest title or build type | Quest ID and status | Progress and pause state |
| Build in progress | Quest name or build type | Description and construction steps | Pause and cancel |
| Ready plan | Finished object | Title, Test, Edit and Accept | Notes, steps and Reject |
| Quest board | One page heading and add action | Stage names and counts | Filters, view switch and examples |
| Quest card | Title | Owner and progress | Live state and action menu |
| Quest details | Editable name or live build title | Plan or review controls | Notes and comments |

Center the command bar on the **viewport** when the editor opens.
Give the build grip and submit button equal space so the build field stays centered.
Leave room below the prompt for the game hotbar.
Keep the upper-right game toolbar and command bar independently movable.
Preserve the command bar position through immersive mode and reset it on reload.

Attach the workspace to the left edge for the full viewport height.
Keep the brief history above the scrolling task list and the profile in the footer.
Fold it at 920 px and below.
Opening the drawer on a narrow screen hides the composer and game toolbar.
Selecting **Game Interviewer** closes the narrow drawer and focuses the answer field.
Keep long titles readable in details and let secondary controls collapse before shrinking text.

## Editor surfaces

Treat the **prompt card** as the reference for every floating editor panel.
Use its shared surface in [planner.css](../../player/planner.css) for the composer, build picker and model menu.
Use a subtle edge and shadow with a darker fallback where backdrop blur is unavailable.
On first open, show the game idea question once in the input.
Keep **Visuals** and **Play example** below it.
Only mount the [example](../../player/interview/runtime/example.js) on request.
With reduced motion, render the final scene for each choice.
Group each follow-up question and its description above the answer field.
Let long answers scroll within the composer.

Hide the build list until the first command.
Open one selected build in the sidebar and keep its review controls available as the camera moves.
Restore focus to the selected row when closing its details.
Show batch controls only while work can be paused or resumed.

## Color and focus

- Use blue-black glass, white text and saturated electric blue for primary actions.
  Keep the Banana mark and name in the sidebar.
- Keep the Quests board on the same dark palette.
  Separate quest cards with space and a subtle change of tone.
  Omit inner frames, inset strokes and raised bottom edges.
- Highlight worker rows on hover and show a visible focus outline for keyboard navigation.
  Keep the status text visible when the row is collapsed.
  Support arrow keys and Home on both drag grips.
- Keep the scene visible while a plan is open.
  Keep the selected build accessible by keyboard.

## 19 December 2026 | Can a creator steer a worker without starting a build?

The [editor](../../player/interview/ui.jsx) separates the interview, host workflows and local construction.
Opening **Robots** reads released jobs through the [workflow adapter](../../player/interview/runtime/workflow.js).
The list refreshes every three seconds while open and visible until an error requires a manual refresh.
An offline coordinator, an invalid response and an empty job list have different states.
Waiting tasks show the worker’s questions as text.
An open job supports a goal correction or confirmed cancellation of a task or the entire job.
The host owns dispatch and approval.

The [workspace test](../../player/tests/workspace.mjs) used a simulated coordinator over the baseplate.
It checked the dock and drawer from 320 to 1280 px, task updates, correction and both cancellation scopes.
No local build appeared during those operations.
A malformed snapshot required a fresh status read before editing could resume.
The test does not dispatch specialists or verify their output.
The next check is to follow an authorized job from release to review in the editor.

## 19 December 2026 | Which controls came from the recording?

The recording showed worker hover and status at 2–6 seconds, a toolbar drag at 12 seconds, visual choices at 19–21 seconds and a model menu at 29 seconds.
The [Banana workspace](../../player/interview/ui.jsx) uses the selected player and this tab’s brief history.
**Visuals** searches four local props and inserts the selected name into the draft.
The [asset importer](../../player/models.js) opens separately from the gallery.
The editor has no data source for friend counts, balances or model settings.
The [workspace test](../../player/tests/workspace.mjs) compares the original place download with the input file and checks that the game stays frozen during a toolbar drag.
Hover and keyboard actions open task details and focus the goal editor.
After a bottom-edge drag, the export menu opens upward and preserves the source file extension.
At 1920 by 1080, the component captures measured a 288 px sidebar and a 510 by 94 px composer.
A 320 px capture showed the drawer handle overlapping the gallery.
Opening the gallery now hides the narrow handle until the gallery closes.
A search for “tree” also returned street lights, so matching now starts at a word boundary.
The [interview test](../../player/tests/interview.mjs) checks keyboard selection, draft preservation and gallery bounds.
The next check is a creator session with unfamiliar assets and an actual job awaiting feedback.
