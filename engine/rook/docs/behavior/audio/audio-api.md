# The audio API

Checked against Studio 0.742 on 2026-10-15.

AudioPlayer, the Audio
effects, AudioEmitter, AudioListener, AudioDeviceOutput and
AudioAnalyzer, joined by Wires, play on the same engine as Sound: a
player plays through the same voice as a Sound, and effects through the
same chains.
The rules scripts see (pins, which wires connect, where
emitters and listeners are, audibility, ranges) are `rook-lua`'s
`audio` module.
The engine builds the graph from them each frame
(`rook-engine`'s `sounds/graph.rs`), and `rook-audio`'s `graph` renders
it in the mixer.
All observed in Studio 0.742, Baseplate, unless marked.

*What the archive uses* (`reports/corpus/corpus.json`): two files, with
AudioPlayer (4 instances), AudioEmitter (10), AudioListener (6),
AudioFader (8), AudioReverb (4), AudioEcho, AudioEqualizer and
AudioDeviceOutput (2 each), and 30 Wires.
The archive is mostly older
than the API, so this step follows creator-docs and Studio rather than
archive use, for the places made since.

*How it was measured* (all silent). `GetAudibilityFor` is pure maths,
so distances and curves were read from it, waiting about 0.06 s after a
move (Studio works it out once an audio tick).
Levels came from
AudioAnalyzers on a playtest client with nothing wired to an
AudioDeviceOutput. `RmsLevel` reads exactly `Sound.PlaybackLoudness` /
1000 for the same stream, so the API's effects could be compared with
step 4's.
The emitter and listener tests used their own
`AudioInteractionGroup` and unwired the camera's listener meanwhile.
The steady source was `sounds/action_falling.ogg` through an
AudioDistortion at `Level` 1 (about 0.967 rms).

*AudioPlayer* (Confirmed):

- Defaults: `Asset` "", `Volume` 1 (0 to 10; NaN becomes 10),
  `PlaybackSpeed` 1 (0 to 20), `TimePosition` not clamped, `AutoLoad`
  true, `AutoPlay` false. `Asset` turns `\` into `/`. `IsPlaying` can't
  be set ("lacking capability RobloxEngine"; Rook's `RobloxSecurity`
  capability now has Studio's name).
- `AssetId` is `Asset` by its older name (creator-docs: deprecated for
  `Asset`): each reads and writes the other, a number written to it reads
  back as a string, and a change to `Asset` fires `AssetId`'s change
  signal (measured in Studio 0.748).
- It loads only in the DataModel, through the same cache as Sounds:
  `IsReady`, then `TimeLength` changes.
  A client has an AudioPlayer's built-in `rbxasset://` file as soon as the
  player is in the DataModel with it, while a server reads `IsReady` false until
  it loads (measured 0.751, set `media-animation`).
  With `AutoLoad` false it loads
  on `Play`.
  A file that fails leaves `IsReady` false, and the player
  "plays" at 0 for ever.
- `Play` returns nothing and plays from `TimePosition`; while playing it
  does nothing. `Stop` keeps `TimePosition`, so `Play` resumes.
  A
  negative position plays from 0; one at or past the end (by `Play` or
  by seeking while playing) ends at once: `Ended`, `IsPlaying` false,
  `TimePosition` 0. `Looping` wraps and fires `Looped`.
  Speed 2 moves
  2.03 s in a second; speed 0 holds.
- A clone of a playing player is neither playing nor ready, and keeps its `TimePosition` (measured 0.751, set `media-animation`).
- `Play(atTime)` and `Stop(atTime)` on a server error
  "AudioPlayer:Play(atTime) cannot be used on the server", and `Cancel`
  returns false.
  On a client they are scheduled on `GetMixerTime`'s
  clock, which in Rook is the DataModel's own (Inference).
- `Volume` is a plain linear gain (0.5 halved a peak exactly).

*`GetWaveformAsync`* (creator-docs; compared 2026-12-22 with Studio
0.751.0.7511598 Play outside the DataModel only): `GetWaveformAsync(timeRange, samples)` returns
`samples` numbers in -1 to 1 from the loaded asset, or an empty table
when the asset isn't loaded or the range misses the clip, and always on
a server (measured 0.751, set `graphics`).
Outside the DataModel it raises `GetWaveformAsync cannot be called on
AudioPlayers that are not in a DataModel` once the arguments are cast, and
AudioTextToSpeech raises the same text with its own class name (measured,
harness `out/relay-coverage/world-batches/sound-net-play`, probes `audio_waveform` and `audio_text_speech`).
A string given as the range raises that text too, not a cast error (measured).
The values are point samples of the file, measured on three of Studio's own sounds (probe `waveform_values`, studio-queue-15, 2026-12-23).
The range is clamped to the clip and each end is taken down to a whole frame in single precision.
Value `i` of `n` is read at `start + (end - start) * i / n` frames, interpolated linearly between the two frames around it.
A value at or past the range's last frame is left out, so a range with fewer frames than `n` returns fewer than `n` (measured 0.751, set `graphics`).
Each value is made of 16-bit samples, rounded to the nearest one and divided by 32767: every measured value times 32767 is a whole number, or half of one between two samples (studio-queue-15 `waveform_values`, decoded again on 2026-12-24).
A position past the last frame is left out, so 8192 samples of a 7327-frame clip give 8191.
`n` is the sample count rounded to the nearest whole number, at most 8192.
Stereo is averaged to one value (inferred: the measured stereo files have equal sides).
A count under 0.5 returns empty, and a non-`NumberRange` range or non-number
sample count raises the usual argument error.
A call returns at once from
the engine's loaded audio rather than yielding.
Studio plays `rbxasset://sounds/ouch.ogg` as `sounds/oof.ogg`: its length, waveform and level are the latter's, so Rook does too.
A player leaving the DataModel now turns `IsReady`
false until it re-enters and loads again.

*Wires* (Confirmed). `Connected` is true when both ends are set, the
pins exist (names are case-sensitive), both ends and the wire are in the
DataModel (ServerStorage is fine), the wire doesn't join an instance to
itself, and it doesn't close a loop.
Destroying the VideoDisplay a wire targets leaves it connected (measured 0.751).
A VideoDisplay takes a wire only from a VideoPlayer (measured: none from an
AudioPlayer). A new AudioPlayer's cached file reads `IsReady`
true in the write of `Asset`, and `AudioDeviceInput.Active` reads false.
Of two wires making a loop, the
second reads false (Inference for longer loops: the ones made first
win).
Wiring one output into the same input twice counts once; several
wires into one input add up.
The pins, as `GetInputPins` and
`GetOutputPins` list them:

- AudioDeviceInput, AudioPlayer, AudioTextToSpeech and AudioWindSynthesizer: `Output`;
- AudioEmitter, AudioSpeechToText and AudioRecorder: `Input`;
- AudioListener: `Output`;
- AudioDeviceOutput and AudioAnalyzer: `Input`;
- effects: `Input` and `Output`, plus `Sidechain` on AudioCompressor;
- VideoDisplay: `Input` (a video sink on the same Wire graph: its pin and
  `WiringChanged` work, but no video is decoded or drawn).

*`WiringChanged`* (creator-docs; Rook implementation and tests 2026-12-19,
Studio unmeasured): every wirable class fires it on both ends when a Wire
becomes connected (`connected` true) or stops being connected (false), as
`(connected, pin, wire, other)`: the pin on this instance, the Wire, and
the instance at its other end.
Unparenting or destroying a connected Wire,
an invalid pin name, or removing an end disconnects it; restoring the
connection fires true again.
Changing a valid pin name to another valid one
fires a disconnect on the old pins and a connect on the new ones
(Inference).
Disconnects dispatch before connects, and a Wire's source end
before its target end (Inference: Studio's order isn't documented).
Wires
already in the place or built before a script starts are the baseline and
don't fire when a script first connects. `DistanceAttenuation` and
`AngleAttenuation` themselves stay internal: game scripts reading or
writing them get `The current thread cannot read 'AngleAttenuation'
(lacking capability RobloxEngine)` or `cannot write`, while the `Get`/`Set`
methods keep the curves (measured in Studio 0.751.0.7511598 Play on 2026-12-22,
harness `out/relay-coverage/member-rows`, probe `audio_attenuation`).

*AudioDeviceInput* (creator-docs; Rook implementation and tests
2026-12-19; compared with Studio 0.751.0.7511598 Play in
harness `out/relay-coverage/world-batches/sound-net-play`, probe
`audio_device_input`): its one pin is `Output` and it has no input
pin; `GetInputPins`/`GetOutputPins`/`GetConnectedWires` and
`WiringChanged` work as for the other graph classes. 
`SetUserIdAccessList(array)` returns nil and `GetUserIdAccessList` returns the distinct stored user IDs (initially empty) in the order of a hash set, not in the order given: `{111, 222, 333}` reads 333, 111, 222.
The set starts with 4 slots and doubles before an insert that would fill three quarters of them; an ID takes slot `id * 37` modulo the slot count, or the next free one 1, 3, 6 and so on slots further (measured for 26 lists of up to 40 IDs, harness `out/relay-coverage/studio-queue/avatar-audio`, probe `access_list`; the numbers are the ones that reproduce every list).
`Clone` does not copy the list (measured).
Rook keeps the list in the internal `AccessList` BinaryString property as little-endian `i64`s, which replicates from a server to clients (Approximation: Studio's encoding isn't documented, and the order a client reads is not measured).
A missing or non-table argument raises `Argument 1 missing or nil` or `Unable to cast string to Array`.
1.5 is kept as 2, a negative number is kept, and an entry that is not a number is left out, numeric text included (measured).
`AccessType` defaults to `Deny`, `Muted` false, `Volume` 1 and keeps to 0
to 3 (clamped when set), `Player` nil and `Active` reads true by
reflection default; scripts can read `Active` but writing it raises
`lacking capability RobloxScript`, `IsReady` read raises the same
capability denial, and internal `AccessList` isn't a script member.
No
microphone or other device is opened and no stream is produced.

*VideoDisplay* (creator-docs; Rook implementation and tests 2026-12-19,
Studio unmeasured): its one pin is `Input` and it has no output pin; the
graph methods and `WiringChanged` work, while `ResampleMode`,
`ScaleType`, `TileSize`, `VideoColor3`, `VideoRectOffset`,
`VideoRectSize` and `VideoTransparency` read back what scripts set
(defaults Default, Stretch, `{1, 0}, {1, 0}`, white, 0, 0 and 0).
No video
file is loaded or displayed.

*AudioSpeechToText* (creator-docs; Rook implementation and tests
2026-12-19, Studio unmeasured): its one pin is `Input` and it has no output
pin; `GetInputPins`/`GetOutputPins`/`GetConnectedWires` and
`WiringChanged` work as for the other graph classes. `Enabled` (default
false) and `Text` (default empty) read back what scripts set; restricted
`Locale` and the other internal properties raise `lacking capability
RobloxScript`.
Access exception: the local Creator Hub declaration says
`VoiceDetected` is ReadWrite, while Rook's 0.744 reflection/API members
mark it read-only, so reading it works (default false) and writing raises
`Unable to assign property VoiceDetected. Property is read only`.
No
speech recognition runs and no device or external service is used;
`Text` and `VoiceDetected` only keep their values.

*AudioTextToSpeech* (creator-docs; Rook implementation and tests
2026-12-20; unmeasured in Studio unless a sentence says so): its one pin is `Output` and it has no input
pin; `GetInputPins`/`GetOutputPins`/`GetConnectedWires` and
`WiringChanged` work as for the other graph classes (a Wire from it to an
AudioDeviceOutput or AudioEmitter connects; a lowercase or unknown pin
name, or its absent `Input`, connects nothing).
Defaults are
`AutoLocalize` true, `IsLoaded` and `IsPlaying` false, `Looping` false,
`Pitch` 0, `PlaybackSpeed` 1, `Speed` 1, `Text` "", `TimeLength` 0,
`TimePosition` 0, `VoiceId` "" and `Volume` 1; `Pitch`, `PlaybackSpeed`,
`Speed` and `Volume` clamp to -12 to 12, 0 to 20, 0.5 to 2 and 0 to 3
(creator-docs; clamping to the range ends is Inference).
No speech is synthesized and no remote service is asked, so
`LoadAsync` returns `Enum.AssetFetchStatus.Failure` (creator-docs: Failure
when generation could not be completed) and `GetWaveformAsync` returns an
empty table, with AudioPlayer's argument and DataModel errors. `Play` sets
`IsPlaying` with nothing loaded (measured, probe `audio_text_speech`),
`Pause` clears it and `Unload` clears `IsLoaded` and `IsPlaying`.
Access exceptions, each from the pinned 0.744 data:
`IsLoaded` is ReadWrite in the local Creator Hub declaration but writes
raise `Unable to assign property IsLoaded. Property is read only`;
`IsPlaying` reads but writing raises `lacking capability RobloxEngine`;
`TimeLength` is read only.

Offline limitation, not yet accepted as an exception (the decision is the user's): Studio generates speech through Roblox's service, and Rook does not.
One Studio 0.751.0.7511605 Play client call with voice "1" and no output wired returned `Success` with a `TimeLength` of 3.77325 and a waveform of 64 nonzero samples.
There `Pause` held the position, playback resumed from a seek, `Ended` fired once and reset the position to 0, and `Unload` cleared `TimeLength` and `IsLoaded`.
This is one client call, not repeated, and says nothing about a server or a live game.
The harness keeps it in `out/relay-coverage/be142-once/studio.json` (SHA-256 `232d2b021c6286134f9660f544100a5a03a5c6e26584b9ba24ea4064e5ccf62e`).
Rook returns `Failure`, so `IsLoaded` stays false and `TimeLength` 0.
`Play` still sets `IsPlaying`, which stays true until `Pause` or `Unload`, and `Ended` never fires: a script that waits for `Ended` without checking what `LoadAsync` returned waits forever.
`Pause`, `Unload` and `LoadAsync` with a missing or foreign receiver are refused and change nothing (Inference for these three names).

*AudioWindSynthesizer* (pinned 0.744 declaration; Rook implementation
and tests 2026-12-20, Studio unmeasured): it has no Creator Hub page.
`GetInputPins` returns none and `GetOutputPins` returns `Output`
(Inference: it has no input properties and the pinned declaration lists
only the wiring methods), and `GetConnectedWires`/`WiringChanged` work as
for the other graph classes. `Enabled` (default true), `PositionInstance`
(nil), `PositionType` (Parent), `Profile` (Turbulence) and `Volume` (1)
read back what scripts set.
No wind audio is synthesized.

*AudioRecorder* (creator-docs; Rook implementation and tests
2026-12-20, Studio unmeasured): its one pin is `Input` and it has no output
pin; `GetInputPins` returns `Input`, `GetOutputPins` is empty, and
`GetConnectedWires` and `WiringChanged` work as for the other graph classes.
`IsRecording` (default false) is read only and writes raise
`lacking capability RobloxEngine`; `TimeLength` reads 0 and writes raise
`Unable to assign property TimeLength. Property is read only`.
`Layout` reads and writes an `Enum.AudioChannelLayout` and starts as `Stereo` (creator-docs; the pinned 0.744 reflection predates it).
Creator-docs also declare `TimeLength` ReadWrite, while the pinned reflection marks it read only, which Rook keeps.
`CanRecordAsync` and `RecordAsync` raise
`AudioRecorder is not enabled yet` (measured 0.751, `RecordAsync` with a bad or missing callback) and leave
`IsRecording` false, `Stop` and `Clear` return nil without changing state,
and `GetTemporaryContent` returns `Content.none` (SourceType None).
No
device is opened, no audio is captured and no temporary content exists.
`GetUnrecordableInstancesAsync` raises `AudioRecorder is not enabled yet`
whatever is wired to the recorder (measured in Studio 0.751.0.7511598 Play,
harness `out/relay-coverage/world-batches/sound-net-play`, probe
`audio_recorder_state`).

*Emitters and listeners* (Confirmed unless marked):

- Where they are: the parent's world position, for a BasePart,
  Attachment, Camera or Model (its pivot).
  Under a Folder they are
  nowhere and hear or are heard at 0.
  They needn't be in Workspace (a
  part in ReplicatedStorage worked). `PositionType` Instance changed
  nothing in 0.742, so Rook ignores `PositionInstance`.
- Properties (creator-docs; Rook tests 2026-12-19): AudioEmitter's
  `AcousticSimulationEnabled`, `AudioInteractionGroup`,
  `DistanceAttenuationBounds`, `DistanceAttenuationMode`,
  `PositionInstance`, `PositionType` and `SimulationFidelity` are
  scriptable and read back what is set; its reflection defaults are true,
  "", `NumberRange.new(4, 10000)`, `Custom`, nil, `Parent` and
  `Automatic` (the creator-docs give no defaults for the simulation
  properties).
  AudioListener has the same simulation, group and position
  properties, without the distance mode and bounds; its reflection default
  `AcousticSimulationEnabled` is true, the group "", position nil/Parent
  and fidelity Automatic. `AudioListener:Reset` and both classes'
  `GetWorldCFrame` are restricted to RobloxScript and deny game scripts
  with "lacking capability RobloxScript".
  Listener angle curves use the
  listener's LookVector, and both classes' curves multiply: a 20-stud
  setup with 0.5 distance curves and 0.25 rear angles read 0.0625 both
  ways, and 0.015625 with the listener turned around (Rook tests
  2026-12-19).
- A listener hears only emitters with the same `AudioInteractionGroup`.
- Distance: with no curve set, InverseTapered from 4 to 10,000 studs
  (4/d), whatever the bounds. `SetDistanceAttenuation` points are joined
  by straight lines and flat beyond the ends; volumes are kept within 0
  to 1, and a non-number key errors "AudioEmitter:SetDistanceAttenuation:
  numeric key expected.".
  A listener's curve multiplies the emitter's
  (none is 1).
  Angle curves multiply too (creator-docs); by default
  direction changes nothing.
- A listener hears each side at the audibility times the source when the
  emitter is ahead or behind, panned by its azimuth `a` on the listener's
  level plane, height aside, as `sqrt(1 -+ x)` with
  `x = sin a * sqrt(1 + cos^2 a)` (measured 0.751 at 4, 8 and 20 studs,
  set `media-animation`, probe `audio_pan`; to 0.001 from 8 studs on).
- An emitter or listener outside the DataModel hears nothing and interacts
  with nothing, and a negative distance in a curve is kept as 0
  (measured 0.751, probe `audio_space`).
- Curves are kept in the `DistanceAttenuation` and `AngleAttenuation`
  properties so they replicate.
  Studio's encoding of them isn't known,
  so Rook writes its own (Approximation: a curve Studio saved in a file
  is lost; no archive place has one).
- On a client, Studio makes `Workspace.Camera.AudioListener`, with a
  Wire inside it to `SoundService.AudioDeviceOutput` (its `Player`
  nil); a server gets none.
  Rook does the same for
  `DefaultListenerLocation` Camera, and under the character for
  Character (creator-docs).
  Baseplate reads Camera, though the
  reflection database says Default.
- An AudioDeviceOutput is heard when its `Player` is nil or the local
  player (creator-docs).

*AudioAnalyzer* (Confirmed). `RmsLevel` and `PeakLevel` are linear, 1 at
full scale.
Spectrum windows: Small 128 bins, Medium 512, Large 2048,
bin k at k × 24000 / N Hz. `SpectrumEnabled` false keeps returning the
last spectrum.
Only clients measure; on a server the levels stay 0.
Rook measures the last 1024 frames (Inference: Studio's "last buffer"
has no stated length).
Studio's spectrum adds up to 1.05 to 1.11 times
the rms.

*Channel layouts* (Approximation).
Studio's streams have their own
layouts.
An AudioCompressor or AudioGate puts a mono file on the output's layout with -3 dB on each of left and right.
On a stereo device an analyzer after one reads 0.707 of the rms and peak at neutral settings (probe `dynamics_levels`, 2026-12-23); on an earlier 7.1 layout it read 0.354 of the rms, and AudioEcho did too.
Rook centres a mono stream that way before a compressor or gate, and not after an AudioEcho or a listener, which therefore read higher than Studio.

*Channel pins.*
AudioChannelSplitter's output pins and
AudioChannelMixer's input pins name channels; the mixer's, measured in
Studio 0.748 with `GetInputPins`, are BackLeft, BackRight, Center, Input,
Left, Right, Sub, SurroundLeft, SurroundRight, TopBackLeft, TopBackRight,
TopLeft and TopRight, and its one output is Output.
A splitter's channel
pin passes that channel alone and a mixer's places what reaches it on
that channel alone (creator-docs AudioChannelSplitter, AudioChannelMixer).
Approximation, on Rook's stereo streams: each pin stands for the side
it's on, Center and Sub for both sides; a channel into a whole-stream
pin is heard on both.

*Effects.*
On the same file at the same time, AudioEqualizer,
AudioDistortion, AudioPitchShifter, AudioReverb and AudioChorus gave
the same level as their step 4 SoundEffect within 1% (Confirmed), so
they share Rook's code.
AudioFader is a linear gain (Confirmed: peaks
0.49998 and 1.9998).
Nothing clips inside the graph.
AudioEqualizer's
`MidRange` moves the crossovers (200 to 20,000 Hz, Confirmed).
AudioReverb's properties that ReverbSoundEffect lacks (`DecayRatio`,
the delays, the low shelf, `ReferenceFrequency`) aren't played
(Approximation).
The new effects, by
`cargo run -p rook-audio --example studio_effect_levels -- <file>`
(Studio's level is its ratio to the plain sound, times 180.5):

| Setting | Studio | Rook |
|---|---:|---:|
| AudioChorus defaults | 188.1 | 183.3 |
| AudioChorus Mix 1, Depth 1 | 181.4 | 177.5 |
| AudioEcho defaults | 261.9 | 337.3 |
| AudioEcho wet only, 0.2 s | 175.8 | 180.1 |
| AudioEcho wet only, 0.2 s, Feedback 0.7 | 237.4 | 289.2 |
| AudioCompressor defaults | 14.8 | 10.3 |
| AudioCompressor -20 dB, 4:1 | 78.7 | 84.0 |
| AudioCompressor -20 dB, 4:1, Attack 0.001 | 44.4 | 51.4 |
| AudioCompressor -20 dB, 50:1 | 61.7 | 68.0 |
| AudioCompressor -20 dB, 50:1, fastest | 35.4 | 42.8 |
| AudioCompressor -10 dB, 2:1, fastest | 112.3 | 122.9 |

- **AudioChorus** (levels measured, law and tap layout Inferred).
  Two copies half a cycle apart, each delayed by 11.1 ms plus a triangle wave of `Depth` times 4.2 ms at `Rate` Hz, the same on both sides.
  The output is `sqrt(1 - Mix²)` of the dry stream plus `4/3 × Mix × (2 - Mix)` of the copies' mean.
  Measured: `Mix` 0 is the dry stream, and with `Depth` and `Rate` 0 the level is 1.13, 1.26, 1.45 and 1.33 times the dry one at `Mix` 0.25, 0.5, 0.75 and 1 (probes `effect_shapes` and `compressor_shapes`, 2026-12-23).
  Inferred: the two gains, the delay, the sweep and the number of copies are what gives the captured levels most closely.
  The still settings read within 0.05 of Studio, the swept ones within 0.03, the two explosion settings within 3%, and the `effect_levels` rumble 1.13 against 1.00.
- **AudioEcho** (Approximation).
  A plain feedback delay.
  Without
  feedback it is within 2% of Studio; with it Rook is up to 29% louder.
  `RampTime` isn't used: a new delay applies at once.
- **AudioCompressor** (detector and static curve measured, time constants Inferred).
  Feed-forward: it follows the power `L² + R²` of each frame, after a mono file has been put on the output's layout, from its `Sidechain` input when one is wired.
  That power rises along an exponential with a time constant of 0.5 × `Attack` and falls with 0.6 × `Release`.
  The gain reduction is what `Threshold` and `Ratio` give for that level; it deepens along an exponential of 0.15 × `Attack` and recovers at once.
  The twelve compressor settings of `compressor_shapes` are within 0.035 of Studio's rms ratios, the four on the explosion within 0.01 (2026-12-23).
  The older explosion table above, measured another way, is within 31%.
  67 of the 168 rows of `compressor_shapes` differ between two Studio captures, by up to 0.188, and 11 rows that do repeat are more than 0.035 from Rook, by up to 0.148 (2026-12-24).
  On `dynamics_levels` the `MakeupGain` row reads 0.72 against 0.77, and the first point of the slow attack in `effect_shapes` reads 0.21 against 0.12.
  `MakeupGain` is exact (10 dB was 3.16 times).
- **AudioFlanger** (measured).
  The output is `(1 - Mix)` of the dry stream plus `Mix` of a copy delayed by `Depth` times 10 ms times `(1 - cos 2π p) / 2`, where `p` turns at `Rate` Hz on both sides together.
  The sweep starts at no delay: with `Rate` 0 the output is the dry stream (probe `effect_shapes`, 2026-12-23).
  `dynamics_levels` and `effect_levels` rms read 0.87 and 0.73 against Studio's 0.89 and 0.73.
  Its delay line keeps state across blocks and is cleared on bypass or rewiring like the other graph effects.
- **AudioTremolo** (creator-docs; Rook implementation and synthetic tests
  2026-12-19, Studio unmeasured).
  The LFO runs at `Frequency` Hz from
  triangle (`Shape` 0) to sine (`Shape` 1); `Duty` warps the cycle between
  its halves, `Skew` shifts its timing by `skew / 2π · sin(2π p)`, and
  `Square` blends the wave toward an ideal square, which at 1 is full or silent.
  The gain is
  `1 - Depth · (0.5 + 0.5 · wave)`, so `Depth` 0 is an exact pass-through
  and `Depth` 1 swings between silence and full scale; a zero frequency
  holds the phase.
  `Depth` and the triangle and square waves agree with `dynamics_levels`; `Duty`, `Skew`, `Shape` and the values between are unmeasured.
- **AudioLimiter** (release curve Inferred).
  A linked stereo peak limiter: its gain drops at once when a side's peak exceeds `MaxLevel` decibels (0 dB max) and releases exponentially toward the allowed gain, covering 90% of the way in `Release` seconds.
  Signals under the level pass exactly unchanged.
  `dynamics_levels` rms is within 0.015.
- **AudioGate** (measured, detector fall Inferred).
  Starts muted.
  Its level is the larger of the two sides' sample values, after a mono file has been put on the output's layout, and it falls with a 0.1 ms time constant so a zero crossing doesn't close it.
  Above the high end of `Threshold` it opens and below the low end it closes, keeping its state between them.
  The gain moves toward open along an exponential whose time constant is `Attack` seconds, and toward muted with `Release`.
  Thresholds are clamped to -80 to 30 dB and sorted low/high; Attack and Release to 0.001 to 5 seconds.
  The ten `effect_shapes` and `dynamics_levels` gate settings are within 0.02 (probes of 2026-12-23).
  On the stereo rumble the slow attack curve reads up to 0.04 below Studio's, about two frames later.
- **AudioPitchShifter** (measured).
  A phase vocoder over 1024 samples with a Hann window, four frames to a window, each bin moved to the nearest bin of its new frequency.
  Bins shifted past the top are dropped, which is why shifting up is quieter and shifting down louder.
  `Pitch` 1 passes the stream unchanged.
  The eight `effect_shapes` pitch rows are within 0.01 rms, and the two explosion settings within 5%.

*`AudioFilter:GetGainAt`* (creator-docs; measured in Studio Edit
0.751.0.7511598 on 2026-12-20): returns the gain in decibels at a
frequency of the curve set by `FilterType`, `Frequency`, `Gain` and `Q`,
on a server or client, without changing the instance.
`Bypass` is a playback toggle and doesn't change the answer (Inference).
Rook uses the Audio EQ Cookbook's forms at the 48 kHz mixer rate
(`rook-audio`'s `filter` module) with Studio's single-precision design and
evaluation: Peak, LowShelf and HighShelf use `A = 10^(Gain/40)`, with
shelves ignoring `Q` at the flat slope `1/sqrt(2)`; Lowpass6dB is the
matched one-pole `p = exp(-2 pi cutoff / 48000)` and ignores `Q` and
`Gain`; Lowpass12dB, Highpass12dB, Bandpass and Notch are one biquad
(Bandpass 0 dB at the cutoff, Notch near silence there); Lowpass24dB/48dB and
Highpass24dB/48dB repeat that biquad two or four times with the stage `Q`
set to `Q^(1/n)` for `n` sections, so at the cutoff every order reads the
12 dB value (0 dB at `Q = 1`) and the slopes are 12/24/48 dB per octave.
The angle is `frequency / 24000 * pi` in f32; coefficients are normalized
by multiplying by `1 / a0` in f32, and the response evaluates
`b0 + z^-1 * (b1 + b2 * z^-1)` and the matching denominator with f32
complex arithmetic.
That single-precision cancellation at the high edge,
the low edge and notch centers changes the response by up to about 2 dB
from the exact f64 prototype, so an exact prototype does not match Studio
there.
Studio keeps the frequency argument between 0.0001 and 0.9999 of Nyquist:
0, 1, 2.3 and 2.4 Hz all read the response at 2.4 Hz while 2.5 Hz reads
its own, and 24 kHz, 50 kHz and infinity read the response at 23,997.6 Hz
(measured 2026-12-20 at 48 kHz on the four 12 dB curves; Inference for the
other curves).
Rook clamps the same way.
A response that is exactly zero reports -80 dB, the audio API's silence
(EqualizerSoundEffect and EchoSoundEffect gains stop at -80), not
negative infinity: Studio's measured notch centers read -80.000 where
its single-precision evaluation cancels to zero, and other centers keep
their finite residuals (measured across cycle13 and its validation).
The decibels are `20 * log10` of the single-precision square root of the
power: `GetGainAt(true)` reads 0.00009940154996002093 (measured in Play,
harness `out/relay-coverage/world-batches/sound-net-play`, probe
`audio_filter_gain`).
`Gain` doesn't apply outside Peak and the shelves; a negative frequency does
not mirror its positive one (measured) and reads the low edge (Inference),
and because of the clamp a zero frequency is the low
edge rather than the DC limit, while everything at or above Nyquist,
infinity included, is the high edge rather than the Nyquist limit or the
asymptote.
A missing or non-number frequency
raises the usual argument error (`Argument 1 missing or nil`, or
`Unable to cast string to float`);
NaN returns NaN.
All 318 archived rows match Studio to the millibel (315 rounded rows) or
to 0.001 dB (3 direct rows): 60 cycle11 curve rows at 1 kHz, `Gain` 6 and
`Q = 1`, 60 holdout rows at 3.2 kHz, `Gain` -4 and `Q = 0.7`, 81 cycle13
notch rows and 30 validation rows including their -80 and finite centers,
24 cycle14 edge rows and 60 limit rows, and the direct 2026-12-20
server/client pair `Lowpass12dB` at 1 kHz and `Q = sqrt(0.5)`: 20 kHz
-70.2167511 dB, 40 kHz and 23,997.6 Hz -197.8757477 dB, slope
127.6589966 dB.
The 318 observations are pinned in
`crates/rook-audio/data/studio-filter-observations.tsv`, and the probe
fixture asserts the measured pair at the unchanged 0.02 dB tolerance.

*AudioFilter playback* (Rook implementation and synthetic PCM tests
2026-12-19, Studio unmeasured): wired into the graph, an unbypassed
AudioFilter runs its stereo stream through biquad or one-pole sections
from the same analog prototypes, mapped by the bilinear transform with
the cutoff prewarped (Inference: Studio's digital topology isn't
measured).
The playing stages use one biquad for the 12 dB forms, that biquad twice or four times with stage `Q` `Q^(1/n)` for the 24/48 dB orders, as `GetGainAt` reports, and a bilinear one-pole for Lowpass6dB.
The 48 dB low-pass at 300 Hz reads 0.63 of `action_falling.ogg`, as Studio does (probe `effect_levels`).
So playback tracks the warped prototype and agrees with `GetGainAt` except for Lowpass6dB; `GetGainAt`'s measured curves don't change the PCM output.
Each side of a frame keeps its
own state and each instance keeps its own; state survives blocks and
settings changes of the same `FilterType`, while a different type, an
unbypass, or a change to the node's input wires starts it from silence.
`Bypass` true passes the stream through unchanged and clears the state it
held.
The `rook-audio` tests `filter` and `graph` cover all twelve curves,
chunked blocks, stereo isolation, two filtered streams on different
cutoffs, one filtered emitter heard by two listeners with their own gains,
bypass and reconnect reset; `tests/audio/audio_api.rs` routes a synthetic
2 kHz sine through a 1 kHz Lowpass12dB to an analyzer and checks bypass
and reconnection (before the fix the ratio read 1.0000 instead of 0.2425;
after it 0.2401 and reconnected 0.2401, within the meter's tolerance of
the 0.2405 the warped curve gives, bypass 1.0000).

Measured at 48 kHz with a 1 kHz cutoff, settled sine gains match the
unwarped curve within 0.01 dB for Peak, both shelves, Highpass12/24 and
Notch away from the notch through 20 kHz, within 0.075 dB for
Lowpass6/Highpass48, and within 0.21 dB for Bandpass through 4 kHz;
cascaded lowpass errors at 4 kHz are 0.38 dB (12 dB), 0.76 dB (24 dB) and
1.51 dB (48 dB).
Bilinear warping grows toward Nyquist: at 20 kHz
Lowpass12 and Bandpass are 18.2 and 9.1 dB below their analog curves,
Lowpass6 is 9.1 dB below, and Lowpass24 is 36.4 dB below (its level near
the f32 test floor).
The bilinear-warped prototype itself matches settled
measurements within 0.06 dB wherever the signal stays above -110 dBFS;
f32 test sines bottom out near -150 dBFS at rejections of about -160 dB
or deeper.
Settings keep the property ranges: Frequency 20 to 22,000 Hz
and below 0.49 of the sample rate when that is lower, Gain -30 to 30 dB,
Q 0.1 to 10.

*Ranges* (Confirmed; Rook keeps them as Studio does): AudioFader
`Volume` 0 to 3; AudioEqualizer gains -80 to 10; AudioDistortion
`Level` 0 to 1; AudioPitchShifter `Pitch` 0.5 to 2; the rest of
AudioReverb, AudioEcho, AudioChorus, AudioFlanger, AudioCompressor,
AudioFilter and AudioLimiter are in `rook-lua`'s `audio/ranges.rs`.

`AudioSearchParams.AudioSubtype` is the deprecated name of `AudioSubType` (creator-docs), and each reads and writes the other.
Measured in Studio 0.751.

The script-visible rules are the conformance case `content/audio_api`
(recorded in Studio).
The engine test `tests/audio/audio_api.rs` checks
playback, the default listener, scheduled calls and analyzers on a
client.

`AudioStreamReader` and `AudioStreamWriter` are on [Audio streams](audio-streams.md).

*Not done:*

- Every audio API effect class is wired; the legacy ChorusSoundEffect,
  CompressorSoundEffect, EchoSoundEffect, FlangeSoundEffect and
  TremoloSoundEffect still pass sound through (see
  [sound effects](soundgroups-and-effects.md)).
  AudioChorus on a low rumble (`effect_levels`, 1.13 against 1.00) doesn't match.
- AudioDeviceInput's graph pins and access list work, but it produces no
  audio stream from a physical device; AudioRecorder's Input pin, wiring
  work, but it captures no audio, refuses `RecordAsync` and returns
  `Content.none`; AudioSpeechToText's Input pin
  connects, but it performs no speech recognition; VideoDisplay's Input
  pin connects, but no video is decoded or drawn.
- AudioPlayer `PlaybackRegion` and `LoopRegion` keep their values but
  don't change playback.
- The near-field spread, 7.1 layouts and Studio's curve encoding,
  above.
