# Tasks and queued work

The board shows two kinds of rows.

| Row | Source | Creator actions |
| --- | --- | --- |
| Task | Saved by the creator in this browser | Edit, move, approve or delete |
| Queued work or question | `hud.todo` from a [connected adapter](../../player/README.md#optional-ai-control-adapter) | Open, and continue in chat when it is ready |

The board starts empty.
Only the board opened inside the editor receives queued work.
The standalone board shows saved tasks for this browser origin.
Queued rows are never written to storage.
The [board decoder](../../player/quests/types.js) drops untouched sample tasks saved by earlier versions.
It keeps a sample that the creator owns or commented on, along with its notes and checklist.
Old demo assignments become unassigned.
