# Audio streams

Studio refuses both classes in an offline session: `Read`, `Peek` and `Write` raise `AudioStreamReader is not enabled` or `AudioStreamWriter is not enabled`, before their arguments are checked, and `Layout` is `Mono` by default.
Rook does the same, and refuses `Space` too, which no probe could tell apart (Inference).
The fast flag `RookAudioStreams` turns on Rook's own implementation below, which was written from the Creator Hub pages of `AudioStreamReader` and `AudioStreamWriter` (updated 2026-12-18) and has not been checked against Studio.
The flag's name is Rook's.
The probes are `studio-queue-3/audio-video/stream_reader` and `stream_writer`.

`AudioStreamReader` copies the samples wired into it into Luau buffers, and `AudioStreamWriter` puts samples from Luau buffers into the audio graph.
Both are newer than the pinned 0.744 dump, so `rook_reflection::supplement` declares them.

The code is `rook_lua::audio_api::streams` (what each instance keeps), `api/methods/audio/streams.rs` (the methods), `rook_audio::graph::Timeline` (a writer's samples on their way to every renderer) and `rook_engine`'s `bridges/sounds/graph.rs` (the clock).

## Members

- A reader has one pin, `Input`, and a writer one, `Output`.
  `GetConnectedWires`, `Wire.Connected` and `WiringChanged` follow [the audio API](audio-api.md).
- `SampleRate` is 48000 and `SampleFormat` is `Float32`, both read-only.
- `Layout` decides how many buffers a call takes: Mono 1, Stereo 2, Quad 4, Surround_5 5, Surround_5_1 6, Surround_7_1 8 and Surround_7_1_4 12.
- `Read(into)` fills the buffers with the oldest samples and removes them.
  `Peek(into)` fills them and removes nothing.
  Both return how many frames they wrote, at most what the shortest buffer holds.
- `Write(audioBuffer)` keeps as many frames as there is space for and returns that number.
- `Space()` is how many frames fit now.

## Inference

- `WindowSize` keeps 256 frames for Small, 1024 for Medium and 4096 for Large.
- A full reader drops its oldest samples.
- A reader keeps samples only while a Wire reaches its Input.
- A writer in the DataModel is played at 48000 frames a second whether or not it is wired, and is silent when it runs out.
- Buffers follow the channel order of Creator Hub's `AudioChannelLayout` page.
- A wrong number of buffers raises `AudioStreamWriter:Write takes 1 buffer for the Mono layout, got 2`, in Rook's own wording.
- Only clients play audio, so on a server a reader stays empty and a writer that is full stays full.

## Approximation

Rook's streams are stereo.
A Mono reader gets the mean of both sides, a wider one gets the left and right channels with silence in the others.
A writer's channels are heard on the side they are on, Center and Sub on both.

## Limits

Creator Hub says both classes work only in Roblox Studio and outside Team Create.
Rook has no such modes: every script is refused unless the flag is on, and then every script may use them.
