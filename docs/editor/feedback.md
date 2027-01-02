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
Keep progress counts, changes of pose and the first appearance of a robot silent.
When a [robot in the world](surfaces.md#robots-in-the-world) changes to **Part finished** or **Needs you**, play a short tap and pulse its pill once.
Play a rising interval for **Ready for review**.
Play at most one sound per crew update, giving review priority over a tap.
Under reduced motion, skip the pulse and roaming.
Honor reduced motion in the editor and board iframe.
Allow a short tap on deliberate actions and a resolving chord on acceptance.
Use the shared [feedback module](../../player/feedback.js) and respect the speaker switch on reload.
Route the game, character and interface through the same output gain so the speaker button silences all three.
The [immersive check](../../player/tests/immersive.mjs) exercises mute, unmute and the return to the editor.
