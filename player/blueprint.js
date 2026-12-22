import { blueprintParts, blueprintRows } from './blueprint-model.js';

const LINES = 700,
  FACES = 350,
  FADE = 420,
  RETRY = 1000,
  TRIES = 4,
  SETTLE = 1000,
  GIVE_UP = 30000;
const ease = (value) => 1 - (1 - Math.min(1, Math.max(0, value))) ** 3;

async function relay(url) {
  const response = await fetch('relay', {
    method: 'POST',
    headers: { 'x-relay-url': url, 'x-relay-method': 'GET' },
  });
  if (!response.ok) throw Error('Asset unavailable');
  return response;
}

async function meshBytes(id) {
  const found = await (await relay('https://assetdelivery.roblox.com/v2/assetId/' + id)).json();
  const url = new URL(found.location ?? found.locations?.[0]?.location);
  if (url.protocol !== 'https:' || !/(^|\.)rbxcdn\.com$/.test(url.hostname))
    throw Error('Unexpected asset host');
  return new Uint8Array(await (await relay(url.href)).arrayBuffer());
}

async function model(job) {
  const response = await fetch('/api/turn', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Banana-Workflow': '1' },
    body: JSON.stringify({ action: 'model', job }),
    redirect: 'error',
  });
  if (!response.ok) throw Error('Model unavailable');
  return response.text();
}

export function attach({ view }) {
  const jobs = new Map();
  const leaving = new Set();
  const meshes = new Map();
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  let keys = 0,
    ticking = 0,
    checked = 0;

  const tell = (job, state) =>
    document.dispatchEvent(new CustomEvent('banana-blueprint', { detail: { job, state } }));

  function mesh(id) {
    if (!meshes.has(id))
      meshes.set(
        id,
        meshBytes(id)
          .then((bytes) => [id, view.blueprint_mesh(bytes)])
          .catch(() => {
            meshes.delete(id);
            return [];
          }),
      );
    return meshes.get(id);
  }

  function wake() {
    if (!ticking) ticking = requestAnimationFrame(tick);
  }

  function release(sheet, ms = FADE) {
    if (!sheet) return;
    if (still.matches || !ms) return view.blueprint_remove(sheet.key);
    sheet.gone = { at: performance.now(), ms, from: sheet.opacity };
    leaving.add(sheet);
  }

  function show(sheet, now) {
    const age = still.matches || sheet.whole ? Infinity : now - sheet.at;
    const lines = Math.min(1, age / LINES);
    const faces = ease((age - LINES * 0.6) / FACES);
    sheet.opacity = 1;
    view.blueprint_look(sheet.key, lines, faces, 1);
    return lines === 1 && faces === 1;
  }

  function handedOver(entry, now) {
    const part = view.blueprint_covered(entry.sheet.key);
    if (part > entry.covered) {
      entry.covered = part;
      entry.moved = now;
    }
    return (
      part >= 0.9 ||
      (entry.covered >= 0.5 && now - entry.moved > SETTLE) ||
      now - entry.accepted > GIVE_UP
    );
  }

  function tick(now) {
    ticking = 0;
    let busy = false;
    for (const sheet of leaving) {
      const left = 1 - ease((now - sheet.gone.at) / sheet.gone.ms);
      sheet.opacity = sheet.gone.from * left;
      if (left > 0) {
        view.blueprint_look(sheet.key, 1, 1, sheet.opacity);
        busy = true;
      } else {
        view.blueprint_remove(sheet.key);
        leaving.delete(sheet);
      }
    }
    const check = now - checked > 100;
    if (check) checked = now;
    for (const [job, entry] of jobs) {
      if (entry.sheet && !entry.sheet.done) {
        entry.sheet.done = show(entry.sheet, now);
        busy ||= !entry.sheet.done;
        if (entry.sheet.done) tell(job, 'shown');
      }
      if (!entry.accepted) continue;
      busy = true;
      if (!check || !entry.sheet?.done || !handedOver(entry, now)) continue;
      release(entry.sheet);
      jobs.delete(job);
    }
    if (view.backlogged?.()) busy = true;
    else view.redraw();
    if (busy || leaving.size) wake();
  }

  async function load(job, entry) {
    const { version } = entry;
    const current = () => jobs.get(job) === entry && entry.version === version;
    tell(job, 'drawing');
    try {
      const parts = blueprintParts(await model(job));
      if (!parts.length) throw Error('Nothing to draw');
      const wanted = [...new Set(parts.map(({ file }) => file).filter(Boolean))];
      const files = new Map((await Promise.all(wanted.map(mesh))).filter(({ length }) => length));
      if (!current()) return;
      const key = ++keys;
      view.blueprint_draw(key, blueprintRows(parts, files));
      const before = entry.sheet;
      entry.sheet = { key, at: performance.now(), whole: !!before, opacity: 0 };
      show(entry.sheet, entry.sheet.at);
      if (before) view.blueprint_remove(before.key);
      wake();
    } catch {
      if (!current()) return;
      tell(job, 'failed');
      if (++entry.tries > TRIES) return;
      setTimeout(() => current() && load(job, entry), RETRY * 2 ** entry.tries);
    }
  }

  function handOver(entry, units) {
    view.blueprint_expect(entry.sheet.key);
    const now = performance.now();
    Object.assign(entry, {
      version: undefined,
      units,
      accepted: now,
      covered: 0,
      moved: now,
    });
  }

  let known = [];
  document.addEventListener('banana-work', ({ detail }) => {
    const pending = new Map();
    for (const { job, version } of [...(detail?.drafts ?? []), ...(detail?.reviews ?? [])])
      if (job && version !== undefined) pending.set(job, String(version));
    const units = detail?.units ?? [];
    const fresh = units.filter(({ id }) => !known.includes(id));
    known = units.map(({ id }) => id);
    const live = (job) => {
      const own = fresh.filter((unit) => unit.job === job);
      return (own.length ? own : fresh).map(({ id }) => id);
    };
    for (const [job, version] of pending) {
      let entry = jobs.get(job);
      if (!entry) {
        entry = {};
        jobs.set(job, entry);
      }
      entry.accepted = undefined;
      if (entry.version === version) continue;
      Object.assign(entry, { version, tries: 0 });
      load(job, entry);
    }
    for (const [job, entry] of jobs) {
      if (pending.has(job) || (entry.accepted && entry.units.some((id) => known.includes(id))))
        continue;
      const next = live(job);
      if (next.length && entry.sheet) handOver(entry, next);
      else {
        jobs.delete(job);
        release(entry.sheet, FADE / 2);
      }
      wake();
    }
  });
  return {};
}
