# Use the Banana editor

[Start the player](../../player/README.md) and open [Banana](http://127.0.0.1:4173/?play).
A tab without a saved brief opens the game interview above the hotbar.
A tab with a saved brief opens the local build controls.

## Game idea

The first message goes to the Game Interviewer, even if it matches a local command such as “Build a bench”.
With no interview provider, Banana saves the idea as a local brief.
Cancelling a pending first reply keeps the draft.
The interview never starts construction or releases a job.

**Visuals** shows [local engine captures](../../player/README.md#visual-previews) of four animations, four effects and four props.
Search covers all three groups.
A selection inserts its name at the cursor and leaves the draft unsent.
The sidebar offers **To-do** for the task board and **Import 3D** for the [Studio model importer](studio-models.md).
The arrow above the conversation shows or hides earlier messages without changing the draft.
The latest question stays above the outlined reply field.
**Context** reveals the background to the question.
**Example** shows one possible answer when the Interviewer supplies one.
Opening either closes the other and leaves the draft and game brief untouched.
The two smaller arrows jump to the first or latest message in a long conversation.

**Game Interviewer** reopens the interview.
Chat holds prompts, interview questions and the conversation.
Reloading the tab keeps the latest brief and clears the conversation, unsent text and undo history.

## Design

Once the brief has content, **Design** in the sidebar opens a dialog inside the editor.
It stays available during builds.
Early interview answers are read-only.
In a settled sketch, selecting a decision opens it for editing in place.

For a player starting with zero coins, changing **Rewards** from five coins per carrot to four immediately updates the **Progression** preview.
A 20-coin sprinkler now takes five sales instead of four.
**Save** updates the sketch in this tab.
**Cancel** leaves it untouched and **Undo** restores the previous version after a save.
The next interview prompt and **Export** use the same saved sketch.

From **Design**, the creator can focus chat or open the selected decision in **To-do** as an unsaved task draft.
Neither action sends a message.
Design edits stay local and never call a model, start a job, change the world or publish.

## Workspace

**New project** opens with an illustrated invitation in the sidebar.
**Start in chat** focuses the composer and offers three ideas when the draft is empty.
Choosing an idea fills the draft for editing.
Only sending it starts the interview.
Typing an original idea closes the suggestions.
The plus button opens the same ideas beside **Visuals** while the draft is empty.

Dismissing the tutorial hides it for the rest of the tab.
Opening the build tools focuses the build command without sending it.
The Active list shows actual construction.
Expanding Robots or displaying builds makes room for the work by hiding the tutorial.
The Game Interviewer’s own status stays beside its portrait.
Each job released by an [attached coordinator](../../player/README.md#optional-ai-control-adapter) groups the robots working on its tasks.
**Open card** shows a robot’s goal and questions.
**Check logs** shows the task states and attempts the editor observed during this session.
When the coordinator supplies a task location, **Teleport** moves the camera there.
**Edit goal** opens the task text and **Save goal** sends the correction.
**Cancel task** applies to one task.
Only the job menu offers **Cancel job**.
The speaker controls interface sounds independently of game audio.

Folding the desktop sidebar keeps the project actions, sound and immersive mode available as icons.
The game and command bar share the space beside it.
The command bar and the game toolbar move independently.
Drag either grip or focus it and use the arrow keys.
Double-click the grip or press Home to reset that control.
During a follow-up question, the heading also moves the command bar.

**Freeze Game** pauses the local simulation.
The player icon on the composer freezes the world and lets the creator move through the loaded scene.
Drag to look around, use WASD to move, E to rise and Q to descend.
Shift speeds up movement.
Escape or the camera button returns to the player and restores the previous freeze state.
**Export** offers the original file for a local place and the current brief as text when available.
The original file excludes edits made during play.
F8 resumes a frozen game and hides the editor.
Press Escape or F8 to restore the editor.

## Local builds

The local parser handles street lights, benches, trees and paths.
Outside placement mode, an unrecognized command opens an unsent interview draft.
Point (Q) selects one flat surface.
Many (M) selects two sites at least eight studs apart.
Click them in build order, then enter one build type to repeat or two joined by “and”.
Clear or Escape discards the selection.
Before construction, each builder presents the plan in the scene.
The four [stage captures](../../player/README.md#plan-captures) open individually.
Each shows the recipe in an isolated scene.
The estimate is zero credits because these four commands run locally without inference.
**Edit** restores the command for changes.
**Cancel** removes the proposal and keeps the draft.
With two builders, **Next plan** and **Back** switch between them.
Only **Build** or **Build both** starts the reviewed work.
The server checks both sites again before placing the first part.
A blueprint shows each layer as the solid pieces settle into place.
Up to two builds can be active, including builds awaiting review.

Open **Active** and select a build to pause, resume or cancel it.
The builder reports the actual part check and elapsed simulation time, including pauses.
**Test parts** repeats the check for names, sizes, positions and extra or missing parts.
This check leaves player movement and gameplay untested.
**Edit** previews a replacement at the same location and **Replace** starts it.
**Accept** keeps the result for this session.
**Later** closes the card and leaves the review in **Active**.
**Reject build** removes the result.
Select a kept build in **Accepted** to remove it.

## To-do

Open the [To-do board](http://127.0.0.1:4173/tickets) to plan without loading the game.
Choose **To-do** in the editor to include live construction.
The **Settings** menu hides sample tasks.
Press / to search.

Give a task a name and choose a build under **Build in the world**.
**Open in editor** carries the task into the game.
**Build now** starts construction.
Open the task in **Active** to see its notes and progress.
In the board’s **Try it** column, test, accept or reject the same build.
Acceptance moves the task to **Done!** and rejection returns it to **Ideas**.
[Task outcomes](quests.md) stay in this browser for the current origin.
Live progress and world changes last for the session.

## In-world controls

The [BananaEngine add-on](http://127.0.0.1:4173/?play) uses the installed Backpack CoreScript for slots, selection and numeric input.
Press E by the blue beacon to pick it up.
Open **Import 3D** for the gear-as-light importer.

## 18 December 2026 | What put extra players in Clearview?

The [original demo](../tickets/CITY-001.md) added three simulated players in the editor and started a streetlight build on arrival.
The [startup regression](../../player/tests/planner.mjs) first failed because a build followed the ready event without a command.
We removed character creation, automatic work, overhead reviews and the inference controls from the [editor add-on](../../player/addon.mjs).
The [server](../../player/planner.luau) advances explicit builds directly.
The [editor](../../player/planner.js) reviews them by job ID.
The optional control module stays available to the host.

Loading the same place in Banana with and without the add-on produced the same 365 startup error entries in the first 120 steps of the local headless run.
The add-on run had one player on both sides and no build until a manual command.
A bench could be started and cancelled.
The comparison covers local startup only.
Studio equivalence and the health of the place’s own scripts remain unverified.
Repeat after changing the runtime or add-on and investigate changes to the baseline separately.

The browser placement check initially missed the ground at every sampled point.
The default package directory contained fonts and no camera CoreScripts.
With the [complete local packages](../contributing/testing.md#web-test-inputs) and cached relay responses, the same test passed single and paired placement.
Verify the package source before changing camera or ray calculations.

## 21 December 2026 | Why move design decisions out of chat?

The creator found the separate selection, chat correction and review steps too complex.
The [Design dialog](#design) puts the edit and its effect together and keeps the conversation clear.
The [decision test](../../player/tests/decisions.mjs) checked the separate dialog with a simulated reply at 1280 px and offline input at 320 px.
The sales count changed from four to five and the chat draft survived editing, undo and the unsaved task handoff.
The [interview test](../../player/tests/interview.mjs) checked the next request against the saved decision without a live model.
The local preview calculates from an existing sketch and cannot generate a full game plan.
In the next trial, watch whether a creator finds **Design** and notices the extra sale before saving.

## 20 December 2026 | Can the first action teach the chat?

BE-550 replaced the numbered stages with one illustrated invitation.
[Sweat’s missions](https://dribbble.com/shots/23505298-Onboarding-Missions-System) informed the visual hierarchy.
[Roblox’s contextual tutorials](https://create.roblox.com/docs/production/game-design/onboarding-techniques) informed the choice to practice in the real composer.
The [workspace test](../../player/tests/workspace.mjs) selected an idea, tried an original draft and dismissed the tutorial without an interview request or a saved brief.
At 320 pixels wide all three choices fit above the input.
The first visual review found a repeated start action and a clipped preview.
The invitation now hides its action while choices are visible, and longer previews scroll.
The [interview test](../../player/tests/interview.mjs) used simulated replies and the [build test](../../player/tests/builds.mjs) used local jobs.
In a creator trial, watch whether people edit a suggestion before sending and recognize when the brief is ready.

## 20 December 2026 | Can the creator tell when building starts?

BE-549 uses the [current interview card](../../player/interview/ui.jsx) to mark a stage.
A count of answers would treat a one-message idea and several corrections as different amounts of progress.
The [interview test](../../player/tests/interview.mjs) stepped through cancellation, a follow-up, review, undo and opening the build controls.
The roster stayed empty and opening the tools issued no request.
The [local build test](../../player/tests/builds.mjs) then verified the Build stage with two real local jobs.
These checks used a simulated interview and a local scene.
The editor still restores only the brief text on reload, so the stage cannot certify that a creator approved it.
In the next creator trial, check whether a first-time creator can distinguish reviewing a brief from starting a job.

## 20 December 2026 | What should a creator see before answering?

In BE-518 an independent reviewer compared the same tycoon question at desktop width and at 320 px.
The background alone occupied four lines on the narrow screen.
Both disclosures now start closed.
The [question styles](../../player/interview.css) pair the open label with a fine rule and a turning chevron.
The reviewer found that a permanently cyan label looked selected even when closed.

At 320 by 316 the example initially overlapped the reply.
We let the details scroll separately and hide the game toolbar during questions on short, narrow screens.
The [interview test](../../player/tests/interview.mjs) checks the reply bounds, keyboard disclosure and draft preservation.
These are simulated responses and viewport sizes.
Check the keyboard on a physical phone next.

## 20 December 2026 | Does revealing an answer change the game idea?

BE-517 adds a closed disclosure to [the active question](../../player/interview/ui.jsx).
The [interview test](../../player/tests/interview.mjs) opened it by keyboard after typing a different answer.
The text remained editable and the sample stayed out of the saved brief, visible history and next request.
The control disappeared on a sketch and returned closed on undo.
We also checked a simulated tycoon question at 320 by 568.
The example and draft were both visible.
These checks used synthetic cards.
The next check is to inspect a generated example alongside a creator’s own answer.

## 19 December 2026 | Can the interview share the build controls?

We mounted the [React editor](../../player/interview/ui.jsx) over the live player and kept the [placement controller](../../player/planner.js) and its events.
The [editor test](../../player/tests/interview.mjs) exercises a long correction, undo, cancellation and local storage at widths from 320 to 1280 px with simulated replies.
A separate live tycoon interview on the baseplate asked about earnings and ended with a saved brief and zero builds.
Clearview showed a white scene in headless Chrome with missing assets.
The baseplate displayed the avatar and command bar.
Verify Clearview again with complete assets before using it for a creator trial.

## 19 December 2026 | Can creators focus on the question?

The previous layout put the brief above the question and reserved a row for two decisions after every answer.
The [composer](../../player/interview/ui.jsx) puts each follow-up question in the heading and saves the latest brief in session storage.
The [editor test](../../player/tests/interview.mjs) checked the heading order, toolbar bounds, reset, undo and reload using synthetic replies.
Undoing the first answer returns to the opening prompt.

## 19 December 2026 | Can a switch teach a game rule inside chat?

The [editor test](../../player/tests/interview.mjs) played both branches, including one with reduced motion.
The draft stayed intact and the example issued zero requests.
The first message matched a local recipe but started no build.
A separate tab with a saved brief kept its local build commands.
The test measured behavior in the editor.
It did not assess whether creators found the example useful.

## 19 December 2026 | Where did the profile go?

The earlier blue-glass editor was still in the pre-split Harness worktree.
Its player selection and portrait rules survived there as uncommitted files.
We adapted the [profile route](../../player/server/profile.mjs) and player identity check to the current sidebar.
The [profile tests](../../player/tests/profile.test.mjs) cover plain links, explicit overrides and portrait isolation.
The [viewport test](../../player/tests/viewport.mjs) checks a matching ID or username, ignored unrelated players and the initial fallback.
A separate local replay displayed the selected username and portrait.
This identifies the avatar in the session and grants no account permissions.
Recheck player selection after changes to the launch URL or arrival script.
