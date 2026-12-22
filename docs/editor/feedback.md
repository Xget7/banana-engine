# Movement and sound

| Interaction | Response |
| --- | --- |
| Hover or press | Small lift or compression over 140 ms |
| Switch views or open the rail | Slide from the direction of the selected view over 180 ms |
| Open the board | Fade and travel up to 8 px over 200 ms |
| Move a quest | Carry the card from its previous slot to its destination over 240 ms |
| Finish building | Show the review pill over the robot |
| Open a review | Grow the card from the robot's head over 160 ms |
| Open a plan | Reveal the selected job inside the rail |

Prefer position and opacity changes that preserve the layout.
Keep progress updates in panels still and silent.
[Robots in the world](surfaces.md#robots-in-the-world) act out live work without sound.
Under reduced motion they stand at their station instead of walking its loop.
Honor reduced motion in the editor and board iframe.
Allow a short tap on deliberate actions, a rising interval on review and a resolving chord on acceptance.
Use the shared [feedback module](../../player/feedback.js) and respect the speaker switch on reload.
Do not change game audio when the interface is muted.
