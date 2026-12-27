const now = () => performance.now();
// The first message starts the run: the page's query string and, to play, the view's size in CSS pixels and the
// display's pixels to each of them.
self.onmessage = async ({ data: { query, user, place, view, density, touch, foreground } }) => {
  const r = {};
  try {
    // What an add-on brings the game (addon.mjs): the names of its events, and its scripts' sources, fetched meanwhile.
    const text = (name) =>
      fetch(name).then((answer) => {
        if (!answer.ok)
          throw Error("the add-on's " + name + ' could not be loaded: HTTP ' + answer.status);
        return answer.text();
      });
    const addonReady = fetch('addon')
      .then((answer) => answer.json())
      .then(async ({ events = [], server = [], client = [] }) => ({
        events: new Set(events),
        server: await Promise.all(server.map(text)),
        client: await Promise.all(client.map(text)),
      }));
    // Only a played place waits for it; elsewhere a failure to load it is no one's.
    addonReady.catch(() => {});
    const start = now();
    const options = new URLSearchParams(query);
    const live = query.includes('play') && !query.includes('oracle');
    const local = new Map();
    importScripts('pack-client.js');
    const indexed = (async () => {
      const response = await fetch('packages/index');
      if (!response.ok) throw Error('Package index unavailable: HTTP ' + response.status);
      const entries = await response.json();
      if (!Array.isArray(entries)) throw Error('Invalid package index');
      for (const entry of entries) {
        if (!Array.isArray(entry) || entry.length !== 2) throw Error('Invalid package entry');
        const [path, size] = entry;
        if (
          typeof path !== 'string' ||
          path.split('/').some((part) => !part || part === '.' || part === '..') ||
          !Number.isSafeInteger(size) ||
          size < 0
        )
          throw Error('Invalid package path or size');
      }
      if (live && options.get('prefetch') !== 'off') {
        RookPacks.prefetch(entries, local, globalThis.fetch.bind(globalThis)).catch(() => {});
        setTimeout(() => local.clear(), 30000);
      }
      return entries;
    })();
    indexed.catch(() => {});
    importScripts('browser.js');
    const bytes = await (await fetch('browser.wasm')).arrayBuffer();
    const t = now();
    const mod = await WebAssembly.compile(bytes);
    const t2 = now();
    // What the host prints (each web request it makes, each thread it's refused), for the page's report.
    const said = [];
    // Files read from the server since the last packet: Roblox's packages here, and each request the host makes.
    let fetched = 0;
    const M = await Rook({
      print: (line) => said.push(line),
      printErr: (line) => said.push(line),
      instantiateWasm(imports, done) {
        const inst = new WebAssembly.Instance(mod, imports);
        done(inst, mod);
        return inst.exports;
      },
    });
    // Separate workers share immutable compiled code, never game state.
    const workers = options.get('workers') ?? (live && M._begin_load_frame ? 'auto' : 'off');
    if (workers === 'auto' && M._decode_asset && typeof Worker === 'function') {
      try {
        importScripts('decode-pool.js');
        M.decodePool = new DecodePool(mod, { focused: foreground });
      } catch {
        /* Keep the serial path if nested workers are unavailable. */
      }
    }
    // `trace=4` in the query shows Rook's messages down to debug (why a file didn't load); warnings and up without it.
    const level = (query.match(/trace=(\d)/) || [])[1];
    if (level) M._trace(+level);
    r.start = {
      jsAndFetch: t - start,
      compile: t2 - t,
      instantiateAndMain: now() - t2,
      total: now() - start,
    };
    r.transfer = performance
      .getEntriesByType('resource')
      .map((e) => [e.name.split('/').pop(), e.encodedBodySize, e.decodedBodySize]);
    // Roblox's client packages as the server lists them, where the host looks for them.
    // Count first reads even when speculation finished before the request.
    const root = M.UTF8ToString(M._packages() >>> 0),
      dirs = new Set();
    const entries = await indexed;
    for (const [path, size] of entries) {
      const at = root + '/' + path,
        cut = at.lastIndexOf('/'),
        dir = at.slice(0, cut);
      if (!dirs.has(dir)) {
        dirs.add(dir);
        M.FS.mkdirTree(dir);
      }
      const node = M.FS.createFile(dir, at.slice(cut + 1), {}, true, false);
      let bytes;
      Object.defineProperty(node, 'contents', {
        get() {
          if (!bytes) {
            bytes = local.get(path);
            if (bytes) {
              local.delete(path);
              r.prefetched = (r.prefetched || 0) + 1;
            } else {
              const xhr = new XMLHttpRequest();
              xhr.open(
                'GET',
                'packages/' + path.split('/').map(encodeURIComponent).join('/'),
                false,
              );
              xhr.responseType = 'arraybuffer';
              xhr.send();
              if (xhr.status !== 200) throw new M.FS.ErrnoError(29);
              bytes = new Uint8Array(xhr.response);
            }
            fetched++;
            r.packageReads = (r.packageReads || 0) + 1;
            r.packageBytes = (r.packageBytes || 0) + bytes.length;
          }
          return bytes;
        },
        set(value) {
          bytes = value;
        },
      });
      node.usedBytes = size;
    }
    r.packageFiles = dirs.size && M.FS.readdir(root).length - 2;
    // The place: the server's own file, or the one Roblox has under the id the page named, which the server
    // pulls with its key (sync.mjs).
    if (place && !/^\d+$/.test(place)) throw Error('not a Roblox place id: ' + place);
    const got = await fetch(place ? 'sync/place?id=' + place : 'world');
    if (!got.ok) {
      const body = await got.json().catch(() => null);
      const message =
        typeof body?.error === 'string' && body.error ? body.error : 'HTTP ' + got.status;
      throw Error(
        (place ? 'Roblox place ' + place : 'the place') + ' could not be loaded: ' + message,
      );
    }
    const worldBytes = got.arrayBuffer();
    let packs;
    const version = got.headers.get('x-world-pack');
    if (version && !place && !user && query.includes('play')) {
      try {
        packs = RookPacks.client(version, globalThis.fetch.bind(globalThis));
        globalThis.fetch = packs.fetch;
      } catch {
        /* Optional cache unavailable. Direct relay remains authoritative. */
      }
    }
    // Race the optional index against reading the world. Resolve the bounded
    // index request before synchronous WASM startup can starve its callbacks.
    const [buffer] = await Promise.all([worldBytes, packs?.loaded]);
    const world = new Uint8Array(buffer);
    if (M.decodePool && options.get('prepare') === 'on') {
      const started = now();
      try {
        await M.decodePool.prepare(RookPacks.inputs(local, packs));
      } catch {
        // The normal verified pack/relay path still owns every request.
        if (packs) packs.stats.failures++;
      }
      r.prepareMs = now() - started;
    }
    // Roblox's own camera, controls and GUI scripts, unless the query says `nocore`.
    const core = query.includes('play') && !query.includes('nocore');
    M._core_scripts(+core);
    // Bytes for the next call go in the room the host reserves for them.
    // Raw Wasm i32 pointers above 2 GiB need unsigned offsets in JS.
    // Reserve first: it can grow the memory, which replaces HEAPU8.
    const give = (text) => {
      const bytes = new TextEncoder().encode(text),
        at = M._reserve(bytes.length) >>> 0;
      M.HEAPU8.set(bytes, at);
    };
    // `oracle`: the place stands still, as it does on Roblox when a Luau task's script runs in it, and the probe the
    // server names is run there (oracle.mjs). A probe is a chunk that returns a list of strings without waiting.
    // Here each is printed, one print a line: what was printed is the report.
    if (query.includes('oracle')) {
      const probe = await fetch('probe');
      if (!probe.ok)
        throw Error('the server names no probe: it is started with PROBE set to a Luau file');
      const at = M._reserve(world.length) >>> 0;
      M.HEAPU8.set(world, at);
      if (!M._still()) throw Error('the place did not load');
      give(
        'local lines = (function()\n' +
          (await probe.text()) +
          '\nend)()\nfor _, line in lines do print(line) end',
      );
      const began = now(),
        entries = M.UTF8ToString(M._ask() >>> 0)
          .split('\x1e')
          .filter(Boolean);
      const of = (kind) =>
        entries.filter((entry) => entry[0] === kind).map((entry) => entry.slice(1));
      postMessage({
        ...r,
        oracle: { ms: now() - began, lines: of('0'), warnings: of('2'), errors: of('3') },
      });
      return;
    }
    // Who plays: the Roblox user the page named, by name or by id, whose avatar the character wears.
    // Roblox says who that is, through the page's server as every request goes. Without one it's Roblox's own account, user 1.
    if (user) {
      if (!/^\w{3,20}$|^\d+$/.test(user)) throw Error('not a Roblox user name or id: ' + user);
      const ask = async (method, url, body) => {
        const answer = await fetch('relay', {
          method: 'POST',
          headers: {
            'x-relay-method': method,
            'x-relay-url': url,
            ...(body && { 'x-relay-h-content-type': 'application/json' }),
          },
          body,
        });
        if (!answer.headers.get('x-relay'))
          throw Error(
            'Roblox could not be asked who ' +
              user +
              ' is: ' +
              (answer.headers.get('x-relay-error') || 'the relay answered ' + answer.status),
          );
        return answer.ok ? answer.json() : null;
      };
      const found = /^\d+$/.test(user)
        ? await ask('GET', 'https://users.roblox.com/v1/users/' + user)
        : (
            await ask(
              'POST',
              'https://users.roblox.com/v1/usernames/users',
              JSON.stringify({ usernames: [user], excludeBannedUsers: false }),
            )
          )?.data?.[0];
      if (!found?.id) throw Error('Roblox knows no user ' + user);
      give(found.name);
      M._player(found.id);
      r.player = [found.name, found.id];
    }
    const ptr = M._reserve(world.length) >>> 0;
    M.HEAPU8.set(world, ptr);
    // `bootprofile` in the query times the start scope by scope, from the load to the first frame's packet, in a build
    // that has the recorder: it goes with that packet.
    let booting = query.includes('bootprofile') && !!M._profile;
    if (booting) M._profile(1);
    const t3 = now();
    if (touch) M._touch_screen();
    r.scripts = M._load();
    // A paced test repeats its steps exactly, unless its query says `realtime`.
    if (live && (!query.includes('paced') || query.includes('realtime'))) M._real_time?.();
    r.loadJoin = now() - t3;
    const logs = () =>
      M.UTF8ToString(M._logs() >>> 0)
        .trim()
        .split('\n')
        .filter(Boolean);
    const pos = () => {
      M._position();
      return logs();
    };
    const run = (n) => {
      for (let i = 0; i < n; i++) M._step();
    };
    const key = (code, down) => {
      give(code);
      M._key(+down);
    };
    const script = (source, server) => {
      give(source);
      const failure = M.UTF8ToString(M._script(+server) >>> 0);
      if (failure) throw Error(failure);
    };
    // The first packet is the whole scene; each one after is what changed since.
    const packet = () => {
      const len = M._snapshot(),
        p = M._ptr() >>> 0;
      return M.HEAPU8.slice(p, p + len).buffer;
    };
    if (query.includes('play')) {
      if (!M._load_stat)
        throw Error(
          'Simulation build lacks content progress. Rebuild with web/build.sh and reload.',
        );
      const content = () => ({
        requested: M._load_stat(0),
        pending: M._load_stat(1),
        failed: M._load_stat(2),
        resolveMs: M._load_stat(3) / 1000,
        decodeMs: M._load_stat(4) / 1000,
        cancelled: M._load_stat(5),
        ioMs: M.relayIO || 0,
        pool: M.decodePool?.stats(),
        packs: packs?.stats,
        prefetched: r.prefetched || 0,
        prepareMs: r.prepareMs || 0,
      });
      const addon = await addonReady;
      for (const source of addon.server) script(source, true);
      if (view) M._viewport(...view);
      // The display's pixels to each of the view's, for small text; a game built before it had none.
      if (density) M._density?.(density);
      // Without Roblox's scripts, the lab's own: WASD and a camera that follows from behind.
      if (!core) M._controls();
      // With them, Roblox's own interface is hidden unless the query says `chrome`.
      else if (!query.includes('chrome')) script(await (await fetch('bare.luau')).text(), false);
      for (const source of addon.client) script(source, false);
      // One of the add-on's events in ServerStorage, fired with the page's values: an event it names, and values written
      // into the script as numbers, true or false, and text as its bytes escaped, so no value is ever Luau of its own.
      // One refused is told with the host's lines.
      const literal = (value) =>
        typeof value === 'boolean' || (typeof value === 'number' && Number.isFinite(value))
          ? String(value)
          : typeof value === 'string' && value.length <= 1000
            ? '"' +
              Array.from(
                new TextEncoder().encode(value),
                (byte) => '\\' + String(byte).padStart(3, '0'),
              ).join('') +
              '"'
            : undefined;
      const fire = ({ event, args }) => {
        const values = Array.isArray(args) && args.length <= 8 ? args.map(literal) : [undefined];
        if (!addon.events.has(event)) {
          said.push(
            '[addon] refused ' + String(event).slice(0, 40) + ': not an event the add-on names',
          );
          return;
        }
        if (values.includes(undefined)) {
          said.push(
            '[addon] refused ' +
              event +
              ': up to 8 values, each a number, true or false, or a text of up to 1000 characters',
          );
          return;
        }
        script(
          `local event = game:GetService("ServerStorage"):FindFirstChild("${event}")\nif event and event:IsA("BindableEvent") then event:Fire(${values.join(', ')}) else warn("the add-on's event ${event} is not in ServerStorage") end`,
          true,
        );
      };
      // What the game said while it started goes with the first frame.
      // One allowance covers the entire advance, including catch-up steps
      // and the scene snapshot. Zero reproduces per-poll scheduling.
      const budget = options.get('budget') === 'off' ? 0 : 3000;
      M._begin_load_frame?.(budget);
      const initialStep = now();
      run(3);
      const initialStepMs = now() - initialStep,
        early = logs();
      // What the player hears over the steps just run: 800 frames a step at 48 kHz, left and right interleaved.
      // Nothing is sent for silence.
      const hear = (steps) => {
        const n = steps * 800;
        if (!M._hear(48000, n)) return;
        return new Float32Array(M.HEAPU8.buffer, M._heard() >>> 0, n * 2).slice();
      };
      // Where the steps' time went, scope by scope, since the page asked for it (`profile` in its query): a build without
      // the recorder has nothing to say. Lines of depth, calls, microseconds and name, a parent before its callees.
      let profiling = false;
      const profile = () => {
        profiling = false;
        M._profile(0);
        return M.UTF8ToString(M._profile_text() >>> 0);
      };
      const send = (check, stepMs = 0, sound, before = []) => {
        const a = now();
        const buffer = packet();
        const files = fetched + said.filter((line) => line.startsWith('[host] request')).length;
        fetched = 0;
        const boot = booting ? profile() : undefined;
        booting = false;
        postMessage(
          {
            buffer,
            sound,
            files,
            logs: [...before, ...(check ? pos() : logs())],
            host: said.splice(0),
            ms: [stepMs, now() - a],
            content: content(),
            carried: M.UTF8ToString(M._carried_text() >>> 0),
            pointer: M._pointer(),
            load: r.loadJoin,
            boot,
            profile: check && profiling ? profile() : undefined,
          },
          sound ? [buffer, sound.buffer] : [buffer],
        );
      };
      // A key that goes down and comes up between two steps stays down through the next one. Roblox's control scripts read
      // the keys once a frame, so a tap shorter than a frame (a long one, while the game runs late) would never be seen: a
      // jump lost. `fresh` holds the keys pressed since the last step and `late` the releases kept back for them.
      const fresh = new Set(),
        late = new Set();
      const press = (code, down) => {
        if (!down) {
          if (fresh.has(code)) late.add(code);
          else key(code, 0);
          return;
        }
        // Pressed again before the step: the release kept back never happened.
        if (!late.delete(code)) {
          fresh.add(code);
          key(code, 1);
        }
      };
      const stepped = () => {
        fresh.clear();
        for (const code of late) key(code, 0);
        late.clear();
      };
      self.onmessage = ({ data: d }) => {
        try {
          if ('key' in d) press(d.key, d.down);
          else if ('mouse' in d) M._mouse_move(...d.mouse);
          else if ('motion' in d) M._mouse_motion(...d.motion);
          else if ('cancel' in d) M._mouse_cancel(d.cancel);
          else if ('button' in d) M._mouse_button(d.button, +d.down);
          else if ('wheel' in d) M._wheel(d.wheel);
          else if ('touch' in d) M._touch(d.touch, d.state, ...d.at);
          else if ('pad' in d) M._pad(d.pad, ...d.usb);
          else if ('padState' in d) M._pad_state(d.padState, ...d.state);
          else if ('padLeft' in d) M._pad_left(d.padLeft);
          else if ('foreground' in d) M.decodePool?.focus(d.foreground);
          else if ('focus' in d) M._focus(+d.focus);
          else if ('view' in d) {
            M._viewport(...d.view);
            if (d.density) M._density?.(d.density);
          } else if ('profile' in d) {
            if (M._profile) {
              M._profile(1);
              profiling = true;
            }
          } else if ('script' in d) script(d.script, d.server);
          else if ('fire' in d) fire(d.fire);
          // The place file this tab loaded goes back to Roblox as a new version, through the server (sync.mjs);
          // the page hears how it went.
          else if ('save' in d)
            fetch('sync/save' + (d.save.publish ? '?publish=1' : ''), {
              method: 'POST',
              body: world,
            })
              // `unknown`: the save may have been made all the same, as when the server's answer never came.
              .then(
                async (answer) => {
                  const told = await answer.json();
                  return answer.ok
                    ? told
                    : { error: told.error || 'HTTP ' + answer.status, unknown: told.unknown };
                },
                (e) => ({
                  error:
                    "This page's server did not answer (" +
                    e +
                    '). The place may or may not have its new version: look at its versions on Roblox before saving again.',
                  unknown: true,
                }),
              )
              .then((saved) => postMessage({ saved }));
          else {
            if (d.frameMs) M.decodePool?.frame(d.frameMs);
            M._begin_load_frame?.(budget);
            const a = now();
            run(1);
            stepped();
            run(d.advance - 1);
            const sound = hear(d.advance);
            send(d.check, now() - a, sound);
          }
        } catch (e) {
          postMessage({ failure: String(e) });
        }
      };
      send(false, initialStepMs, undefined, early);
      return;
    }
    let total = 0,
      max = 0;
    for (let i = 0; i < 600; i++) {
      const a = now();
      M._step();
      const dt = now() - a;
      total += dt;
      max = Math.max(max, dt);
    }
    r.frames = { n: 600, mean: total / 600, max, heap: M.HEAPU8.byteLength };
    const log = logs();
    r.logCount = log.length;
    r.errors = log.filter((x) => x.includes('Error')).length;
    r.before = pos();
    key('KeyW', 1);
    run(120);
    key('KeyW', 0);
    run(30);
    r.bare = pos();
    if (query.includes('controls')) {
      M._controls();
      key('KeyW', 1);
      run(120);
      key('KeyW', 0);
      run(30);
      r.walk = pos();
      key('Space', 1);
      run(12);
      key('Space', 0);
      r.jump = pos();
      run(90);
      r.land = pos();
    }
    if (query.includes('bridge')) {
      const n = M._snapshot(),
        p = M._ptr() >>> 0;
      const ack = (msg, xfer = []) =>
        new Promise((resolve) => {
          self.onmessage = ({ data }) => resolve(data);
          postMessage(msg, xfer);
        });
      const shared = new Uint8Array(new SharedArrayBuffer(n));
      await ack({ share: shared.buffer });
      r.bridge = [];
      for (const size of [56, 644, n])
        for (const transfer of [true, false]) {
          const src = M.HEAPU8.subarray(p, p + size);
          const start = now();
          for (let i = 0; i < 300; i++) {
            let result;
            if (transfer) {
              const buffer = src.slice().buffer;
              result = await ack({ test: size, buffer }, [buffer]);
            } else {
              shared.set(src);
              result = await ack({ test: size });
            }
            if (result !== src[size - 1]) throw Error('bridge mismatch');
          }
          r.bridge.push({ size, transfer, meanRoundTripMs: (now() - start) / 300 });
        }
    }
    if (query.includes('scene')) {
      const begin = now();
      const first = packet();
      r.firstMs = now() - begin;
      r.bytes = first.byteLength;
      r.stats = M.UTF8ToString(M._stats() >>> 0);
      for (const code of ['KeyS', 'KeyW']) {
        let sum = 0,
          worst = 0,
          bytes = 0,
          peak = 0;
        key(code, 1);
        for (let i = 0; i < 120; i++) {
          run(1);
          const a = now();
          const b = packet();
          const dt = now() - a;
          sum += dt;
          worst = Math.max(dt, worst);
          bytes += b.byteLength;
          peak = Math.max(peak, b.byteLength);
        }
        key(code, 0);
        r['walk' + code] = { mean: sum / 120, worst, avgBytes: bytes / 120, peak };
      }
      r.heapScene = M.HEAPU8.byteLength;
    }
    if (query.includes('assets')) {
      r.assets = M.UTF8ToString(M._assets() >>> 0);
      r.job = [M._job(1)];
      run(60);
      r.job.push(M._job(0), M._job(2));
      logs();
      r.stress = [];
      for (const op of [0, 1, 2]) {
        const t = now();
        M._stress(op);
        r.stress.push([now() - t, logs().slice(-2)]);
      }
    }
    postMessage(r);
  } catch (e) {
    postMessage({ ...r, failure: String(e), stack: e.stack });
  }
};
