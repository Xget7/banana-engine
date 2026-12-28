// The tab's tests in headless Chrome: `node check.mjs`, or `node check.mjs walk sound` for some.
// Each plays the place the way a player would (run.mjs, play.js) and this checks what the page reported.
// A test's screenshot is kept in ../out/tab/check-<name>.png.
// Two tiers. The timed tests (`timed` below) hold this machine's CPU, GPU and audio to a frame budget, so they run
// one at a time after the rest, on a machine doing nothing else. `--tier correct` or `--tier timed` runs one
// tier; JOBS=<n> runs n correct tests at once, each in its own process. The last line is the tally.

import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { rgba } from './tab.mjs';

const here = fileURLToPath(new URL('.', import.meta.url));
const privatePlace = fileURLToPath(new URL('../fixtures/xget.rbxl', import.meta.url));
const hasPrivatePlace = existsSync(privatePlace);
// An outer node --test sets NODE_TEST_CONTEXT for its own IPC stream.
// These suites need a separate text report, even inside a regression test.
function moduleTests(...files) {
  const { NODE_TEST_CONTEXT: _, ...env } = process.env;
  const done = spawnSync(process.execPath, ['--test', '--test-reporter=spec', ...files], {
    cwd: here,
    encoding: 'utf8',
    env,
  });
  assert.equal(
    done.status,
    0,
    done.stdout
      ?.split('\n')
      .filter((line) => line.includes('✖'))
      .join(' ') ||
      done.stderr ||
      'exit ' + done.status,
  );
  const passed = done.stdout.match(/\bpass (\d+)/);
  assert(passed && Number(passed[1]) > 0, 'missing test count for ' + files.join(', '));
  return passed[1];
}

function run(name, query, env = {}) {
  const done = spawnSync(process.execPath, ['run.mjs', query], {
    cwd: here,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
    stdio: ['ignore', 'pipe', 'ignore'],
    env: {
      ...(hasPrivatePlace ? { WORLD: privatePlace } : {}),
      ...process.env,
      TIMEOUT: '300000',
      SHOT: '../out/tab/check-' + name + '.png',
      ...env,
    },
  });
  const at = done.stdout.indexOf('{');
  assert(at >= 0, name + ': the page reported nothing (exit ' + done.status + ')');
  const report = JSON.parse(done.stdout.slice(at));
  assert.equal(done.status, 0, name + ': ' + (report.failure || 'exit ' + done.status));
  // Nothing the browser or WebGPU complained of.
  assert.deepEqual(report.diagnostics || [], [], name);
  return report;
}
// A `POS x, y, z State` line's z, and the lines a test's script printed after its own word.
const z = (line) => Number(line.split(', ')[2].split(' ')[0]);
const said = (report, word) =>
  report.said.filter((line) => line.includes(word + ' ')).map((line) => line.split(word + ' ')[1]);
// Errors the game's scripts or Roblox's own raised while a test ran: shown, since each is a gap in the engine.
const errors = (report) => (report.said || []).filter((line) => line.includes(' Error '));
export const runtimeErrors = (report) =>
  [...new Set([...(report.said || []), ...(report.logs || [])])].filter((line) =>
    /^(?:server|client) Error(?: |$)/.test(line),
  );
