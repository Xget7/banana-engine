# One quest, one live build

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
When the job is ready, replace those details with a [3D miniature](../../player/review-models.luau) made from the completed parts.
Keep every miniature local, nonblocking and free of lights or executable children.
Anchor the [review controls](../../player/planner.js) to the [projected head position](../../player/crew-review.luau) and keep them out of the sidebar, even if the owner leaves the camera view.
Offer a directional hint and restore the pinned plan when its owner is visible again.
The standalone board shows saved plans and outcomes for this browser origin.
Only the board opened inside the scene can report that session's live jobs.
For future remote workers, validate the session, job and quest IDs together and discard stale updates by sequence number.
Show when the connection is lost and wait for a fresh snapshot before enabling actions.
