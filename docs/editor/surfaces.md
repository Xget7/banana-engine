# Editor and board layout

## Hierarchy by surface

| Surface | First read | Second read | Supporting detail |
| --- | --- | --- | --- |
| Editor | World and centered build prompt | Project and active builds | Local session and sound |
| Game idea | Current question or completed brief | One relevant detail and answer field | Undo, new idea, edit and close |
| Build row | Quest title or build type | Quest ID and status | Progress and pause state |
| Build in progress | Quest name or build type | Description and construction steps | Pause and cancel |
| Ready plan | Finished object | Title, Test, Edit and Accept | Notes, steps and Reject |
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
Use its shared surface in [planner.css](../../player/planner.css) for the planner, build picker and model menu.
Keep the 19 px corners, smoked glass, subtle outline and shadow together in one rule.
The glass has a darker fallback when backdrop blur is unavailable.
Keep the question and its description in one movable panel.
Reserve the interview input row for the answer and send button.
Allow long text to scroll inside it.
Hide the build list until the first command.
Open one selected job in the rail and keep its review controls available as the camera moves.
Restore focus to the selected row when closing its details.
Show batch controls only while work can be paused or resumed.

## Color and focus

- Use neutral glass and a white send button with dark ink for the in-world editor.
  Keep the curved Banana mark monochrome on glass.
- Use the curved Banana mark and a sky background to add character.
  Keep reading surfaces quiet.
  Separate white quest cards with space and a tinted tray.
  Omit inner frames, inset strokes and raised bottom edges.
- Reserve outlines for focus and selection.
  Pair state colors with visible words or icons.
  Support keyboard actions alongside dragging.
- Keep the scene visible while a plan is open.
  Keep the selected build accessible by keyboard.
