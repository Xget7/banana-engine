# Editor and board layout

## Hierarchy by surface

| Surface | First read | Second read | Supporting detail |
| --- | --- | --- | --- |
| Editor | World and centered prompt | Banana sidebar and game toolbar | Session profile and sound |
| Chat | Prompt or interview question | Conversation | Context and Example |
| [Design](clearview.md#design) | Game decisions | Inline edit and progression preview | Save, Cancel and Undo |
| Job | Job name and state | Robots grouped by task | Job menu |
| Robot | Role portrait and task state | Goal and open questions | Open card, Check logs and Teleport |
| Game toolbar | Freeze Game and Export | Place or brief download | Drag grip |
| Build plan | Object and numbered steps above its builder | Player outcome, stage captures and credit estimate | Edit, Cancel and Build |
| Build row | Task title or build type | Task ID and status | Progress and pause state |
| Build in progress | Task name or build type | Description and construction steps | Pause and cancel |
| Finished build | Object and part check | Elapsed time and credits | Accept, Edit, Reject or Test parts |
| To-do board | One page heading and add action | Stage names and counts | Filters, view switch and examples |
| Task card | Title | Owner and progress | Live state and action menu |
| Task details | Editable name or live build title | Plan or review controls | Notes and comments |

Size the game canvas to the space beside the sidebar and center the loading indicator and command bar on that canvas.
The compact desktop sidebar uses 56 px.
Use the full window in immersive mode and below the desktop breakpoint.
Give the build grip and submit button equal space so the build field stays centered.
Keep visible Backpack slots in front of the composer, including after a drag or resize.
Keep the upper-right game toolbar and command bar independently movable.
Preserve the command bar position through immersive mode and reset it on reload.

Attach the workspace to the left edge for the full viewport height.
Give each robot role a distinct portrait.
Keep the profile in the footer.
Use smaller text for the profile and status than for the robot’s name.
Fold it at 920 px and below.
Opening the drawer on a narrow screen hides the composer and game toolbar.
When the creator returns to chat, close the narrow drawer and focus the answer field.
Keep long titles readable in details and let secondary controls collapse before shrinking text.

## Editor surfaces

Treat the **prompt card** as the reference for every floating editor panel.
Use its shared surface in [planner.css](../../player/planner.css) for the composer, build picker and model menu.
Use the graphite background at 90% opacity, a 20 px radius and a 6 px translucent ring around the chat.
Keep the send button muted while the input is empty.
Use one composer for the opening idea, questions, errors and follow-ups.
The field and toolbar sit directly on the prompt card without a second border or fill.
Keep a 40 px field, a 30 px send button and the toolbar in place as the interview changes state.
Hide the toolbar only when question details need the room on a short screen.
On first open, show the game idea question once in the input.
Keep the first game title and chat action together below the illustration.
The artwork, title and arrow open the same chat.
Dismiss has a separate target.
When sending fails, keep the draft editable below the alert.
Use **Visuals** to insert a reference into the prompt.
Use **Game UI** beside it to send a message to the UI agent.
**Revise** in the sidebar opens the same prompt for the selected screen.
Keep one prompt in the editor.
The sidebar lists screens and builds for review and never asks for text about a new one.
Keep **To-do** and **Import 3D** in the sidebar.
Reserve chat for prompts, interview questions and the conversation.
Keep this tab’s conversation directly above the prompt, at the same width.
The centered arrow folds the rows.
Arrows for the first and latest messages appear when the conversation overflows.
Show the creator’s portrait and send time with each message.
Show the Interviewer’s activity while a reply is pending.
The current question stays beside the answer field.
When a creator resumes an interview, remove the link token from the address bar before requesting the saved turn.
Show the original message and send time without resending the idea.
The next reply waits for the creator’s answer.
Use a small player portrait to enter free camera mode.
Group each follow-up question and its description above the answer field.
Let long answers scroll within the composer.

Once the brief has content, keep **Design** in the sidebar through construction.
Open the sketch in its own dialog inside the editor, like **To-do**.
Show early answers as read-only text and make settled decisions editable in place.
Update **Progression** as the creator types, before **Save** or **Cancel**.
Show the sales needed for the first purchase only when the sketch establishes the starting balance, reward per sale and price.
Offer a return to chat and a way to open the selected decision as an unsaved **To-do** task.

Opening the build tools leaves the world unchanged.
A marked build includes the surface name confirmed by the scene.
Keep one activity row per local build and update it in place through review, replacement and removal.
The [native card](../../player/worker-card.luau) shows each local prop plan above the builder’s helmet using a BillboardGui.
It stays in the game as the camera moves.
The title uses 15 units, the steps 13 and the estimate 12.
The translucent background has a graphite gradient and a fine edge.
Keep the chat folded by default on narrow screens during a build.
Show repeated items separately and pair each marked item with its point number.
Changing the draft or the selected sites clears the plan.
Opening a capture leaves the plan unchanged.
Only **Build** or **Build both** starts construction.
Keep the build list hidden until the scene confirms a job.
Open one selected build in the sidebar and keep its review controls available as the camera moves.
Restore focus to the selected row when closing its details.
Show batch controls only while work can be paused or resumed.

## Color and focus

- Use graphite glass, white text and a white primary action with dark lettering.
  Keep an empty send button dim and reserve color for warnings and work that needs attention.
  Keep the Banana mark and name in the sidebar.
- Keep the task board on the same dark palette.
  Separate quest cards with space and a subtle change of tone.
  Omit inner frames, inset strokes and raised bottom edges.
- Highlight worker rows on hover and show a visible focus outline for keyboard navigation.
  Keep the status text visible when the row is collapsed.
  Support arrow keys and Home on both drag grips.
- Keep the scene visible while a plan is open.
  Keep the selected build accessible by keyboard.

## 21 December 2026 | Where does a creator ask for game UI?

BE-562 followed creator feedback on an unlabeled sidebar box with a Draw button.
It was a second prompt for the UI agent and nothing said so.
The request now starts from **Game UI** in the [chat](../../player/interview/ui.jsx).
The [test](../../player/tests/game-ui.mjs) covers a request, a revision, a question and a failed send with synthetic replies.
The creator still chooses when a message goes to the UI agent.

## 21 December 2026 | Why did the chat change shape after the first answer?

BE-561 followed creator feedback on the settled chat.
The opening prompt used one surface with a toolbar.
Questions and follow-ups placed a bordered field inside the card and hid the toolbar.
At 1280 px the card measured 92 px at the opening, 156 px for a question and 76 px once settled.
The [composer](../../player/interview.css) now uses the opening layout throughout, and the opening and settled cards both measure 92 px.
Context and Example lost their side stripe.
The [interview test](../../player/tests/interview.mjs) checks the shared surface from 320 to 1280 px with synthetic replies.

The same test exposed a request for live work at startup with no adapter connected.
The [editor bundle](../../player/server/editor.mjs) now records whether an adapter loaded and skips that request.

## 21 December 2026 | Where does Point land?

BE-555 started with a ray cast only on click and a separate row of selection text.
The [client](../../player/point.luau) now uses the same [camera ray](https://create.roblox.com/docs/reference/engine/classes/Camera#ViewportPointToRay) and [world query](https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast) for the preview and the click.
A [Beam](https://create.roblox.com/docs/reference/engine/classes/Beam) connects the hand to the hit.
Red marks a face too steep for a build.
The server rechecks the surface and keeps the existing spacing and clearance rules.
The selected count and removal button share the original Point or Many slot.

The [offline test](../../player/tests/point.mjs) aimed at the wall and top of a raised platform.
The wall blocked placement, the top held the pin three studs above the baseplate, and cancellation removed the beam.
The [placement test](../../player/tests/placement.mjs) also passed single and paired picks in a larger offline scene with an empty relay cache.
The full cache replay stalled during content loading, with 18 jobs pending even after switching to serial decoding.
Repeat that replay after checking the asset loader.
A mouse can preview a surface before clicking.
Touch still picks on contact.
Check a touch device and a custom rig without either standard hand name separately.

## 21 December 2026 | Why did Respawn leave the character stuck?

BE-556 reproduced a local humanoid at zero health while the server still saw 100.
The command bar also covered the native Respawn action at 1280 by 813.
The [editor](../../player/planner.js) now clears the menu area while the native settings menu is visible.
The [client](../../player/arrival.luau) waits for the native confirmation and local death.
The [server](../../player/spawn.luau) checks the sender and character before applying the death once.

The [browser test](../../player/tests/city.mjs) cancelled once and confirmed twice at two sizes.
Both new characters had full health, movement, camera tracking and a single death sound per reset.
The native R shortcut missed the first open in the local package and worked after reopening.
Recheck the menu names and keyboard path on the next CoreScripts update.
These measurements cover the local engine only.

## 21 December 2026 | Does the loading indicator follow the canvas?

BE-554 reproduced a 144 px shift before the sidebar mounted and a 28 px shift after folding it at a window width of 1280 px.
The [layout](../../player/planner.css) now uses the canvas inset for the loading overlay as soon as the editor sizes the game.
In offline playback the indicator and canvas shared a center at 784 px with the sidebar open, 668 px folded and 640 px in immersive mode.
At 390 px they both centered at 195 px.
The shared player centers the indicator in the window before the editor styles load.
The [composer test](../../player/tests/composer.mjs) checks the visible indicator during startup.

## 21 December 2026 | Does the HUD leave the active item reachable?

BE-552 followed creator feedback that the HUD used too much color.
The [composer](../../player/planner.css) and [task board](../../player/tickets.css) share graphite glass and white actions.
The [worker plan](../../player/worker-card.luau) uses a translucent graphite gradient in the scene.
The [interview test](../../player/tests/interview.mjs) checks the dim empty send button and dark lettering on white once a message is ready.

During offline playback at 390 by 844, a missing content warning covered part of the active item.
Moving the warning below the toolbar let the canvas receive the tap at the slot while the warning remained clickable.
At 320 by 568 the task form now stacks the owner and stage fields so both selections fit.
The offline run verified the HUD with incomplete scene content.
Check the contrast again with the full asset cache.

The first desktop capture showed the chat centered on the full canvas.
At 1280 px with a 288 px sidebar, this put the chat 144 px left of the visible play area's center.
Centering only the chat left the camera and native item slots behind.
The editor now sizes the canvas before the first frame and moves its left edge when the sidebar folds.
Folding the sidebar during startup left the simulation at 992 px while the renderer had grown to 1224 px.
The [editor client](../../player/city.js) sends the current viewport when the first frame arrives.
Repeating that test gave both sides 1224 px.
The [composer test](../../player/tests/composer.mjs) measures both sidebar states, immersive mode and the reset after dragging.
At 1512 px the canvas and chat centers measured 900 px with the sidebar open and 784 px with it folded.
The supplied HTML and dark styles gave the opening prompt a 512 by 92 px box with a 40 px input.
Banana retains its shared system font.

The [worker test](../../player/tests/build-plan.mjs) checks projected bounds inside the canvas and translates clicks to page coordinates.
At 320 by 568 the missing content warning intercepted the close button on the worker’s result.
The warning now waits until the card closes on narrow screens.

## 20 December 2026 | Can a creator still select a tool after a failed send?

BE-551 began with a title crossing the illustration and a failed send repeating the opening question.
Comparing six layouts at sidebar width favored a frosted footer with a single action.
The [workspace test](../../player/tests/workspace.mjs) checks that the title clears the image and the close button remains independent.
The [interview test](../../player/tests/interview.mjs) simulates a failed request, resizes to 320 by 568 and retries the unchanged draft.

Reserving space below the composer left the Lantern behind the HUD when the two overlapped.
The [drag test](../../player/tests/composer.mjs) reproduced that failure by checking which element receives the click.
The Backpack and world share one canvas, so lifting the entire canvas would obscure the editor.
The [local client](../../player/arrival.luau) reports visible slot bounds when the Backpack layout changes.
The [item bridge](../../player/items.js) clips those rectangles out of the composer so the native image and input stay together.
The [composer](../../player/planner.js) tracks the bottom center of the game canvas during a drag.
In Banana the 60 px dock intersects the top 5 px of the Lantern slot.
This covers native hotbar slots in the editor.
Check the separate inventory window and tooltips independently.

## 20 December 2026 | Can the picker show what Banana actually renders?

BE-511 replaced the animated drawings with [local captures](../../player/README.md#visual-previews).
The [avatar stage](../../player/tests/preview-motion/stage.luau) loads the installed R15 wave, run, jump and dance tracks through the avatar’s Animator.
Jump includes a vertical arc to show the pose in flight.
The [effects stage](../../player/tests/preview-effects.mjs) uses particle emitters and packaged textures.
The [prop stage](../../player/tests/preview-props.mjs) draws the four local recipes from the build controller.
All eight clips showed motion at 320 by 240 and 30 frames per second.
The browser test checked playback, pause under reduced motion and insertion without sending.
A CoreGui wait warning during capture left the previews free of game controls.
These results cover Banana WebGPU with local packages and cached assets.
Studio was not tested.
The next check is to compare a selected motion against the creator’s own rig.

At 14 to 16 seconds in the supplied recording, the history control moves above the conversation.
The earlier editor repeated the active question and left the control between the two copies.
In the [updated interview](../../player/interview/ui.jsx), history ends with the creator’s last message while the active question stays beside the answer field.
At 320 by 568 the first pass put the collapse control over the game toolbar.
Reserving its measured height kept both controls visible.
The [interview test](../../player/tests/interview.mjs) covers the stack order, scroll controls and draft preservation using synthetic replies.

## 20 December 2026 | Where does history belong?

BE-509 retires the switch example and removes the sidebar’s list of brief versions.
The chat arrow opens the conversation until reload.
A robot’s log shows observed task changes.
The [interview test](../../player/tests/interview.mjs) kept a draft through opening and closing the conversation.
The [workspace test](../../player/tests/workspace.mjs) exercised task logs with a simulated coordinator.
The [camera test](../../player/tests/camera.mjs) checked that Teleport moves the view to a supplied location while simulation stays paused.
A task without coordinates has no Teleport action.
The camera can only show loaded content.

## 20 December 2026 | What can a visual preview promise?

The retired demo used a fixed scene for every idea.
Before BE-511 the picker illustrated motion and effects with eight SVG clips.
Choosing a name only edited the draft.

In a separate Banana WebGPU run with the complete local packages, the [effects fixture](../../web/checks/graphics/vfx.mjs) drew 245 particles in two calls.
The [idle test](../../player/tests/idle.mjs) measured a largest limb step of 0.11 studs.
The default package directory lacked the particle textures and avatar meshes.
These results cover the fixtures in Banana.
Studio and arbitrary imported assets remain untested.

For an idea-specific preview, start from one player action and one observable result in the creator’s brief.
Check whether the engine can execute both and resolve the resources first.
A future trial should run that interaction in an isolated scene, then compare the result with the brief.
Keep the brief in text when that check fails.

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
That version of the [Banana workspace](../../player/interview/ui.jsx) showed the selected player and this tab’s brief history.
At the time, **Visuals** searched four local props and inserted the selected name into the draft.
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
