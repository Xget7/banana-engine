// The speaker (sound.js) against a sound device simulated on the wall clock: the game hands it 800 frames
// each 1/60 s, and the device asks for 128 frames at a time on its own clock, which may start late or drift.
import assert from 'node:assert/strict';
import { test } from 'node:test';

let Speaker;
globalThis.AudioWorkletProcessor = class {
  constructor() {
    this.port = { postMessage: (message) => this.port.told.push(message), told: [] };
  }
};
globalThis.registerProcessor = (_name, kind) => {
  Speaker = kind;
};
await import('../sound.js');

const RATE = 48000;
const STEP = 800; // frames a game step makes
const QUANTUM = 128; // frames the device asks for at a time

// Plays `seconds` of the game's sound through a new speaker. `pause` is [device frame, ms]: the device stops
// asking for that long once it has played that many frames, as a Linux device did once started. `drift` is how
// much faster the device's clock runs than the wall clock. `silent(t)` says whether the game is silent at wall
// time t (it then sends nothing). Returns the speaker's report and the delay in ms (frames waiting) over time.
function play({ seconds, pause = [0, 0], drift = 0, silent = () => false }) {
  const speaker = new Speaker();
  let sent = 0,
    nextStep = 0,
    nextAsk = 0,
    device = 0,
    pausedUntil = -1;
  const delays = [];
  const out = [new Float32Array(QUANTUM), new Float32Array(QUANTUM)];
  const end = seconds * RATE;
  const usPerDeviceFrame = 1 / (1 + drift);
  while (nextStep < end || nextAsk < end) {
    if (nextStep <= nextAsk) {
      if (!silent(nextStep / RATE)) {
        const block = new Float32Array(STEP * 2);
        for (let i = 0; i < STEP; i++) block[2 * i] = block[2 * i + 1] = Math.sin((sent + i) / 20);
        sent += STEP;
        speaker.port.onmessage({ data: block });
      }
      nextStep += STEP;
    } else {
      if (device >= pause[0] && pausedUntil < 0 && pause[1]) {
        pausedUntil = nextAsk + (pause[1] / 1000) * RATE;
        nextAsk = pausedUntil;
        continue;
      }
      out[0].fill(0);
      out[1].fill(0);
      speaker.process([], [out]);
      device += QUANTUM;
      delays.push([nextAsk / RATE, (speaker.queued / RATE) * 1000]);
      nextAsk += QUANTUM * usPerDeviceFrame;
    }
  }
  speaker.port.onmessage({ data: 'report' });
  return { told: speaker.port.told.at(-1), sent, delays };
}
const delayAt = (delays, t) => delays.find(([at]) => at >= t)[1];
// On time: the 50 ms the speaker keeps waiting, a block in flight and some room.
const ON_TIME = 65;

test('a device that pauses 220 ms after it starts loses nothing and is back on time within fifteen seconds', () => {
  const { told, sent, delays } = play({ seconds: 20, pause: [512, 220] });
  assert.equal(told.dropped, 0);
  assert.equal(told.played + told.queued, sent);
  assert(delayAt(delays, 1) > 150, 'the pause left a backlog');
  assert(delayAt(delays, 15) < ON_TIME, `${delayAt(delays, 15).toFixed(0)} ms behind after 15 s`);
});

test('the speaker catches up at most 2% faster and slows at most 1%', () => {
  const { told } = play({ seconds: 20, pause: [512, 220] });
  assert(told.fastest <= 1.02 && told.fastest > 1.015, `fastest ${told.fastest}`);
  assert(told.slowest >= 0.99, `slowest ${told.slowest}`);
});

test('a device clock 0.1% slow or fast over ten minutes of music neither drops nor runs dry', () => {
  for (const drift of [-0.001, 0.001]) {
    const { told, sent, delays } = play({ seconds: 600, drift });
    assert.equal(told.dropped, 0, `drift ${drift}`);
    assert.equal(told.dry, 0, `drift ${drift}: ran dry at ${told.dryAt}`);
    assert.equal(told.played + told.queued, sent);
    assert(
      delayAt(delays, 590) < ON_TIME,
      `drift ${drift}: ${delayAt(delays, 590).toFixed(0)} ms behind`,
    );
  }
});

test('each silence empties the queue, and the next sound starts 50 ms behind', () => {
  const { told, delays } = play({ seconds: 6, silent: (t) => t % 2 > 1.5 });
  assert.equal(told.dropped, 0);
  assert.equal(told.dry, 3);
  assert(delayAt(delays, 2.2) < ON_TIME, `${delayAt(delays, 2.2).toFixed(0)} ms behind`);
});
