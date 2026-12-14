import assert from 'node:assert/strict';
import test from 'node:test';
import { feedback, slide } from '../feedback.js';

test('interface cues respect gestures, mute, throttling and reduced motion', (t) => {
  const settings = new Map();
  const button = {
    setAttribute(key, value) {
      this[key] = value;
    },
  };
  const events = [];
  const parameter = {
    setValueAtTime() {},
    linearRampToValueAtTime() {},
    exponentialRampToValueAtTime() {},
  };
  const audio = {
    state: 'suspended',
    currentTime: 1,
    resume() {
      this.state = 'running';
      return Promise.resolve();
    },
    createOscillator() {
      return {
        frequency: parameter,
        connect() {},
        start(at) {
          events.push(at);
        },
        stop() {},
      };
    },
    createGain() {
      return { gain: parameter, connect() {} };
    },
  };
  const globals = {
    window: new EventTarget(),
    document: { hidden: false },
    matchMedia: () => ({ matches: true }),
    localStorage: {
      getItem: (key) => settings.get(key),
      setItem: (key, value) => settings.set(key, value),
    },
  };
  for (const [key, value] of Object.entries(globals)) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { configurable: true, value });
    t.after(() => {
      if (previous) Object.defineProperty(globalThis, key, previous);
      else Reflect.deleteProperty(globalThis, key);
    });
  }
  const play = feedback(button, audio);
  play('ready');
  assert.deepEqual(events, []);
  play('tap', true);
  play('tap', true);
  assert.deepEqual(events, [1]);
  button.onclick();
  assert.equal(button['aria-pressed'], 'false');
  play('done');
  assert.equal(events.length, 1);
  const next = { ...button };
  feedback(next, audio);
  assert.equal(next['aria-pressed'], 'false');
  next.onclick();
  assert.equal(events.length, 3);
  assert.ok(events[2] > events[1]);
  slide(
    {
      animate() {
        assert.fail('unexpected slide');
      },
    },
    10,
  );
});
