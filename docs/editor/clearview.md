# Use the BananaEngine editor

[Start BananaEngine](../../player/README.md) before trying the controls.
The [reference image](https://github.com/Xget7/banana-harness/blob/d619fccdae17eea7aa22c708dce49c99b46c7387/docs/references/lemonade-planner.png) informed the Banana editor panel.

## Editor

The build prompt starts centered above the hotbar on every load.
Drag the dotted grip or focus it and press the arrow keys to move it.
Double-click the grip or press Home while it has focus to recenter.
See [DESIGN.md](../../DESIGN.md) for layout and typography.

The local parser handles street lights, benches, trees and paths.
Point (Q) selects one flat surface.
Many (M) selects two sites at least eight studs apart.
Click them in build order, then enter one build type to repeat or two joined by “and”.
Clear or Escape discards the selection.
The server checks the full request before any part is placed.
A blueprint shows each layer as the solid pieces settle into place.
Up to two builds can be active, including builds awaiting review.

Open **Active** and select a build to pause, resume or cancel it.
At review, **Test** checks the finished parts, **Edit** replaces the build at the same location and **Accept** keeps it for this session.
**Reject build** removes the result.
Select a kept build in **Accepted** to remove it.
The speaker beside **Local** toggles interface sounds and leaves the game audio alone.
F8 hides the editor while gameplay and construction continue.
Press Escape or F8 to restore it.

## Game idea

Select **Game idea** or enter an idea outside the local build commands.
Only sending an interview answer shares it with the configured providers.
The current question is the heading.
One sentence connects it to a player action the creator already described.
The full brief appears when the interview reaches a sketch or the creator selects **Edit brief**.
The heading doubles as the drag handle and supports the arrow keys and Home.
F8 toggles immersive mode.
**Edit brief** revises the text locally.
**Undo** steps back and **New idea** starts a fresh draft.
Escape closes the panel and cancels a pending reply.
Successful replies, submitted edits and undo update the brief automatically in this tab.
Reloading restores the brief without questions, unsent text or undo history.
Without an interview provider, **Local brief** saves text in the same tab.
The brief does not start a build.

## Quest board

Open the [quest board](http://127.0.0.1:4173/tickets) to plan without loading the game.
Choose **Quests** in the editor to include live builds.
The BananaEngine menu hides sample quests.
Press / to search.

Give a quest a name and choose a build under **Build in the world**.
**Open in editor** carries the quest into the game.
**Build now** starts construction.
Open the quest in **Active** to see its notes and progress.
In the board’s **Try it** column, test, accept or reject the same build.
Acceptance moves the quest to **Done!** and rejection returns it to **Ideas**.
[Quest outcomes](quests.md) stay in this browser for the current origin.
Live progress and world changes last for the session.

## In-world controls

The [BananaEngine add-on](http://127.0.0.1:4173/?play) uses the installed Backpack CoreScript for slots, selection and numeric input.
Press E by the blue beacon to pick it up.
The Models menu contains the gear-as-light importer.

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
The comparison covers local startup, not Studio equivalence or the health of the place’s own scripts.
Repeat after changing the runtime or add-on and investigate changes to the baseline separately.

The browser placement check initially missed the ground at every sampled point.
The default package directory contained fonts and no camera CoreScripts.
With the [complete local packages](../contributing/testing.md#web-test-inputs) and cached relay responses, the same test passed single and paired placement.
Verify the package source before changing camera or ray calculations.

## 19 December 2026 | Can the interview share the build controls?

We mounted the [React editor](../../player/interview/ui.jsx) over the live player and kept the [placement controller](../../player/planner.js) and its events.
The [editor test](../../player/tests/interview.mjs) exercises a long correction, undo, cancellation and local storage at widths from 320 to 1280 px with simulated replies.
A separate live tycoon interview on the baseplate asked about earnings and ended with a saved brief and zero builds.
Clearview showed a white scene in headless Chrome with missing assets.
The baseplate displayed the avatar and command bar.
Verify Clearview again with complete assets before using it for a creator trial.

## 19 December 2026 | Can creators focus on the question?

The previous layout put the brief above the question and reserved a row for two decisions after every answer.
The [composer](../../player/interview/ui.jsx) now leads with a heading and saves the latest brief in session storage.
The [editor test](../../player/tests/interview.mjs) checked the heading order, toolbar bounds, reset, undo and reload using synthetic replies.
A new idea clears the saved text immediately.
Undo can recover it until the tab reloads.
