# One quest, one live build

Use the saved quest ID to link the editor and board.
Render a single card for a linked build, retaining the author’s title.
Use the session job ID for actions.
Editing a build replaces that ID and preserves the quest and site.
The server rejects a second build for the same quest.

| Runtime event | Board | Editor |
| --- | --- | --- |
| Build starts | Building | List the job in Active |
| Pause or resume | Building with current pause state | Keep the last completed step |
| Final parts settle | Try it | Test, edit, accept or reject in the selected build |
| Accepted | Done! | Move the result to Accepted |
| Rejected or removed | Ideas | Remove the session build |

The running scene owns progress.
The standalone board shows saved plans and outcomes for this browser origin.
Only the board opened inside the scene can report that session’s live jobs.
The [board decoder](../../player/quests/types.js) treats old demo assignments as unassigned and preserves the creator’s own assignment, notes and checklist.
