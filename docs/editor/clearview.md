# Use the BananaEngine editor

[Start BananaEngine](../../player/README.md) before trying the controls.
The [reference image](https://github.com/Xget7/banana-harness/blob/d619fccdae17eea7aa22c708dce49c99b46c7387/docs/references/lemonade-planner.png) informed the Banana editor panel.

## Editor

The build prompt starts centered above the hotbar on every load.
Drag the Banana grip or focus it and press the arrow keys to move it.
Double-click the grip or press Home while it has focus to recenter.
See [DESIGN.md](../../DESIGN.md) for layout and typography.

The local parser handles street lights, benches, trees and paths.
Point (Q) selects one flat surface.
Many (M) selects two sites at least eight studs apart.
Click them in assignment order, then enter one build type to repeat or two joined by “and”.
Both builders must be free for Many.
Clear or Escape discards the selection.
The cyan outlines follow the generated part geometry.
TweenService fades in the plan in layers, then settles each new solid piece into place.
The active edge pulses and builders lower their tools on pause or present the work at review.
When a build is ready, look for a miniature above its owner.
Click the miniature, hover over the character or select the assigned row in **Workers**.
Click the builder to pin the plan.
The editor projects the worker's head position onto the screen so the text stays sharp as the camera moves.
Test, accept, edit and reject using the controls above the character.
Press Escape or click empty ground to dismiss the plan.
The speaker beside **Local** toggles interface sounds and leaves the game audio alone.
Accepted jobs remain available in Builds for the session.
Try “Build a tree and a bench” when both builders are free.
F8 hides the editor and crew badges while gameplay and construction continue.
Press Escape or F8 to restore them.

The AI button uses [local Apple inference and Convex](../tickets/CITY-002.md) when configured.
Leave it off to use the parser offline.
Restart the player after first configuring the proxy.

## Quest board

Open the [quest board](http://127.0.0.1:4173/tickets) to plan without loading the game.
Choose **Quests** beside BananaEngine in the editor to include live builds.
The BananaEngine menu hides sample quests.
The search button opens filters and list view.
Press / to search.

Give a quest a name and pick a bench, tree, lights or path under **Build in the world**.
**Open in editor** carries the quest into the game.
**Build now** starts the work.
Pip and Bubbles are builders.
Choosing anyone else lets a free builder take the job.
Choose Pixel as helper to put the review above the architect.
Pixel and Bubbles are the display names for Alma and Reef.

Open the linked worker in **Workers** to read the quest and follow live steps in the editor.
Pause or resume work there.
The review moves into the scene when the last step finishes.
Click the miniature or **Review** above the owner to test, edit or accept the build.
Select the title to reveal the notes, construction steps and **Reject build**.
If its owner is out of view, turn toward the character to see the pinned plan.
The in-game board follows the same job.
In **Try it**, test the parts, accept the build or reject it.
Acceptance moves a linked quest to **Done!** and rejection returns it to **Ideas**.
Plans, notes and outcomes stay in this browser for the current origin.
Live progress and world changes last for the game session.
The player batches four simulation steps per draw while the board is open.

## In-world controls

The [BananaEngine add-on](http://127.0.0.1:4173/?play) uses the installed Backpack CoreScript for slots, selection and numeric input.
Press E by the blue beacon to pick it up.
The Models menu contains the gear-as-light importer.

## Crew simulation

[CITY-001](../tickets/CITY-001.md) gives builders Pip and Reef and architect Alma local Player characters.
LoadCharacter selects the rig from the place and available packages.
Motor6Ds carry the poses and Welds attach the outfits.
Humanoids steer toward waypoints, equip Tools and recover their jobs after respawn.
Each bot runs in the local simulation.
The [optional AI planner](../tickets/CITY-002.md) can issue orders without creating network accounts.
