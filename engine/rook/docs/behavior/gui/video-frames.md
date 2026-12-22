# Video frames

Checked against Studio 0.751 on 2026-12-20.

A VideoFrame is a GuiObject that draws a rectangle with a moving video image
and plays its sound.
Rook has no video decoder, no media stream and no
playback clock, so it never decodes a frame, never plays audio and never
loads a video.
What it does implement is the script-visible state around
that: `Playing` and the `Play` and `Pause` methods.

Code: `rook-lua`'s `api/methods/gui/video_frame.rs`.

## Measured state

Studio 0.751.0.7511598 ran the `probes/video` probe twice with the same
result, recorded in the harness at
`out/relay-coverage/cycle8/run1/studio/video.txt`.
The probe reads
`Playing/IsLoaded/TimePosition/TimeLength` on a fresh `Instance.new("VideoFrame")`
with no video, calls `Play` and `Pause` twice each, sets `Playing` directly,
then pauses again.

| Step | Studio |
| --- | --- |
| initial | false/false/0/0 |
| `Play()` | true/false/0/0 |
| `Play()` again | true/false/0/0 |
| `Pause()` | false/false/0/0 |
| `Pause()` again | false/false/0/0 |
| `Playing = true` | true/false/0/0 |
| `Pause()` | false/false/0/0 |

So an empty VideoFrame still toggles `Playing`: nothing is loaded, no time
passes and no length exists, but the two methods succeed and change the
flag.
Rook does the same.

## Play and Pause

- `Play()` sets `Playing` to true, from the current `TimePosition`.
  `Pause()` sets it to false and leaves `TimePosition` where it is, so a
  later `Play()` continues from there.
- Calling `Play()` on a playing frame, or `Pause()` on a paused one, does
  nothing and raises no error (measured above).
- `Played` fires when `Play()` changes `Playing` from false to true, and
  `Paused` when `Pause()` changes it from true to false.
  Each carries the `Video` content id (Inference).
  The event is fired before
  the property changes, as for Sound (Inference: Studio's event order was
  not captured).
- A frame with no video fires neither event, though `Playing` still changes (measured in Studio 0.751 Play, harness `out/relay-coverage/world-batches/sound-net-play`, probe `video_outputs`, row `vf-events`).
- Extra arguments are ignored, as for any no-argument method in Luau.
  Calling `Play` or `Pause` on another class, or with `.` instead of `:`,
  raises the usual member error.

## Volume

`Volume` is kept within 0 to 10, like `Sound.Volume`.
A write outside the range reads back at its end, so -1, -100 and -0.01 read 0, and 11, 100 and 10000 read 10.
Values already inside the range read back unchanged.
A numeric string or boolean is converted before the range applies: `"2"` reads 2 and `false` reads 0, while `"invalid"` converts to 0.
This was measured in Studio 0.751.0.7511598 against native Rook twice, in the harness at `out/relay-coverage/cycle9/comparison.tsv`.

`VideoPlayer.Volume` keeps its own 0 to 3 range (4 reads 3, -1 reads 0), and `VideoPlayer.PlaybackSpeed` stays within 0 to 1.

## Offline state

- `IsLoaded` stays false and `Resolution` stays (0, 0): nothing is fetched
  or decoded, and setting `Video` or `VideoContent` does not pretend it
  loaded.
- `TimeLength` stays 0 and `TimePosition` never advances by itself.
  A script
  can still read and write `TimePosition`; `Play` and `Pause` preserve it.
- No `Loaded`, `Ended` or `DidLoop` event is delivered, because no media
  loads, ends or loops.
- Each VideoFrame keeps its own `Playing`, events and handlers.

## Limits

- Setting `Playing` directly changes the flag (measured in Studio) but Rook
  fires no `Played` or `Paused` for it, because that would hook the generic
  property write path outside this module.
  The method calls are covered.
- Studio's events for a frame that has a video were not captured; that they fire, and once per change, is Inference from the Sound API.
- `Changed` fires for `Volume` only when the stored value differs after the range applies, so 11 followed by 100 fires once, at 10.
  Studio's `Changed` delivery was not captured.
- No fixed media clip exists offline, so seeking, finishing, looping and
  resetting a real clip, and the audio side of a VideoFrame, are untested.
- `VideoPlayer`, `VideoDisplay`, `VideoSampler` and `VideoService` are
  separate tickets.
