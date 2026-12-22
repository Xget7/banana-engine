import assert from 'node:assert/strict';
import test from 'node:test';
import { runtimeErrors, validateFall, validateJump, validateWalk } from '../check.mjs';

const warnings = [
  'client Warning Camera: request Error while loading',
  'server Warning DataStore: request Error while loading',
  'client Output Diagnostic Error text',
  'server Output Diagnostic Error text',
];

const fall = [
  'client Output FALL dropped -500 5',
  'client Output FALL respawned true 0, 4.202451705932617, 0',
  'client Output FALL walked 0, 3.1924495697021484, -10.093245506286621',
];

const walk = {
  logs: ['client Output POS 0, 5, -10 State', 'client Output POS 0, 5, -10 State'],
  cam: [0, 5, -30],
  initial: { cam: [0, 5, 0] },
  sound: { mixed: { frames: 120 } },
};

const jumped = 'client Output TAP jumped 0, 6, 0';
const tap = { said: [jumped, jumped, jumped] };
const hop = { said: [jumped, jumped, jumped, jumped] };

test('fall accepts a clean respawn and walk', () => {
  assert.equal(validateFall({ said: fall }), 'respawned');
});

test('fall rejects actual server and client runtime errors', () => {
  for (const error of [
    "client Error Players.Player1.PlayerScripts.PlayerModule.CameraModule.ZoomController.Popper:187: attempt to index nil with 'IsA'",
    'server Error Workspace.Script:3: attempt to call a nil value',
  ]) {
    const report = { said: [fall[0], error, fall[1], fall[2]] };
    assert.deepEqual(runtimeErrors(report), [error]);
    assert.throws(
      () => validateFall(report),
      (thrown) => thrown.message.includes(error),
    );
  }
});

test('fall ignores warnings and output messages that mention errors', () => {
  const report = {
    said: [fall[0], warnings[0], fall[1], warnings[1], warnings[2], fall[2]],
    host: [
      '[rook] WARN web: GET https://avatar.roblox.com/v1/users/1/avatar: not in replay cache',
      '[host] WARN content: HttpError while loading',
    ],
  };
  assert.deepEqual(runtimeErrors(report), []);
  assert.equal(validateFall(report), 'respawned');
});

test('fall keeps the dropped, respawned and walked assertions', () => {
  for (const said of [
    [fall[0].replace('-500 5', '-500 4'), fall[1], fall[2]],
    [fall[0], 'client Output FALL respawned false 0, 4.202451705932617, 0', fall[2]],
    [fall[0], fall[1], 'client Output FALL stayed 0, 3.1924495697021484, -10.093245506286621'],
  ])
    assert.throws(() => validateFall({ said }));
});

test('walk accepts a clean walk and ignores warnings', () => {
  const report = {
    ...walk,
    said: warnings,
    logs: [walk.logs[0], ...warnings, walk.logs.at(-1)],
  };
  assert.deepEqual(runtimeErrors(report), []);
  assert.equal(validateWalk(report), 'to z -10.00, 120 frames of sound');
});

test('walk rejects actual server and client runtime errors after walking', () => {
  for (const error of [
    "client Error Players.Player1.PlayerScripts.PlayerModule.CameraModule.ZoomController.Popper:187: attempt to index nil with 'IsA'",
    'server Error Workspace.Script:3: attempt to call a nil value',
  ]) {
    for (const report of [
      { ...walk, said: [...walk.logs, error] },
      { ...walk, logs: [walk.logs[0], error, walk.logs.at(-1)] },
    ]) {
      assert.deepEqual(runtimeErrors(report), [error]);
      assert.throws(
        () => validateWalk(report),
        (thrown) => thrown.message.includes(error),
      );
    }
  }
});

test('walk keeps its movement, agreement, camera and sound assertions', () => {
  assert.throws(
    () =>
      validateWalk({
        ...walk,
        logs: ['client Output POS 0, 5, 10 State', 'client Output POS 0, 5, 10 State'],
      }),
    /the character walked/,
  );
  assert.throws(
    () =>
      validateWalk({
        ...walk,
        logs: ['client Output POS 0, 5, -10 State', 'client Output POS 0, 5, -9 State'],
      }),
    /server and client agree/,
  );
  assert.throws(() => validateWalk({ ...walk, cam: [0, 5, -20] }), /the camera followed/);
  assert.throws(
    () => validateWalk({ ...walk, sound: { mixed: { frames: 0 } } }),
    /its steps were mixed/,
  );
});

test('jump accepts clean tap and hop reports and ignores warnings', () => {
  const cleanTap = { said: [...tap.said, ...warnings], logs: warnings };
  const cleanHop = { said: [...hop.said, ...warnings], logs: warnings };
  assert.deepEqual(runtimeErrors(cleanTap), []);
  assert.deepEqual(runtimeErrors(cleanHop), []);
  assert.equal(validateJump(cleanTap, cleanHop), '3 taps jumped, 4 jumps with Space held');
});

test('jump rejects actual server and client runtime errors in tap and hop', () => {
  for (const error of [
    "client Error Players.Player1.PlayerScripts.PlayerModule.CameraModule.ZoomController.Popper:187: attempt to index nil with 'IsA'",
    'server Error Workspace.Script:3: attempt to call a nil value',
  ]) {
    for (const [tapReport, hopReport] of [
      [{ said: [...tap.said, error] }, hop],
      [tap, { said: [...hop.said, error] }],
      [tap, { said: hop.said, logs: [...hop.said, error] }],
    ]) {
      assert.throws(
        () => validateJump(tapReport, hopReport),
        (thrown) => thrown.message.includes(error),
      );
    }
  }
});

test('jump keeps its tap and hold assertions', () => {
  assert.throws(() => validateJump({ said: [jumped, jumped] }, hop), /three taps, three jumps/);
  assert.throws(
    () => validateJump(tap, { said: [jumped, jumped, jumped] }),
    /Space held jumps at each landing/,
  );
});