function assertNoRuntimeErrors(...reports) {
  const failures = [...new Set(reports.flatMap(runtimeErrors))];
  assert.deepEqual(
    failures,
    [],
    `the server or client raised runtime errors: ${failures.join('; ')}`,
  );
}
export function validateFall(report) {
  const lines = said(report, 'FALL');
  assert.equal(lines[0], 'dropped -500 5');
  assert.match(lines[1], /^respawned true /);
  assert.match(lines[2], /^walked /);
  assertNoRuntimeErrors(report);
  return 'respawned';
}
export function validateWalk(report) {
  assert(z(report.logs[0]) < 0, 'the character walked');
  assert.equal(z(report.logs[0]), z(report.logs.at(-1)), 'server and client agree');
  assert(report.cam[2] < report.initial.cam[2] - 25, 'the camera followed');
  assert(report.sound.mixed.frames > 0, 'its steps were mixed');
  assertNoRuntimeErrors(report);
  return `to z ${z(report.logs[0]).toFixed(2)}, ${report.sound.mixed.frames} frames of sound`;
}
const jumps = (report) => said(report, 'TAP').filter((line) => line.startsWith('jumped'));
export function validateJump(tap, hop) {
  const taps = jumps(tap);
  assert.equal(taps.length, 3, 'three taps, three jumps: ' + JSON.stringify(taps));
  const hops = jumps(hop);
  assert(hops.length >= 4, 'Space held jumps at each landing: ' + JSON.stringify(hops));
  assertNoRuntimeErrors(tap, hop);
  return taps.length + ' taps jumped, ' + hops.length + ' jumps with Space held';
}
const tests = {
  // W held for two seconds: Roblox's own controls walk the character 30 studs, the server agrees, and its steps are heard.
  walk() {
    return validateWalk(run('walk', 'play-paced-walk-shot'));
  },
  // Key E at a ProximityPrompt triggers it and the game answers.
  prompt() {
    const r = run('prompt', 'play-paced-prompt-shot'),
      lines = said(r, 'PROMPT');
    assert.match(lines[0], /^at .*DataCrate.* E 0 960, 540$/);
    assert.match(lines[1], /^shown /);
    assert.match(lines[2], /^triggered .* true$/);
    assert.equal(lines[3], 'data 10');
    return lines[3];
  },
  // Every tap of Space is a jump, also one that goes down and comes up between two of the game's steps, and Space held
  // jumps again at each landing.
  jump() {
    return validateJump(run('tap', 'play-paced-tap-shot'), run('hop', 'play-paced-hop-shot'));
  },
  // A fall out of the world kills, the character comes back and walks again.
  fall() {
    return validateFall(run('fall', 'play-paced-fall-shot'));
  },
  // A place with a car (CAR names its file; the one pulled from Roblox if there is one): the driver's seat takes the
  // player who lands on it, W drives the car away with the player still seated, and a jump lets go.
  drive() {
    const place =
      process.env.CAR ||
      fileURLToPath(new URL('../out/compare/place-348095058-v2.rbxl', import.meta.url));
    if (!existsSync(place)) return 'skipped: no place with a car here (CAR names one)';
    const r = run('drive', 'play-paced-drive-shot', { WORLD: place }),
      lines = said(r, 'DRIVE');
    assert(
      lines.some((line) => line === 'sat true true Seated'),
      'the seat took the player: ' + JSON.stringify(lines),
    );
    assert(
      lines.some((line) => line === 'held true'),
      'the seat holds the player where its weld says: ' + JSON.stringify(lines),
    );
    assert(
      lines.some((line) => line === 'moved true'),
      'the car drove away with its driver: ' + JSON.stringify(lines),
    );
    assert(
      lines.some((line) => line === 'left true true'),
      'a jump left the seat: ' + JSON.stringify(lines),
    );
    return (
      'sat, drove and left' +
      errors(r)
        .map((line) => '\n   known: ' + line)
        .join('')
    );
  },
  // A scripted model from Studio, the same car: its own power button, clicked where it is drawn, starts the engine and W
  // drives it. Then the car as a model file (CAR_MODEL names one; .rbxm and .rbxmx beside it are both run) loaded into
  // a running world that has no car: its scripts build it there and it is started and driven the same way.
  model() {
    const place =
      process.env.CAR ||
      fileURLToPath(new URL('../out/compare/place-348095058-v2.rbxl', import.meta.url));
    if (!existsSync(place)) return 'skipped: no place with a car here (CAR names one)';
    const driven = (name, env) => {
      const r = run(name, 'play-paced-' + name.split('-')[0] + '-shot', env),
        lines = said(r, 'IGNITE');
      assert(
        lines.some((line) => line === 'sat true on false'),
        name + ': the seat took the player, engine off: ' + JSON.stringify(lines),
      );
      assert(
        lines.some((line) => line.startsWith('button at ')),
        name + ': the car put its screen on the driver: ' + JSON.stringify(lines),
      );
      assert(
        lines.some((line) => line === 'on true'),
        name + ': a click on its power button started it: ' + JSON.stringify(lines),
      );
      assert(
        lines.some((line) => line === 'moved true'),
        name + ': it drove: ' + JSON.stringify(lines),
      );
      return lines;
    };
    driven('ignite', { WORLD: place });
    const file =
      process.env.CAR_MODEL || fileURLToPath(new URL('../out/models/car.rbxm', import.meta.url));
    const files = [file, file + 'x'].filter(existsSync);
    if (!files.length)
      return 'started and drove in its place; skipped as a file: no model here (CAR_MODEL names one)';
    for (const model of files) {
      const lines = driven('insert-' + model.split('.').pop(), {
        WORLD: fileURLToPath(new URL('baseplate.rbxlx', import.meta.url)),
        MODEL: model,
      });
      assert(
        lines.some((line) => line.startsWith('model loaded ')),
        'the file loaded: ' + JSON.stringify(lines),
      );
    }
    return (
      'started by its button and drove, in its place and inserted from ' +
      files.map((f) => '.' + f.split('.').pop()).join(' and ')
    );
  },
  // What a Studio model moves with, made in a running world: an AlignPosition lifts a platform and an AlignOrientation
  // turns it, a LinearVelocity slides a block level, a rigid AlignPosition pins a block to a post. The server and the
  // player's side both see them where they should be.
  align() {
    const r = run('align', 'play-paced-align-shot', {
        WORLD: fileURLToPath(new URL('baseplate.rbxlx', import.meta.url)),
      }),
      lines = said(r, 'ALIGN');
    for (const side of ['server', 'client'])
      assert(
        lines.includes(side + ' ok true'),
        'the ' + side + ' saw them move as asked: ' + JSON.stringify(lines),
      );
    return lines
      .filter((line) => line.startsWith('client ') && !line.includes(' ok '))
      .map((line) => line.slice(7))
      .join('; ');
  },
  // What a Studio model slides with, made in a running world: a PrismaticConstraint's motor pushes a cart to its limit,
  // another's servo lifts a platform and holds it, and a CylindricalConstraint turns a wheel about its inclined axis.
  slide() {
    const r = run('slide', 'play-paced-slide-shot', {
        WORLD: fileURLToPath(new URL('baseplate.rbxlx', import.meta.url)),
      }),
      lines = said(r, 'SLIDE');
    for (const side of ['server', 'client'])
      assert(
        lines.includes(side + ' ok true'),
        'the ' + side + ' saw them slide as asked: ' + JSON.stringify(lines),
      );
    return lines
      .filter((line) => line.startsWith('client ') && !line.includes(' ok '))
      .map((line) => line.slice(7))
      .join('; ');
  },
  talk() {
    const lines = said(run('talk', 'play-paced-talk-shot'), 'TALK');
    assert.deepEqual([...lines].sort(), ['heard hello', 'sent Sending']);
    return 'the player reads their own chat message';
  },
  // Roblox's rarer idle (Animate rolls it once in ten) played to a standing character: its arm joints are keyed on one
  // keyframe in three with Weight 0 placeholder poses between, which must key nothing, or the arms snap to rest 40 times a second.
  pose() {
    const r = run('pose', 'play-paced-pose-shot'),
      lines = said(r, 'POSE');
    assert(lines.includes('client ok true'), 'the limbs moved smoothly: ' + JSON.stringify(lines));
    return lines
      .filter((line) => !line.includes(' ok '))
      .map((line) => line.slice(7))
      .join('; ');
  },
  // The camera turns with the right button and zooms with the wheel, as the worker hears them.
  mouse() {
    const r = run('mouse', 'play-paced-mouse-shot');
    assert.deepEqual(
      r.pointers.map(([, pointer]) => pointer),
      [256, 258, 256],
      'the game held the mouse while the button was down',
    );
    assert(r.cam[0] < -15, 'the camera turned and backed away');
    return 'camera at ' + r.cam.map((v) => v.toFixed(2));
  },
  // The same through the browser's own mouse events and the page's listeners.
  pointer() {
    const r = run('pointer', 'play-paced-pointer-shot', { HELD_MOUSE: '1' });
    assert.deepEqual(
      r.pointers.map(([, pointer]) => pointer),
      [256, 258, 256],
    );
    assert(r.cam[0] < -15);
    return (
      'camera at ' +
      r.cam.map((v) => v.toFixed(2)) +
      (r.holds.length
        ? ', the browser held the mouse'
        : ', the browser refused to hold the mouse: ' + r.refused)
    );
  },
  // One of Roblox's sounds, played by the game after a real key press, comes out of the page whole. The speaker
  // (sound.test.mjs) loses nothing to a device that pauses or drifts, and catches up to time without a gap.
  sound() {
    moduleTests('tests/sound.test.mjs');
    const r = run('sound', 'play-paced-sound-shot'),
      lines = said(r, 'SOUND');
    assert.match(lines[0], /^loaded 2\.58/);
    assert.equal(lines[1], 'playing true');
    assert.match(lines[2], /^ended/);
    const { played } = r.sound;
    assert.equal(played.state, 'running');
    assert.equal(played.dropped, 0);
    assert.equal(played.dry, 1, 'the sound ran dry once, at its end');
    return `${played.played} frames played, peak ${played.peak.toFixed(3)}`;
  },
  // The canvas fills the window; when the window changes size, the canvas and the game's viewport follow.
  resize() {
    const r = run('resize', 'play-paced-resize-fill-shot'),
      lines = said(r, 'VIEW');
    assert.equal(lines.at(-1), '1000, 600');
    assert.deepEqual(r.canvas, [1000, 600, 1000, 600]);
    return 'viewport ' + lines.join(' then ');
  },
  // The same window on a display with two pixels to each CSS pixel: the canvas has a pixel for each of the display's,
  // the game lays its GUI out in CSS pixels and draws it at the display's, a 100 by 50 frame at (20, 20) on 200 by 100
  // of them at (40, 40), and a press in the middle of the window lands on the button in the middle of the GUI.
  dense() {
    const r = run('dense', 'play-paced-dense-fill-shot', {
        WORLD: here + 'baseplate.rbxlx',
        SCALE: '2',
      }),
      lines = said(r, 'DENSE');
    assert.equal(lines.filter((line) => line.startsWith('view')).at(-1), 'view 1000, 600');
    assert.deepEqual(r.canvas, [2000, 1200, 1000, 600]);
    assert(lines.includes('pressed'), 'the press reached the button: ' + JSON.stringify(lines));
    const png = readFileSync(here + '../out/tab/check-dense.png'),
      width = png.readUInt32BE(16),
      pixels = rgba(png),
      box = [Infinity, Infinity, -1, -1];
    let magenta = 0;
    for (let i = 0; i < pixels.length; i += 4)
      if (pixels[i] > 240 && pixels[i + 1] < 16 && pixels[i + 2] > 240) {
        const x = (i / 4) % width,
          y = Math.floor(i / 4 / width);
        magenta++;
        box[0] = Math.min(box[0], x);
        box[1] = Math.min(box[1], y);
        box[2] = Math.max(box[2], x + 1);
        box[3] = Math.max(box[3], y + 1);
      }
    assert.equal(width, 2000, 'the shot is the canvas');
    assert.deepEqual(box, [40, 40, 240, 140]);
    assert.equal(magenta, 200 * 100);
    return (
      'canvas 2000 by 1200 for a 1000 by 600 viewport; the frame on ' + magenta + ' display pixels'
    );
  },
  // Ten seconds standing still: the place's content arrives and the game keeps to the clock.
  // Roblox's own top bar, chat and logo button are hidden, as in the editor this lab copies.
  look() {
    const r = run('look', 'play-paced-look-shot&steps=600'),
      [step, packet, draw] = r.timing.mean;
    assert.deepEqual(said(r, 'BARE'), ['logo off']);
    assert(r.initial.changed > 3000, 'the whole place was drawn');
    assert(r.pixels.colors > 1000, 'the picture is not flat');
    assert(step + packet + draw < 8, 'a frame costs under half its time');
    return (
      `${r.n} frames for ${r.steps} steps in ${(r.elapsed / 1000).toFixed(1)} s; a frame costs ${(step + packet + draw).toFixed(1)} ms` +
      errors(r)
        .map((line) => '\n   known: ' + line)
        .join('')
    );
  },
  // The starter world's ground keeps the brightness of its own sun, sky and haze.
  // A canvas drawn without its sRGB view comes out much darker.
  light() {
    const r = run('light', 'play-paced-look-shot&steps=200', { WORLD: here + 'baseplate.rbxlx' });
    const ground = [139, 148, 166];
    for (const [i, channel] of r.pixels.strip.entries())
      assert(
        Math.abs(channel - ground[i]) <= 6,
        'the ground is drawn at ' + r.pixels.strip + ', not near ' + ground,
      );
    return 'ground at ' + r.pixels.strip;
  },
  // The character wears its player's Roblox avatar, asked from Roblox through the relay: user 1, Roblox's own
  // account, unless the page names another. What an account wears is its owner's to change, so this checks the kinds.
  skin() {
    const r = run('skin', 'play-paced-skin-shot', { WORLD: here + 'baseplate.rbxlx' }),
      lines = said(r, 'SKIN server');
    assert.equal(lines[0], 'player Player1 1 R15');
    for (const kind of ['Accessory ', 'Shirt ', 'Pants '])
      assert(lines[1].includes(kind), 'no ' + kind + 'in: ' + lines[1]);
    assert.equal(lines.at(-1), 'loaded true');
    assert.deepEqual(
      said(r, 'SKIN client').filter((_, i) => i !== 2),
      lines.filter((_, i) => i !== 2),
      'the client sees and hears what the server did',
    );
    return lines[1];
  },
  // A world's tools are the player's to hold: Roblox's hotbar is on, and its 1 key equips the tool the server gave.
  backpack() {
    const r = run('backpack', 'play-paced-backpack-shot', { WORLD: here + 'baseplate.rbxlx' }),
      lines = said(r, 'BACKPACK');
    assert(lines.includes('client hotbar true'), 'the hotbar is off: ' + JSON.stringify(lines));
    assert(
      lines.includes('client equipped CheckTool'),
      'the 1 key equipped nothing: ' + JSON.stringify(lines),
    );
    return 'the 1 key equipped the tool from the hotbar';
  },
  // A phone's finger and a gamepad play as they do in Studio, through Roblox's own controls.
  touch() {
    const lines = said(
      run('touch', 'play-paced-touch-shot', {
        WORLD: here + 'baseplate.rbxlx',
      }),
      'TOUCH',
    );
    assert.deepEqual(lines, [
      'enabled false',
      'began 192 320 gui true',
      'finger walked false',
      'began 192 320 gui true',
      'finger walked true',
      'pad Gamepad1 preferred Gamepad',
      'pad walked true',
      'jumped',
      'left Gamepad1',
    ]);
    return 'a finger on the thumbstick and a pad walked the character';
  },
  // `user=<name>` in the page's address: Roblox says who that is, and the character wears their avatar.
  user() {
    const r = run('user', 'play-paced-skin-shot&user=builderman', {
        WORLD: here + 'baseplate.rbxlx',
      }),
      lines = said(r, 'SKIN server');
    assert.equal(lines[0], 'player builderman 156 R15');
    assert(lines[1].includes('Accessory '), 'no accessory in: ' + lines[1]);
    return lines[0] + ', ' + lines[1];
  },
  // The relay's rules, with Roblox played by a stand-in (relay.test.mjs): which hosts it reaches, where the key goes,
  // and how long an answer stands.
  relay() {
    const passed = moduleTests('tests/relay.test.mjs');
    return passed + ' rules hold';
  },
  // The sync with Roblox, with Open Cloud played by a stand-in that answers as the reference says (roblox-standin.mjs):
  // the client's calls and where the key goes (opencloud.test.mjs), and the server's rules for the tab (sync.test.mjs).
  opencloud() {
    const passed = moduleTests('tests/opencloud.test.mjs', 'tests/sync.test.mjs');
    return passed + ' rules hold';
  },
  // The meter that says where a played frame's time goes (perf.js) counts as it should, and a place that has
  // loaded is drawn at the display's rate with the game on time.
  perf() {
    moduleTests('tests/perf.test.mjs');
    const p = run('perf', 'play-paced-look-fill&steps=600').perf;
    assert(p.frames > 200, 'frames were measured');
    // The second half of the run: the first has content still arriving.
    assert(p.frame.p50 < 20, 'half the frames come within 20 ms: ' + p.frame.p50.toFixed(1));
    assert(p.step.p50 + p.packet.p50 + p.draw.p50 < 8, 'a frame costs under half its time');
    return `${p.fps.toFixed(0)} frames a second, game at ${(100 / p.slowdown).toFixed(0)}% speed, slowest phase ${p.worst} (${p[p.worst].p50.toFixed(1)} ms)`;
  },
  // A place's files arrive several at a time and without holding up a frame: the place has loaded within
  // three seconds of play, and the game kept close to its speed meanwhile. (One file a step, each step waiting
  // for it, took ten seconds at half the frames.)
  load() {
    const r = run('load', 'play-paced-look-fill&steps=300'),
      p = r.perf;
    assert(r.loadedAt > 0, 'files were asked for');
    assert(r.loadedAt < 140, 'the last file was asked for at step ' + r.loadedAt);
    assert(
      p.slowdown < 1.12,
      'the game ran at ' + (100 / p.slowdown).toFixed(0) + '% of its speed',
    );
    return `loaded by step ${r.loadedAt}, game at ${(100 / p.slowdown).toFixed(0)}% speed meanwhile, ${p.fps.toFixed(0)} frames a second`;
  },
  // The page pulls a place from Roblox by its id, draws it, and saves it back when its player says so (sync.tab.mjs).
  sync() {
    const done = spawnSync(process.execPath, ['sync.tab.mjs'], {
      cwd: here,
      encoding: 'utf8',
      maxBuffer: 1 << 26,
      stdio: ['ignore', 'pipe', 'ignore'],
    });
    assert.equal(
      done.status,
      0,
      done.stdout
        .split('\n')
        .filter((line) => line.startsWith('FAIL'))
        .join(' ') || 'exit ' + done.status,
    );
    const report = JSON.parse(done.stdout.slice(0, done.stdout.lastIndexOf('}') + 1));
    return `place 777 pulled, drawn after ${report.firstFrameMs} ms and saved back in ${report.roblox.length} requests`;
  },
  // The command line: check, pull, save, run, and the tab's engine held against Roblox's on one place file (roblox.test.mjs).
  roblox() {
    const passed = moduleTests('tests/roblox.test.mjs');
    return passed + ' commands hold';
  },
  // An add-on (addon.mjs; here addon-check): what the server serves of it (addon.test.mjs), and in a played place its
  // scripts run on both sides, its page fires its event with plain values and asks its own route, a key it keeps stays
  // from the game, and an event it does not name is refused.
  addon() {
    const passed = moduleTests('tests/addon.test.mjs');
    const r = run('addon', 'play-paced-addon-shot', {
        ADDON: 'addon-check',
        WORLD: here + 'baseplate.rbxlx',
      }),
      lines = said(r, 'ADDON');
    for (const line of [
      'server ran',
      'client ran',
      'fired string:values number:7 number:-2.5 boolean:true string:quote " bracket ]] slash \\ accent é string:styled',
      'fired string:route string:pong',
      'fired string:key string:KeyK',
      'game heard J',
    ])
      assert(
        lines.includes(line),
        'the game never said ADDON ' + line + ': ' + JSON.stringify(lines),
      );
    assert(!lines.includes('game heard K'), 'a key the add-on kept reached the game');
    assert(
      r.host.some((line) => line.startsWith('[addon] refused Nope')),
      'an event the add-on does not name was fired: ' + JSON.stringify(r.host),
    );
    return passed + ' rules hold; scripts, page, route and keys work in play';
  },
  // The page a person opens to play, watched from outside (manual.mjs): it fills the window, walks and turns, and complains of nothing.
  manual() {
    // It checks the page of a server with no key, whatever this shell has.
    const { ROBLOX_OPEN_CLOUD_API_KEY: _, ...env } = process.env;
    const done = spawnSync(process.execPath, ['manual.mjs'], {
      cwd: here,
      encoding: 'utf8',
      maxBuffer: 1 << 26,
      stdio: ['ignore', 'pipe', 'ignore'],
      env,
    });
    assert.equal(
      done.status,
      0,
      done.stdout
        .split('\n')
        .filter((line) => line.startsWith('FAIL'))
        .join(' ') || 'exit ' + done.status,
    );
    const report = JSON.parse(done.stdout.slice(0, done.stdout.lastIndexOf('}') + 1));
    return `first frame after ${report.firstFrameMs} ms, canvas ${report.before.canvas.join(' by ')}`;
  },
};
// The tests that measure time rather than behavior.
const timed = new Set(['look', 'perf', 'load', 'sound']);
const needPrivatePlace = new Set(['prompt', 'look']);
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2),
    at = args.indexOf('--tier'),
    tier = at >= 0 ? args.splice(at, 2)[1] : null;
  if (tier && !['correct', 'timed'].includes(tier))
    throw new Error('--tier is correct or timed, not ' + tier);
  const unknown = args.filter((name) => !(name in tests));
  if (unknown.length) throw new Error('no such test: ' + unknown.join(', '));
  const chosen = Object.keys(tests).filter(
    (name) =>
      (!args.length || args.includes(name)) && (!tier || (tier === 'timed') === timed.has(name)),
  );
  const skipped = hasPrivatePlace ? [] : chosen.filter((name) => needPrivatePlace.has(name));
  for (const name of skipped) console.log(`SKIP ${name}: needs fixtures/xget.rbxl`);
  const runnable = chosen.filter((name) => !skipped.includes(name));
  const results = [];
  const record = (line) => {
    console.log(line);
    results.push(line);
  };
  const one = (name) => {
    try {
      record('PASS ' + name + ': ' + tests[name]());
    } catch (e) {
      record('FAIL ' + name + ': ' + e.message);
    }
  };
  // One test in a process of its own, for JOBS: its PASS or FAIL line, whatever else it printed, and its exit.
  const apart = (name) =>
    new Promise((done) => {
      const child = spawn(process.execPath, [fileURLToPath(import.meta.url), name], {
        cwd: here,
        stdio: ['ignore', 'pipe', 'inherit'],
      });
      let out = '';
      child.stdout.on('data', (text) => (out += text));
      child.on('close', (code) => {
        const line = out.split('\n').find((line) => /^(PASS|FAIL) /.test(line));
        record(line || 'FAIL ' + name + ': exit ' + code + ' without a result');
        done();
      });
    });
  const jobs = Math.max(1, Number(process.env.JOBS) || 1),
    correct = runnable.filter((name) => !timed.has(name));
  if (jobs > 1 && correct.length > 1) {
    const queue = [...correct];
    await Promise.all(
      Array.from({ length: Math.min(jobs, queue.length) }, async () => {
        while (queue.length) await apart(queue.shift());
      }),
    );
  } else correct.forEach(one);
  runnable.filter((name) => timed.has(name)).forEach(one);
  const failed = results
    .filter((line) => line.startsWith('FAIL'))
    .map((line) => line.slice(5, line.indexOf(':')));
  console.log(
    `${results.length - failed.length} of ${results.length} PASS` +
      (failed.length ? `; FAIL: ${failed.join(', ')}` : ''),
  );
  process.exitCode = failed.length ? 1 : 0;
}
