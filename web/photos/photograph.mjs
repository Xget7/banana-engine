import { spawn } from 'node:child_process';
import { mkdir, mkdtemp, realpath, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const usual = [{ t: 1 }, { t: 2 }, { t: 3 }, { t: 4 }];
const kept =
  /^(?:PATH|HOME|TMPDIR|LANG|ROBLOX_PACKAGES|SIM|DRAW|RELAY_CACHE|RELAY_REPLAY|ROBLOX_OPEN_CLOUD_API_KEY|CHROME|CHROME_SANDBOX|LD_LIBRARY_PATH|(?:VK|XDG)_\w+)$/;

export const allowed = (env) =>
  Object.fromEntries(Object.entries(env).filter(([name]) => kept.test(name)));

const vector = (value) =>
  Array.isArray(value) && value.length === 3 && value.every((n) => Number.isFinite(n));
const within = (value, low, high) => Number.isFinite(value) && value >= low && value <= high;

function planned(shots) {
  if (!Array.isArray(shots) || shots.length < 1 || shots.length > 4)
    throw TypeError('A set has one to four shots');
  let last = 0;
  return shots.map(({ t, camera }) => {
    if (!within(t, last, 30)) throw TypeError('Shot times rise from 0 to 30 seconds');
    last = t;
    if (!camera) return { t };
    const { position, lookAt, fov } = camera;
    if (!vector(position) || !vector(lookAt) || (fov !== undefined && !within(fov, 1, 120)))
      throw TypeError('A camera has a position, a lookAt point and an fov from 1 to 120');
    return { t, camera: { position, lookAt, fov } };
  });
}

async function source(path, kinds) {
  if (typeof path !== 'string' || !kinds.test(path))
    throw TypeError('Not a file this can photograph: ' + path);
  return realpath(resolve(path));
}

function signalled(group, name) {
  try {
    process.kill(-group, name);
    return true;
  } catch {
    return false;
  }
}

async function cleared(group) {
  signalled(group, 'SIGTERM');
  for (const end = Date.now() + 3000; signalled(group, 0); await wait(25))
    if (Date.now() > end) signalled(group, 'SIGKILL');
}

function taken(booth, order, stop) {
  const photos = [];
  let said = '';
  booth.stderr.setEncoding('utf8').on('data', (text) => {
    said = (said + text).slice(-2000);
  });
  return new Promise((done, failed) => {
    stop.addEventListener('abort', () => failed(stop.reason), { once: true });
    booth.once('error', failed);
    booth.once('exit', () => failed(Error('The photos stopped early. ' + said.trim())));
    booth.on('message', ({ photo, failure, done: finished }) => {
      if (photo)
        photos.push({ png: Buffer.from(photo.png), width: 640, height: 360, at: photo.at });
      if (failure) failed(Error(failure));
      if (finished) done(photos);
    });
    booth.send(order, (error) => error && failed(error));
  });
}

export async function photograph({ place, model, shots = usual, signal, deadline = 90_000 }) {
  signal?.throwIfAborted();
  const order = {
    shots: planned(shots),
    place: await source(place, /\.rbxlx?$/i),
    model: model && (await source(model, /\.rbxmx?$/i)),
  };
  const late = new AbortController();
  const timer = setTimeout(
    () => late.abort(Error(`No photos after ${deadline / 1000} seconds`)),
    deadline,
  );
  const stop = AbortSignal.any([late.signal, ...(signal ? [signal] : [])]);
  const folder = await mkdtemp(join(await realpath(tmpdir()), 'banana-photos-'));
  let booth;
  try {
    stop.throwIfAborted();
    const script = fileURLToPath(new URL('booth.mjs', import.meta.url));
    booth = spawn(process.execPath, [script, folder], {
      detached: true,
      stdio: ['ignore', 'ignore', 'pipe', 'ipc'],
      serialization: 'advanced',
      env: allowed(process.env),
    });
    return await taken(booth, order, stop);
  } finally {
    clearTimeout(timer);
    if (booth?.pid) await cleared(booth.pid);
    await rm(folder, { recursive: true, force: true, maxRetries: 5 });
  }
}

if (import.meta.main) {
  const { positionals, values } = parseArgs({
    allowPositionals: true,
    options: {
      model: { type: 'string' },
      shots: { type: 'string' },
      out: { type: 'string', default: '.' },
      deadline: { type: 'string', default: '90000' },
    },
  });
  const cancel = new AbortController();
  for (const name of ['SIGINT', 'SIGTERM'])
    process.once(name, () => cancel.abort(Error('Stopped by ' + name)));
  try {
    const photos = await photograph({
      place: positionals[0],
      model: values.model,
      shots: values.shots && JSON.parse(values.shots),
      deadline: Number(values.deadline),
      signal: cancel.signal,
    });
    await mkdir(values.out, { recursive: true });
    for (const [i, { png, at, width, height }] of photos.entries()) {
      const file = resolve(values.out, `photo-${i + 1}.png`);
      await writeFile(file, png);
      console.log(`${file} ${width}x${height} at ${at.toFixed(2)} s`);
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
