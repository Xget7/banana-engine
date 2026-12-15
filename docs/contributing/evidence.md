# Record a browser regression

Drive a disposable profile using `openTab` from [web/tab.mjs](../../web/tab.mjs).
Close the tab in a `finally` block to flush the video on failure.
Keep videos under ignored `out/` and keep private assets and recordings local.

## Example regression

The [board recovery test](../../player/tests/board-recovery.mjs) seeds a corrupt record in an isolated profile, reloads the editor and checks both user-visible recovery and preservation of the original bytes.
Run this command on the failing revision with the test in place, then repeat it with `after.mp4` on the fixed revision.

```sh
VIDEO="$PWD/out/evidence/issue-123/before.mp4" node player/tests/board-recovery.mjs
```

Use a new absolute filename for each recording and one tab per video.
The recorder needs ffmpeg with H.264 encoding and captures the tab at eight frames per second without audio.
Leave `VIDEO` unset for timing tests.
