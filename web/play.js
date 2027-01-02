import { coveredFrames, loading } from './loading.js';
import { pads } from './pads.js';

// `query` is the page's query without `user`, the Roblox name or id of who plays, and `place`, the id of the place
// to pull from Roblox; `gpu` in it runs the first test this page had. `addon` is what the server's add-on brings
// (addon.mjs), of which the page runs the modules.
export async function play(worker, result, report, query, user, place, addon = {}) {
  const load = loading();
  window.rookLoad = load.status;
  const started = performance.now(),
    test = query.includes('gpu');
  const canvas = document.querySelector('canvas'),
    diagnostics = [];
  // Whether the game has drawn its first frame and takes input.
  let ready = false;
  const record = (e) => {
    if (diagnostics.length < 6) diagnostics.push(String(e));
  };
  const fail = (e) => report({ failure: String(e), stack: e.stack, diagnostics });
  if (test) {
    const error = console.error;
    console.error = (...a) => {
      record(a.join(' '));
      error(...a);
    };
    const request = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function (...a) {
      const device = await request.apply(this, a);
      device.addEventListener('uncapturederror', (e) => record(e.error.message));
      return device;
    };
  }
  window.addEventListener('error', (e) => record(e.message));
  window.addEventListener('unhandledrejection', (e) => record(e.reason));
  // To play, the canvas fills the window and follows its size; a test keeps 960 by 540 unless the query says `fill`.
  // The canvas has a pixel for each of the display's, and the game lays its GUI out in CSS pixels (`gui`), as a page
  // does: the view draws the GUI's lengths at the canvas's pixels and the game makes small text at the display's.
  const fill = !test && (!query.includes('paced') || query.includes('fill'));
  if (fill) document.documentElement.classList.add('fill');
  else {
    canvas.style.width = canvas.width + 'px';
    canvas.style.height = canvas.height + 'px';
  }
  let gui = [1, 1];
  // The canvas's size on the display: the device-pixel box a ResizeObserver measured, where the browser gives one,
  // which lands each canvas pixel on one of the display's; else the CSS box at the display's pixels to each CSS pixel.
  const fit = (seen) => {
    gui = [Math.max(1, canvas.clientWidth), Math.max(1, canvas.clientHeight)];
    const box = seen?.devicePixelContentBoxSize?.[0];
    canvas.width = box?.inlineSize || Math.round(gui[0] * devicePixelRatio);
    canvas.height = box?.blockSize || Math.round(gui[1] * devicePixelRatio);
  };
  // The display's pixels to each GUI pixel, for the game's text.
  const density = () => devicePixelRatio;
  fit();
  const draw = await import('./draw.js');
  await draw.default();
  const options = new URLSearchParams(query);
  const nativeResolution = options.has('nativeResolution');
  let view;
  try {
    view = await draw.init(canvas, nativeResolution);
  } catch (e) {
    return fail(e);
  }
  view.resize(canvas.width, canvas.height, ...gui);
  // Rendering policy follows the session, independent of the loaded avatar,
  // place and add-ons. Captures and GPU tests control their own timing.
  if (!test && !query.includes('paced') && !query.includes('bake'))
    view.enable_interactive?.(options.has('sharp'));
  // Where each frame's time goes (perf.js): shown with `perf` in the query or F2, and told to the server.
  const { watch, benchmark } = await import('./perf.js');
  let measure;
  if (options.has('benchmark')) {
    measure = benchmark(
      canvas,
      load.status,
      view,
      result.adapter,
      options.has('sharp'),
      nativeResolution,
    );
  }
  const perf = watch(query, () => {
    const stats = view.stats();
    return {
      canvas: [canvas.width, canvas.height],
      window: [innerWidth, innerHeight],
      dpr: devicePixelRatio,
      overlap,
      scene: stats.match(/parts \d+ meshes \d+ lights \d+/)?.[0] || '',
      gpuFrameMs: Number(stats.match(/gpuFrameMs ([\d.]+)/)?.[1]) || null,
      renderScale: Number(stats.match(/renderScale ([\d.]+)/)?.[1]) || null,
    };
  });
  const covered = coveredFrames(
    new URLSearchParams(query).get('covered') === 'stage' && typeof view.stage === 'function',
  );
  // The trip the worker is on, or null while it is idle: how many steps it was asked for and when, and the game's step
  // at its end. The worker holds one at a time, so the next packet is always this trip's. It starts on the first scene.
  let outstanding = { steps: 0 };
  // Last file activity, retained for the paced tests. Readiness comes from the loader.
  let loadedAt = 0;
  // A new window size or display density (another screen, the page zoomed) sizes the canvas again.
  const resized = new ResizeObserver(([seen]) => {
    const before = [canvas.width, canvas.height, ...gui];
    fit(seen);
    if ([canvas.width, canvas.height, ...gui].every((v, i) => v === before[i])) return;
    view.resize(canvas.width, canvas.height, ...gui);
    if (ready) worker.postMessage({ view: gui, density: density() });
  });
  try {
    resized.observe(canvas, { box: 'device-pixel-content-box' });
  } catch {
    resized.observe(canvas);
  }
  // Sound: the worker mixes what the player hears, a worklet plays it (sound.js). A browser lets a page be heard
  // only after a key or a press, so the first one starts it; what was mixed before that is not played.
  let audio, speaker, audioOutput;
  const heard = { frames: 0, sent: 0, peak: 0 };
  try {
    audio = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
    audioOutput = audio.createGain();
    audioOutput.connect(audio.destination);
    await audio.audioWorklet.addModule('sound.js');
    speaker = new AudioWorkletNode(audio, 'game-sound', {
      numberOfInputs: 0,
      outputChannelCount: [2],
    });
    speaker.connect(audioOutput);
  } catch (e) {
    record('no sound: ' + e);
  }
  const wake = () => {
    if (audio && audio.state === 'suspended') audio.resume().catch(record);
  };
  // The add-on's modules. Each one's attach(api) is given the page's means and may return hooks, which the page calls:
  //   key(e)            a key going down while the game takes input: true keeps it from the game
  //   read(logs, host)  each frame's lines from the game and from the host
  //   frame(bytes)      each scene packet, before it is drawn
  //   playAfter         successful content jobs required for automatic partial play
  //   progress(status)  initial load counters while streaming and once on settlement
  //   batch()           how many game steps run between two draws while it says so (one otherwise)
  // A hook that throws is dropped, and what it threw goes with the page's complaints.
  const hooks = [];
  // An add-on may stop the game's clock while something else has the screen.
  let paused = false,
    pause = () => {};
  const api = {
    pause: (on) => pause(on),
    gameKey: (event) => routeKey(event, true),
    worker,
    canvas,
    view,
    audio,
    audioOutput,
    query,
    user,
    place,
    ready: () => ready,
    wake,
    // The game's viewport, [width, height] in CSS pixels: what its camera's ViewportSize, ViewportPointToRay and its GUI
    // measure in. The canvas has more pixels than that on a dense display.
    viewport: () => [...gui],
    // One of the add-on's events in ServerStorage, fired with plain values (worker.js says which it takes).
    fire: (event, ...args) => worker.postMessage({ fire: { event, args } }),
  };
  for (const name of addon.page || [])
    try {
      hooks.push({ name, ...(await import('./' + name)).attach(api) });
    } catch (e) {
      record('add-on ' + name + ': ' + e);
      console.error(e);
    }
  const ask = (hook, ...args) =>
    hooks.map((h) => {
      if (typeof h[hook] !== 'function') return undefined;
      try {
        return h[hook](...args);
      } catch (e) {
        record('add-on ' + h.name + ' ' + hook + ': ' + e);
        console.error(e);
        delete h[hook];
        return undefined;
      }
    });
  // Add-ons may replace the loading art. Leave it in place and give
  // progress its own element after they have attached.
  const playAfter = hooks.find(
    (h) => Number.isSafeInteger(h.playAfter) && h.playAfter > 0,
  )?.playAfter;
  const progress = document.createElement('small');
  const partial = document.createElement('button');
  partial.textContent = 'Enter while content is still loading';
  partial.hidden = true;
  partial.onclick = () => {
    if (!load.enterPartial(performance.now())) return;
    joining.hidden = true;
    if (!playAfter) hint.textContent = 'Still loading world content…';
    ask('progress', load.status);
  };
  if (!joining.hidden) joining.append(progress, partial);
  let warning,
    warningTimer,
    shownFailures = 0,
    shownCancellations = 0;
  const opened = () => {
    joining.hidden = true;
    hint.textContent = '';
    warning = document.getElementById('load-warning');
    warning.onclick = () => {
      warning.hidden = true;
      warning = null;
    };
  };
  const updateWarning = ({ failed, cancelled }) => {
    if (failed === shownFailures && cancelled === shownCancellations) return;
    shownFailures = failed;
    shownCancellations = cancelled;
    warning.textContent =
      ['Content incomplete', failed && failed + ' failed', cancelled && cancelled + ' cancelled']
        .filter(Boolean)
        .join(', ') + ' ×';
    warning.hidden = false;
    const shown = warning;
    clearTimeout(warningTimer);
    warningTimer = setTimeout(() => {
      shown.hidden = true;
    }, 3000);
  };
  // The worklet's own count of what it played, for a paced test's report.
  const played = () =>
    speaker
      ? new Promise((done) => {
          speaker.port.onmessage = ({ data }) => done({ ...data, state: audio.state });
          speaker.port.postMessage('report');
          setTimeout(() => done({ state: audio.state, silent: true }), 500);
        })
      : Promise.resolve({ state: 'none' });
  // Every key goes to the game by its code; the host knows which ones Roblox names.
  const held = new Set();
  // The mouse, in canvas pixels: where it is, or how far it moved while the game holds it. The game holds it to
  // turn the camera; the page then asks the browser to hold it too (pointer lock), which hides it and lets it
  // move without end. A browser may refuse, so the moves are sent the same way with or without its hold.
  // Moves wait for the next frame or the next key, button or wheel, so a fast mouse sends one message a frame
  // and the game still hears everything in the order it happened.
  let at = null,
    moved = [0, 0],
    wanted = false;
  // The fingers down, by the browser's id for each: where each one is, and whether the game has been told.
  const fingers = new Map();
  const touch = (id, state, at) => worker.postMessage({ touch: id, state, at });
  const flush = () => {
    for (const [id, finger] of fingers) {
      if (finger.told) continue;
      finger.told = true;
      touch(id, 1, finger.at);
    }
    if (moved[0] || moved[1]) {
      worker.postMessage({ motion: moved });
      moved = [0, 0];
    }
    if (at) {
      worker.postMessage({ mouse: at });
      at = null;
    }
  };
  const point = (e) => {
    const b = canvas.getBoundingClientRect();
    return [((e.clientX - b.left) * gui[0]) / b.width, ((e.clientY - b.top) * gui[1]) / b.height];
  };
  const holding = () => document.pointerLockElement === canvas;
  canvas.onpointermove = (e) => {
    if (!ready) return;
    if (e.pointerType === 'touch') {
      if (fingers.has(e.pointerId)) fingers.set(e.pointerId, { at: point(e), told: false });
      return;
    }
    if (e.button >= 0 && e.button <= 2) {
      const down = (e.buttons & [1, 4, 2][e.button]) !== 0;
      if (down !== pressed.has([1, 3, 2][e.button])) button(e, down);
    }
    if (holding() || wanted) {
      const b = canvas.getBoundingClientRect();
      moved[0] += (e.movementX * gui[0]) / b.width;
      moved[1] += (e.movementY * gui[1]) / b.height;
    } else at = point(e);
  };
  // Roblox counts the buttons left, right, middle; the browser left, middle, right.
  const pressed = new Set();
  const button = (e, down) => {
    if (!ready || e.button > 2) return;
    const which = [1, 3, 2][e.button];
    if (down) {
      pressed.add(which);
      canvas.setPointerCapture(e.pointerId);
      denied = false;
      wake();
    } else if (!pressed.delete(which)) return;
    if (!holding()) at = point(e);
    flush();
    worker.postMessage({ button: which, down });
  };
  const unpress = () => {
    flush();
    for (const which of pressed) worker.postMessage({ cancel: which });
    pressed.clear();
  };
  const lift = (id, at, state = 2) => {
    if (!fingers.has(id)) return;
    flush();
    fingers.delete(id);
    touch(id, state, at);
  };
  canvas.onpointerdown = (e) => {
    if (e.pointerType !== 'touch') return button(e, true);
    if (!ready) return;
    canvas.setPointerCapture(e.pointerId);
    flush();
    fingers.set(e.pointerId, { at: point(e), told: true });
    touch(e.pointerId, 0, point(e));
  };
  canvas.onpointerup = (e) => {
    if (e.pointerType !== 'touch') return button(e, false);
    // The browser lets a page be heard once a finger lifts, not when it goes down.
    wake();
    lift(e.pointerId, point(e));
  };
  canvas.onpointercancel = (e) => {
    if (e.pointerType !== 'touch') return unpress();
    lift(e.pointerId, fingers.get(e.pointerId)?.at, 3);
  };
  // Every finger is the game's: the browser neither scrolls nor zooms with one.
  canvas.style.touchAction = 'none';
  canvas.oncontextmenu = (e) => e.preventDefault();
  // One notch of a wheel is 100 pixels here; forward is negative.
  canvas.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      if (ready) {
        flush();
        worker.postMessage({ wheel: -e.deltaY / 100 });
      }
    },
    { passive: false },
  );
  // Hold and show the mouse as the game asks, each frame: the camera turning with the right button holds it
  // where it is. The browser only grants a hold after a press, and the player's Escape ends it: asked again at the next press.
  const cursors = ['none', 'default', 'pointer', 'text', 'grab', 'grabbing'];
  let asking = false,
    denied = false,
    refused;
  document.addEventListener('pointerlockchange', () => {
    asking = false;
    if (!holding()) denied = true;
  });
  document.addEventListener('pointerlockerror', () => {
    asking = false;
    denied = true;
  });
  function hold(pointer) {
    canvas.style.cursor = cursors[pointer >> 8] || 'default';
    const lock = pointer & 255;
    wanted = lock > 0;
    if (lock && !holding() && !asking && !denied && document.hasFocus()) {
      asking = true;
      Promise.resolve(canvas.requestPointerLock()).catch((e) => {
        refused = String(e);
      });
    } else if (!lock && holding()) document.exitPointerLock();
  }
  function key(code, down) {
    if (!ready) return;
    if (down) held.add(code);
    else if (!held.delete(code)) return;
    flush();
    worker.postMessage({ key: code, down });
  }
  function routeKey(e, exclusive) {
    if (!joining.hidden) return;
    // A key pressed in one of the page's own controls (a button, a field, an add-on's panel) is the control's.
    if (e.target instanceof Element && e.target !== document.body && e.target !== canvas) return;
    // Shortcuts stay the browser's. macOS sends no keyup for a key pressed with Command, so it would stick.
    const shortcut = e.metaKey || e.ctrlKey || /^F\d+$/.test(e.code);
    if (!shortcut || (exclusive && !e.metaKey)) e.preventDefault();
    wake();
    if (!exclusive && ready && ask('key', e).includes(true)) return;
    if (!e.metaKey || e.code.startsWith('Meta')) key(e.code, true);
  }
  window.onkeydown = (event) => routeKey(event, false);
  window.onkeyup = (e) => key(e.code, false);
  let lastSubmitted = 0,
    frameMs = 0,
    stopped = false,
    prev = 0,
    debt = 0,
    n = 0,
    steps = 0;
  const release = () => {
    for (const code of held) key(code, false);
    for (const [id, finger] of fingers) lift(id, finger.at, 3);
    unpress();
    prev = 0;
    debt = 0;
  };
  const foreground = () => !document.hidden && document.hasFocus();
  const budget = () => {
    if (ready) worker.postMessage({ foreground: foreground() });
  };
  window.onblur = () => {
    release();
    budget();
    if (ready) worker.postMessage({ focus: false });
  };
  window.onfocus = () => {
    budget();
    if (ready) worker.postMessage({ focus: true });
  };
  // The place's sync with Roblox, when the server has a key and names a place to save to (sync.mjs): a button
  // that sends the place file this tab loaded back to Roblox as a new version. A save changes the place on
  // Roblox, so the button asks first and says which place; publishing, which players get, is a choice of its own.
  const bar = document.getElementById('sync');
  let target;
  const choice = (text, act) => {
    const b = document.createElement('button');
    b.textContent = text;
    b.onclick = () => {
      b.blur();
      act();
    };
    return b;
  };
  // What would be sent: the file this tab loaded, from the place the page's address named or from the server's own.
  const loaded = () =>
    !place
      ? 'the place file this server loaded to'
      : place === target
        ? `the file this tab loaded from place ${place} back to`
        : `the file this tab loaded from place ${place} to another place,`;
  const offer = () =>
    bar.replaceChildren(
      choice('Save to Roblox', () =>
        bar.replaceChildren(
          `Send ${loaded()} Roblox place ${target} as a new version?`,
          choice('Save', () => upload(false)),
          choice('Save and publish', () => upload(true)),
          choice('Cancel', offer),
        ),
      ),
    );
  const upload = (publish) => {
    bar.replaceChildren(publish ? 'Publishing to Roblox...' : 'Saving to Roblox...');
    worker.postMessage({ save: { publish } });
  };
  // A save Roblox refused, and one whose answer never came (it may have been made), are told apart.
  const saved = (told) =>
    bar.replaceChildren(
      told.unknown
        ? 'The save is in doubt: ' + told.error
        : told.error
          ? 'Roblox did not take the place: ' + told.error
          : `Place ${told.placeId} is at version ${told.version} on Roblox, ${told.published ? 'published' : 'saved and not published'}.`,
      choice('OK', offer),
    );
  const sync = () =>
    fetch('sync')
      .then((answer) => answer.json())
      .then((can) => {
        if (can.save) {
          target = can.placeId;
          offer();
          bar.hidden = false;
        }
      })
      .catch(record);
  let raf = 0,
    firstTick = 0;
  // A pad as the browser lists one, its left stick pushed and its A button down or not.
  const standIn = ({ stick, a = false }) => ({
    index: 0,
    id: 'Stand-in (STANDARD GAMEPAD Vendor: 045e Product: 02ea)',
    connected: true,
    mapping: 'standard',
    axes: [0, stick, 0, 0],
    buttons: Array.from({ length: 17 }, (_, i) => ({
      pressed: a && i === 0,
      value: 0,
    })),
  });
  // A paced test runs at the display's rate. It may start a script in the game after a second (or `at` steps), presses keys
  // once this many steps have run, reports at `end`, and fails unless the script's lines say what it `needs`.
  const tests = {
    walk: {
      says: 'POS',
      keys: [
        [0, 'KeyW', true],
        [120, 'KeyW', false],
      ],
      end: 120,
    },
    // Nobody touches anything for ten seconds: what the place costs by itself, for the meter and the profiler.
    idle: { keys: [], end: 600 },
    // Stand still while content arrives; `steps=` in the query says for how long.
    look: { says: 'BARE', keys: [], end: +(query.match(/steps=(\d+)/) || [0, 600])[1] },
    prompt: {
      script: 'prompt.luau',
      says: 'PROMPT',
      keys: [
        [120, 'KeyE', true],
        [135, 'KeyE', false],
      ],
      end: 210,
      needs: 'PROMPT triggered',
    },
    fall: {
      script: 'fall.luau',
      says: 'FALL',
      keys: [
        [480, 'KeyW', true],
        [540, 'KeyW', false],
      ],
      end: 570,
      needs: 'FALL walked',
    },
    // A car's seat takes the player who lands on it, W drives the car away, and a jump lets go (the place must have a car).
    drive: {
      script: 'drive.luau',
      at: 300,
      says: 'DRIVE',
      keys: [
        [420, 'KeyW', true],
        [500, 'KeyW', false],
        [560, 'Space', true],
        [570, 'Space', false],
      ],
      end: 700,
      needs: 'DRIVE left',
    },
    // Space tapped three ways: down and up between two steps, held for one step, held for three. Each is a jump.
    // The car's own power button, clicked where it is drawn (place 348095058 at 960 by 540), starts the engine, and W then drives.
    ignite: {
      script: 'ignite.luau',
      at: 120,
      says: 'IGNITE',
      keys: [
        [540, 'KeyW', true],
        [660, 'KeyW', false],
      ],
      acts: [
        [470, { mouse: [135, 515] }],
        [472, { button: 1, down: true }],
        [476, { button: 1, down: false }],
      ],
      end: 700,
      needs: 'IGNITE moved true',
    },
    // A model file put into a running world (run it with MODEL=<file.rbxm> on a place without a car): its scripts build the car,
    // hand the driver its screen, and the car is started and driven as above.
    insert: {
      script: 'ignite.luau',
      server: 'insert.luau',
      at: 120,
      says: 'IGNITE',
      keys: [
        [560, 'KeyW', true],
        [680, 'KeyW', false],
      ],
      acts: [
        [490, { mouse: [135, 515] }],
        [492, { button: 1, down: true }],
        [496, { button: 1, down: false }],
      ],
      end: 720,
      needs: 'IGNITE moved true',
    },
    // What a car's scripts put on its driver's screen.
    align: {
      script: 'align.luau',
      both: true,
      at: 120,
      says: 'ALIGN',
      keys: [],
      end: 420,
      needs: 'ALIGN client ok true',
    },
    // What a Studio model slides with: two PrismaticConstraints and a CylindricalConstraint, seen from both sides.
    slide: {
      script: 'slide.luau',
      both: true,
      at: 120,
      says: 'SLIDE',
      keys: [],
      end: 420,
      needs: 'SLIDE client ok true',
    },
    // A character standing still, empty-handed and holding a tool, with nobody touching a key: on Roblox it holds its place.
    still: {
      script: 'still.luau',
      both: true,
      at: 120,
      says: 'STILL',
      keys: [],
      end: 2700,
      needs: 'STILL client ok',
    },
    // Roblox's rarer idle, forced, with nobody touching a key: the arms move through it without snapping to rest.
    pose: {
      script: 'pose.luau',
      at: 120,
      says: 'POSE',
      keys: [],
      end: 900,
      needs: 'POSE client ok',
    },
    dash: { script: 'dash.luau', at: 300, says: 'DASH', keys: [], end: 520, needs: 'DASH done' },
    talk: {
      script: 'talk.luau',
      at: 120,
      says: 'TALK',
      keys: [],
      end: 420,
      needs: 'TALK heard hello',
    },
    tap: {
      script: 'jump.luau',
      at: 120,
      says: 'TAP',
      keys: [
        [240, 'Space', true],
        [240, 'Space', false],
        [330, 'Space', true],
        [331, 'Space', false],
        [420, 'Space', true],
        [423, 'Space', false],
      ],
      end: 520,
      needs: 'TAP jumped 3',
    },
    // Space held for three seconds: the character jumps again each time it lands (six times at JumpPower 50, half a second
    // in the air each; the test asks for four).
    hop: {
      script: 'jump.luau',
      at: 120,
      says: 'TAP',
      keys: [
        [240, 'Space', true],
        [420, 'Space', false],
      ],
      end: 520,
      needs: 'TAP jumped 4',
    },
    // Turn the camera with the right button held, then zoom out with the wheel: what the page's listeners send.
    // Play one of Roblox's own sounds in the game; the worklet must have played it.
    // It starts once the place's content has arrived, when the game keeps to the clock: the sound is mixed
    // a game step at a time, so a game that runs late leaves the device waiting.
    // A browser lets a page be heard only after a key or a press of the player's own, so the browser delivers one first.
    sound: {
      script: 'sound.luau',
      at: 360,
      says: 'SOUND',
      keys: [],
      real: [
        [300, 'keyDown', { code: 'KeyC', key: 'c', windowsVirtualKeyCode: 67 }],
        [306, 'keyUp', { code: 'KeyC', key: 'c', windowsVirtualKeyCode: 67 }],
      ],
      end: 560,
      needs: 'SOUND ended',
      hears: true,
    },
    // The same through the browser's own input: a press of the
    // right button, the mouse dragged while the browser holds it for the game, a release, then the wheel.
    // The camera must have turned and backed away. Whether the browser held the mouse is reported (`holds`,
    // `refused`): one without a window refuses.
    pointer: {
      keys: [],
      real: [
        [120, 'mouseMoved', {}],
        [125, 'mousePressed', { button: 'right', buttons: 2, clickCount: 1 }],
        ...Array.from({ length: 24 }, (_, i) => [
          135 + i,
          'mouseMoved',
          { dx: 10 * (i + 1), button: 'right', buttons: 2 },
        ]),
        [180, 'mouseReleased', { button: 'right', clickCount: 1 }],
        [210, 'mouseWheel', { deltaX: 0, deltaY: 400 }],
      ],
      end: 300,
      turns: true,
    },
    // The window changes size while the game runs (run it with `fill`): the canvas and the game's viewport follow.
    resize: {
      script: 'view.luau',
      says: 'VIEW',
      keys: [],
      real: [
        [
          120,
          'Emulation.setDeviceMetricsOverride',
          { width: 1000, height: 600, deviceScaleFactor: 1, mobile: false },
        ],
      ],
      end: 240,
      needs: 'VIEW 1000, 600',
    },
    // The same window on a display with two pixels to each CSS pixel (run it with `fill`): the canvas takes the
    // display's pixels, the game's viewport stays in CSS pixels, and a press in the middle lands on the button drawn there.
    dense: {
      script: 'dense.luau',
      says: 'DENSE',
      keys: [],
      real: [
        [
          120,
          'Emulation.setDeviceMetricsOverride',
          { width: 1000, height: 600, deviceScaleFactor: 2, mobile: false },
        ],
        [200, 'mouseMoved', {}],
        [205, 'mousePressed', { button: 'left', buttons: 1, clickCount: 1 }],
        [210, 'mouseReleased', { button: 'left', clickCount: 1 }],
      ],
      end: 300,
      needs: 'DENSE pressed',
    },
    // The character wears its player's Roblox avatar: the game says what it has on, seen from the front.
    skin: {
      script: 'skin.luau',
      both: true,
      at: 240,
      says: 'SKIN',
      keys: [],
      end: 300,
      needs: 'SKIN client loaded true',
    },
    // Runs probe.luau, a script written for the occasion, in the game and reports its lines that say PROBE.
    // `both` in the query runs it on the server as well, and `end=<n>` lets it run to step n.
    probe: {
      script: 'probe.luau',
      both: query.includes('both'),
      at: 240,
      says: 'PROBE',
      keys: [],
      end: +(query.match(/end=(\d+)/) || [])[1] || 300,
    },
    mouse: {
      keys: [],
      acts: [
        [120, { mouse: [480, 270] }],
        [121, { button: 2, down: true }],
        [150, { motion: [240, 0] }],
        [180, { button: 2, down: false }],
        [210, { wheel: -4 }],
      ],
      end: 300,
    },
    // A tool the server puts in the player's Backpack, equipped with the 1 key through Roblox's own hotbar.
    backpack: {
      script: 'backpack.luau',
      both: true,
      at: 120,
      says: 'BACKPACK',
      keys: [
        [300, 'Digit1', true],
        [305, 'Digit1', false],
      ],
      end: 420,
      needs: 'BACKPACK client equipped CheckTool',
    },
    // A finger drags Roblox's thumbstick, then a pad pushes its stick and presses A: both walk the character. The finger is
    // the browser's own; the pad is a stand-in for the browser's list, since nothing can plug one in.
    touch: {
      script: 'touch.luau',
      at: 120,
      says: 'TOUCH',
      keys: [],
      real: [
        [180, 'touchStart', { x: 0.2, y: 0.7 }],
        [240, 'touchEnd', {}],
        [300, 'touchStart', { x: 0.2, y: 0.7 }],
        ...Array.from({ length: 8 }, (_, i) => [
          304 + i * 2,
          'touchMove',
          { x: 0.2, y: 0.7 - 0.02 * (i + 1) },
        ]),
        [380, 'touchEnd', {}],
      ],
      pads: [
        [440, standIn({ stick: 0 })],
        [450, standIn({ stick: -1 })],
        [520, standIn({ stick: -1, a: true })],
        [526, standIn({ stick: 0 })],
        [580, undefined],
      ],
      end: 640,
      needs: 'TOUCH left Gamepad1',
    },
    // The add-on check's (run it with ADDON=addon-check): its scripts and page do their part, J reaches the game and K,
    // which the add-on keeps, does not.
    addon: {
      says: 'ADDON',
      keys: [
        [200, 'KeyJ', true],
        [205, 'KeyJ', false],
        [220, 'KeyK', true],
        [225, 'KeyK', false],
      ],
      end: 300,
      needs: 'ADDON fired string:key',
    },
  };
  const paced =
    query.includes('paced') &&
    tests[Object.keys(tests).find((name) => query.includes(name)) || 'walk'];
  // Whether the worker steps the game while the page draws the packet before. A test keeps to one after the other, so
  // what it sees and does at a step is done before the next: `overlap=on` in the query has a paced one overlap, for a
  // comparison, and `overlap=off` has play wait.
  const overlap =
    !test && (paced ? options.get('overlap') === 'on' : options.get('overlap') !== 'off');
  const source = paced.script && (await (await fetch(paced.script)).text()),
    said = [];
  // A test may give the server a script of its own.
  const served = paced.server && (await (await fetch(paced.server)).text());
  const press = (code, down) =>
    dispatchEvent(new KeyboardEvent(down ? 'keydown' : 'keyup', { code }));
  // An input event for the browser to deliver: a key, the mouse at the canvas's center (plus `dx` pixels across), or a
  // finger at `x` and `y`, each a part of the canvas.
  // A name with a dot is another of its debugging methods, sent as it is (a new window size).
  const deliver = (type, { dx = 0, ...params }) => {
    const b = canvas.getBoundingClientRect();
    const event = type.includes('.')
      ? { method: type, params }
      : type.startsWith('key')
        ? { method: 'Input.dispatchKeyEvent', params: { type, ...params } }
        : type.startsWith('touch')
          ? {
              method: 'Input.dispatchTouchEvent',
              params: {
                type,
                touchPoints:
                  type === 'touchEnd'
                    ? []
                    : [{ x: b.left + b.width * params.x, y: b.top + b.height * params.y }],
              },
            }
          : {
              method: 'Input.dispatchMouseEvent',
              params: { type, x: b.left + b.width / 2 + dx, y: b.top + b.height / 2, ...params },
            };
    return fetch('/input', { method: 'POST', body: JSON.stringify(event) }).then((answer) => {
      if (!answer.ok) answer.text().then(record);
    });
  };
  const plan = paced
    ? [
        ...(paced.real || []).map(([at, type, params]) => [at, () => deliver(type, params)]),
        ...paced.keys.map(([at, code, down]) => [at, () => press(code, down)]),
        ...(paced.pads || []).map(([at, pad]) => [
          at,
          () =>
            Object.defineProperty(navigator, 'getGamepads', {
              value: () => [pad],
              configurable: true,
            }),
        ]),
        ...(paced.acts || []).map(([at, message]) => [at, () => worker.postMessage(message)]),
      ].sort((a, b) => a[0] - b[0])
    : [];
  // A test's script runs as a LocalScript does, and for a test that says `both` on the server as well.
  if (source)
    plan.unshift([
      paced.at || 60,
      () => {
        if (paced.both || served) worker.postMessage({ script: served || source, server: true });
        worker.postMessage({ script: source, server: false });
      },
    ]);
  // `profile` in the query times the game's steps scope by scope from the first one, or from the step `profile=<n>` names,
  // to the test's last; the outcome carries the times.
  if (paced && query.includes('profile')) {
    plan.push([
      +(query.match(/profile=(\d+)/) || [])[1] || 0,
      () => worker.postMessage({ profile: true }),
    ]);
    plan.sort((a, b) => a[0] - b[0]);
  }
  // Does what a paced test plans for the steps up to `step`: once each, before the batch after it is asked for.
  const act = (step) => {
    while (plan.length && step >= plan[0][0]) plan.shift()[1]();
  };
  const schedule = () => {
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(tick);
  };
  // The game's clock is the wall clock, 60 steps a second: the steps due are asked for when a display tick comes, when a
  // packet lands and when it is drawn, so a frame that takes longer than a tick doesn't wait out the rest of the next one.
  pause = (on) => {
    if (on) release();
    paused = on;
    // Focus back from a frame fires no focus event.
    if (!on && foreground()) window.onfocus();
  };
  const pump = () => {
    if (document.hidden || paused) return;
    const t = performance.now();
    if (prev) debt = Math.min(4, debt + (t - prev) * 0.06);
    prev = t;
    const batch = Math.max(1, ...ask('batch').filter(Number.isInteger));
    if (!outstanding && !stopped && debt >= batch) {
      const advance = Math.floor(debt);
      debt -= advance;
      steps += advance;
      flush();
      outstanding = { steps, advance, asked: t };
      worker.postMessage({ advance, frameMs, check: paced && steps >= paced.end });
    }
  };
  let readPads = pads((message) => worker.postMessage(message));
  const tick = (t) => {
    if (document.hidden) return;
    perf.tick(t);
    if (ready && !paused)
      try {
        readPads(foreground());
      } catch (e) {
        // A page may be denied its gamepads: it plays on without them.
        record(e);
        readPads = () => {};
      }
    pump();
    schedule();
  };
  document.onvisibilitychange = () => {
    release();
    budget();
    perf.pause();
    if (!document.hidden && !test) schedule();
  };
  function pixels() {
    const c = document.createElement('canvas');
    c.width = 96;
    c.height = 54;
    const g = c.getContext('2d');
    g.drawImage(canvas, 0, 0, 96, 54);
    const data = g.getImageData(0, 0, 96, 54).data,
      rgba = new Uint32Array(data.buffer);
    // The mean color of a strip left of the middle and just below it: the ground, in a flat place seen from behind the player.
    const strip = [0, 0, 0];
    let count = 0;
    for (let y = 27; y < 32; y++)
      for (let x = 5; x < 33; x++) {
        count++;
        for (let c = 0; c < 3; c++) strip[c] += data[(y * 96 + x) * 4 + c];
      }
    return {
      colors: new Set(rgba).size,
      hash: rgba.reduce((h, v) => Math.imul(h ^ v, 16777619), 2166136261) >>> 0,
      strip: strip.map((v) => Math.round(v / count)),
    };
  }
  // The canvas as it is now, kept by the server. Taken in the frame's own task: the browser clears a presented WebGPU canvas after.
  const shot = () =>
    query.includes('shot')
      ? new Promise((done) => canvas.toBlob(done, 'image/png')).then((body) =>
          fetch('/shot', { method: 'POST', body }),
        )
      : Promise.resolve();
  const track = { next: 0, cams: [], pointers: [], holds: [] };
  const timing = { sum: [0, 0, 0, 0], max: [0, 0, 0, 0], n: 0, slow: [], series: [] },
    host = [];
  let send = performance.now();
  worker.onmessage = ({ data }) => {
    try {
      if (data.failure) return fail(data.failure);
      if (data.saved) return saved(data.saved);
      if (stopped) return;
      const f = new Uint8Array(data.buffer);
      ask('frame', f);
      // `steps` runs ahead once the next batch is asked for: what follows counts and times this packet by its own trip.
      const trip = outstanding;
      outstanding = null;
      const ended = paced && trip.steps >= paced.end;
      if (overlap && ready && !ended) {
        act(trip.steps);
        pump();
      }
      const t = performance.now();
      // Consume every delta, but avoid queuing old camera views behind a
      // busy GPU. Always present a settling frame before reporting readiness.
      const stage =
        covered(t, !joining.hidden, data.content.pending, f.byteLength) ||
        (!test && !paced && view.backlogged?.());
      const changed = stage ? view.stage(f) : view.frame(f, trip.steps / 60);
      n++;
      const cam = [...view.camera()];
      // Where a frame's time went: the worker's steps, its packet, and the page's draw; the slowest of each, and the bytes.
      const cost = [...(data.ms || [0, 0]), performance.now() - t, f.byteLength];
      const submittedAt = performance.now();
      if (lastSubmitted) frameMs = submittedAt - lastSubmitted;
      lastSubmitted = submittedAt;
      const openedNow = load.submitted(submittedAt, trip.steps, data.content, cost, !stage);
      if (
        !joining.hidden &&
        !stage &&
        playAfter &&
        ready &&
        load.enterPartial(submittedAt, playAfter)
      )
        joining.hidden = true;
      if (!stage) measure?.(submittedAt);
      if (load.status.state === 'partial' || openedNow) ask('progress', load.status);
      if (openedNow && (!joining.hidden || load.status.enteredMs)) opened();
      else if (!joining.hidden) {
        const { requested, completed, failed, cancelled, pending } = load.status;
        const text =
          (pending
            ? completed - failed + ' loaded of ' + requested + ' requested'
            : 'Preparing scene…') +
          (failed ? ' · ' + failed + ' failed' : '') +
          (cancelled ? ' · ' + cancelled + ' cancelled' : '');
        if (partial.hidden && submittedAt - load.status.firstFrameMs >= 15000)
          partial.hidden = false;
        if (progress.textContent !== text) progress.textContent = text;
      }
      if (warning) updateWarning(load.status);
      if (data.files) loadedAt = trip.steps;
      if (trip.asked)
        perf.sample({
          staged: stage,
          at: performance.now(),
          trip: t - trip.asked,
          step: cost[0],
          packet: cost[1],
          draw: cost[2],
          steps: trip.advance,
          bytes: cost[3],
          files: data.files || 0,
        });
      timing.sum = timing.sum.map((v, i) => v + cost[i]);
      timing.max = timing.max.map((v, i) => Math.max(v, cost[i]));
      timing.n++;
      // Each frame's step count and costs, for a report of when the time went (`series` in the query).
      if (query.includes('series') && timing.series.length < 4000)
        timing.series.push([trip.steps, +cost[0].toFixed(1), +cost[1].toFixed(1)]);
      // The slowest packets and what each carried.
      timing.slow.push({ ms: cost[1], bytes: cost[3], n, carried: data.carried });
      timing.slow.sort((a, b) => b.ms - a.ms);
      timing.slow.length = Math.min(timing.slow.length, 6);
      if (data.sound) {
        if (query.includes('series')) {
          heard.at ??= [];
          if (heard.at.length < 60) heard.at.push(+performance.now().toFixed(1));
        }
        heard.frames += data.sound.length / 2;
        for (const sample of data.sound) heard.peak = Math.max(heard.peak, Math.abs(sample));
        if (speaker && audio.state === 'running') {
          heard.sent += data.sound.length / 2;
          speaker.port.postMessage(data.sound, [data.sound.buffer]);
        }
      }
      for (const line of data.host || [])
        if (!line.startsWith('[host] request') || query.includes('requests'))
          if (host.length < 400) host.push(line);
      ask('read', data.logs || [], data.host || []);
      if (n === 1) {
        ready = true;
        budget();
        result.initial = {
          startupToSubmitMs: performance.now() - started,
          changed,
          cam,
          submitMs: performance.now() - t,
          bytes: f.byteLength,
          loadMs: data.load,
          boot: data.boot,
        };
        if (!test) sync();
      }
      if (!test) {
        hold(data.pointer);
        // For a paced test's report: the camera twice a second, and each change in how the game holds and shows the mouse.
        if (paced && trip.steps >= track.next) {
          track.next += 30;
          track.cams.push([trip.steps, ...cam.slice(0, 3).map((v) => +v.toFixed(2))]);
        }
        if (paced && data.pointer !== track.pointers.at(-1)?.[1])
          track.pointers.push([trip.steps, data.pointer]);
        if (paced && holding() !== Boolean(track.holds.at(-1)?.[1]))
          track.holds.push([trip.steps, holding()]);
      }
      if (test) {
        if (n === 1) {
          result.initial.pixels = pixels();
          key('KeyW', true);
          result.trips = [];
        } else result.trips.push([t - send, changed, f.byteLength]);
        if (n === 31) {
          key('KeyW', false);
          result.final = {
            cam,
            pixels: pixels(),
            n,
            steps: trip.steps,
            logs: data.logs,
            scene: view.stats(),
          };
          const kept = shot();
          setTimeout(() => kept.then(() => report({ diagnostics })), 400);
          return;
        }
        requestAnimationFrame(() => {
          outstanding = { steps: trip.steps + 4 };
          send = performance.now();
          worker.postMessage({ advance: 4, check: n === 30 });
        });
      } else {
        if (n === 1) {
          firstTick = performance.now();
          schedule();
          if (paced) result.initial.pixels = pixels();
        }
        act(trip.steps);
        if (paced.says)
          said.push(
            ...data.logs.filter((line) => line.includes(paced.says) || line.includes('Error')),
          );
        if (ended) {
          cancelAnimationFrame(raf);
          const outcome = {
            elapsed: performance.now() - firstTick,
            steps: trip.steps,
            overlap,
            n,
            cam,
            canvas: [canvas.width, canvas.height, innerWidth, innerHeight],
            pixels: pixels(),
            logs: data.logs,
            scene: view.stats(),
            timing: {
              mean: timing.sum.map((v) => v / timing.n),
              max: timing.max,
              slow: timing.slow,
              series: timing.series,
            },
            perf: perf.summary(),
            loadedAt,
            contentLoad: load.status,
            host,
            ...track,
          };
          if (paced.says) outcome.said = said;
          if (data.profile) outcome.profile = data.profile;
          if (paced.needs && !said.some((line) => line.includes(paced.needs)))
            outcome.failure = 'the game never said: ' + paced.needs;
          if (paced.turns) {
            outcome.refused = refused;
            const [first, last] = [track.cams[0], track.cams.at(-1)];
            if (Math.abs(last[1] - first[1]) < 1) outcome.failure = 'the camera never turned';
            else if (Math.hypot(last[1] - first[1], last[3] - first[3]) < 15)
              outcome.failure = 'the camera never backed away';
          }
          played()
            .then((told) => {
              outcome.sound = { mixed: heard, played: told };
              // At least two seconds of it, and every frame the speaker was handed.
              if (
                paced.hears &&
                !(told.peak > 0.01 && heard.sent >= 96000 && told.played === heard.sent)
              )
                outcome.failure = 'the page played no sound, or not all of it';
              return shot();
            })
            .then(() => report(outcome));
          return;
        }
        if (n > 1) pump();
      }
    } catch (e) {
      stopped = true;
      fail(e);
    }
  };
  worker.postMessage({
    query: '?play&' + query.slice(1),
    user,
    place,
    view: gui,
    density: density(),
    touch: navigator.maxTouchPoints > 0,
    foreground: foreground(),
  });
}
