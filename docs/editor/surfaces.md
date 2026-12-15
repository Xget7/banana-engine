# Editor and board layout

## Hierarchy by surface

| Surface | First read | Second read | Supporting detail |
| --- | --- | --- | --- |
| Editor | World and centered build prompt | Project and active workers | Session and key hints |
| Worker row | Quest title or build type | Builder and quest ID | Current step, progress and pause state |
| Build in progress | Quest name and worker | Description and construction steps | Pause and cancel |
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

## Editor surfaces

Treat the **prompt card** as the reference for every floating editor panel.
Use its shared surface in [planner.css](../../player/planner.css) for the planner, worker controls, build picker and model menu.
Keep the 19 px corners, translucent slate, subtle outline and shadow together in one rule.
Use the prompt's two rows for a worker plan.
Put the portrait, title and close control first and keep one yellow primary action below.
Render text and controls at browser resolution.
Let the game camera project each worker's head and lift the 3D miniature clear of the panel.
Keep the title and result visible.
Expand the title to read notes, inspect steps or reject the build.
Show batch controls only while work can be paused or resumed.
Keep idle labels to names and avoid a second feed repeating the worker list.

## Color and focus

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
