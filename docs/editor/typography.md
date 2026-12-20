# Shared type roles

Use the system sans-serif stack and the roles in [player/design.css](../../player/design.css) across the editor and the board iframe.
Use `font: var(--type-item)` for a card title and `font: inherit` for a control that follows its parent.
Keep the browser root size intact so rem values follow the user's text preferences.

| Role | Size at a 16 px root | Weight | Use |
| --- | --- | --- | --- |
| page | 28–40 px | 700 | Board heading |
| title | 22 px | 700 | Dialog heading and loading message |
| section | 18 px | 700 | Column names and Banana wordmark |
| item | 16 px | 600 | Project, quest and selected build names |
| input | 16 px | 400 | Prompt and editable titles |
| body | 14 px | 400 | Descriptions and comments |
| label | 14 px | 600 | Controls and field labels |
| status | 11 px | 400 | Robot status and activity time |
| meta | 12 px | 400 | IDs, counts and supporting text |
| tag | 12 px | 600 | Status badges, compact actions and tabs |

Prefer spacing and grouping before adding emphasis.
Keep each role in the shared stylesheet and change its contract and tests together.
The loading mascot uses em units for drawing geometry only.
