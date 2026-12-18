# Movement and sound

| Interaction | Response |
| --- | --- |
| Hover or press | Small lift or compression over 140 ms |
| Switch views or open the rail | Slide from the direction of the selected view over 180 ms |
| Open the board | Fade and travel up to 8 px over 200 ms |
| Move a quest | Carry the card from its previous slot to its destination over 240 ms |
| Finish building | Show review controls after the last pieces settle |
| Open a plan | Reveal the selected job inside the rail |

Prefer position and opacity changes that preserve the layout.
Keep progress updates still and silent.
Honor reduced motion in the editor and board iframe.
Allow a short tap on deliberate actions, a rising interval on review and a resolving chord on acceptance.
Use the shared [feedback module](../../player/feedback.js) and respect the speaker switch on reload.
Do not change game audio when the interface is muted.
