import { spawnSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const suite = fileURLToPath(new URL('../engine/rook/conformance/cases/', import.meta.url));
const digest = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');
const read = (file) => JSON.parse(readFileSync(file, 'utf8'));
const save = (file, data) => writeFileSync(file, `${JSON.stringify(data, null, 2)}\n`);
const requireThat = (condition, message) => {
  if (!condition) throw Error(message);
};

function fixture(root, id) {
  return join(root, 'cases', `${id}.luau`);
}

function trace(root, id) {
  return join(root, 'expected', `${id}.txt`);
}

function run(binary, root, action) {
  const result = spawnSync(binary, ['conformance', '--dir', root, action], {
    encoding: 'utf8',
    maxBuffer: 32 * 1024 * 1024,
  });
  writeFileSync(join(root, `${action}.stdout`), result.stdout ?? '');
  writeFileSync(join(root, `${action}.stderr`), result.stderr ?? '');
  if (result.error) throw result.error;
  requireThat(result.status === 0, `${action} exited ${result.status}; see ${root}`);
  return result.stdout;
}

function stage(root, ids) {
  requireThat(ids.length && new Set(ids).size === ids.length, 'Supply unique case IDs');
  for (const id of ids) requireThat(/^[\w-]+\/[\w-]+$/.test(id), `Invalid case ID ${id}`);
  mkdirSync(root);
  return ids.map((id) => {
    const source = fixture(root, id);
    mkdirSync(dirname(source), { recursive: true });
    cpSync(join(suite, `${id}.luau`), source);
    const client = /^\s*--! client(?:\s|$)/m.test(readFileSync(source, 'utf8'));
    return { id, fixtureSha256: digest(source), context: client ? 'client' : 'server' };
  });
}

function finish(root, cases, provenance) {
  for (const entry of cases) {
    const file = trace(root, entry.id);
    const [version, signals, ...lines] = readFileSync(file, 'utf8').split(/\r?\n/);
    requireThat(
      /^-- studio \d+(\.\d+){3}$/.test(version),
      `Invalid Studio version for ${entry.id}`,
    );
    requireThat(
      /^-- signals: (immediate|deferred)$/.test(signals),
      `Unknown signal mode for ${entry.id}`,
    );
    requireThat(
      lines.some((line) => line.length) && !lines.some((line) => line.startsWith('ERROR ')),
      `Incomplete Studio trace for ${entry.id}`,
    );
    Object.assign(entry, {
      version: version.slice(10),
      signals: signals.slice(12),
      traceSha256: digest(file),
    });
  }
  requireThat(
    new Set(cases.map((entry) => entry.version)).size === 1,
    'Studio build changed during capture',
  );
  save(join(root, 'studio.json'), {
    runtime: 'Roblox Studio',
    ...provenance,
    capturedAt: new Date().toISOString(),
    tolerance:
      'Exact ordered log lines after native trailing-whitespace normalization and fixture rounding',
    cases,
  });
}

function capture(root, binary, window, ids) {
  requireThat(window, 'Supply a scratch window name');
  const cases = stage(root, ids);
  process.env.ROOK_STUDIO = window;
  run(binary, root, 'record');
  finish(root, cases, { window, recorderSha256: digest(binary) });
}

const playFile = 'BananaParityLocal.rbxlx';
const xml = (source) =>
  source.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

function prepare(root, ids) {
  const cases = stage(root, ids);
  requireThat(
    new Set(cases.map((entry) => entry.context)).size === cases.length,
    'Use at most one independent fixture per context in a local playtest',
  );
  const marker = `BANANA_PARITY_${randomUUID()}`;
  const scripts = cases.map(({ id, context }, index) => {
    const fixtureSource = readFileSync(fixture(root, id), 'utf8');
    requireThat(
      !/^\s*--! (?:players\b|at\b|client\s+input\b)/m.test(fixtureSource),
      `Local play does not drive input or multiplayer schedules for ${id}`,
    );
    const client = context === 'client';
    const service = client ? 'ReplicatedFirst' : 'ServerScriptService';
    const kind = client ? 'LocalScript' : 'Script';
    const source = `
local run = game:GetService("RunService")
assert(run:${client ? 'IsClient' : 'IsServer'}())
if run:IsClient() and not game:IsLoaded() then game.Loaded:Wait() end
local probe = Instance.new("BindableEvent")
local immediate = false
probe.Event:Connect(function() immediate = true end)
probe:Fire()
local signals = if immediate then "immediate" else "deferred"
probe:Destroy()
local lines = {}
local function log(...)
    local parts = {}
    for i = 1, select("#", ...) do
        parts[i] = tostring((select(i, ...)))
    end
    table.insert(lines, table.concat(parts, " "))
end
local ok, err = pcall(function()
${fixtureSource}
end)
print("${marker} " .. game:GetService("HttpService"):JSONEncode({
    id = "${id}", context = "${context}", version = version(), signals = signals,
    ok = ok, error = if ok then nil else tostring(err), lines = lines
}))
`;
    return {
      service,
      item: `<Item class="${kind}" referent="P${index}"><Properties><string name="Name">Parity${index}</string><ProtectedString name="Source">${xml(source)}</ProtectedString></Properties></Item>`,
    };
  });
  const services = ['ServerScriptService', 'ReplicatedFirst'].map(
    (service) =>
      `<Item class="${service}" referent="${service}"><Properties><string name="Name">${service}</string></Properties>${scripts
        .filter((script) => script.service === service)
        .map((script) => script.item)
        .join('')}</Item>`,
  );
  const file = join(root, playFile);
  writeFileSync(
    file,
    `<roblox version="4"><Item class="Lighting" referent="L"><Properties><token name="Technology">1</token></Properties></Item>${services.join('')}</roblox>`,
  );
  save(join(root, 'play.json'), { marker, cases, placeSha256: digest(file) });
  console.log(file);
}

function ingest(root, logfile) {
  requireThat(logfile, 'Supply the Studio playtest log file');
  const { marker, cases, placeSha256 } = read(join(root, 'play.json'));
  requireThat(digest(join(root, playFile)) === placeSha256, 'Changed scratch place');
  const records = readFileSync(logfile, 'utf8')
    .split(/\r?\n/)
    .filter((line) => line.includes(`[FLog::CreatorOutput] ${marker} `));
  const rows = records.map((line) => JSON.parse(line.split(`${marker} `)[1]));
  requireThat(rows.length === cases.length, 'Expected one Studio observation per case');
  for (const entry of cases) {
    const matches = rows.filter((row) => row.id === entry.id && row.context === entry.context);
    requireThat(
      matches.length === 1 && matches[0].ok === true,
      `Missing or failed Studio case ${entry.id}`,
    );
    requireThat(
      digest(fixture(root, entry.id)) === entry.fixtureSha256,
      `Changed fixture ${entry.id}`,
    );
    const row = matches[0];
    requireThat(
      /^\d+(\.\d+){3}$/.test(row.version) &&
        /^(immediate|deferred)$/.test(row.signals) &&
        Array.isArray(row.lines) &&
        row.lines.every((line) => typeof line === 'string'),
      `Invalid Studio trace for ${entry.id}`,
    );
    const output = trace(root, entry.id);
    mkdirSync(dirname(output), { recursive: true });
    writeFileSync(
      output,
      `-- studio ${row.version}\n-- signals: ${row.signals}\n${row.lines.join('\n')}\n`,
    );
  }
  writeFileSync(join(root, 'studio.raw.log'), `${records.join('\n')}\n`, { flag: 'wx' });
  finish(root, cases, {
    method: 'local Studio playtest',
    placeSha256,
    studioLogSha256: digest(join(root, 'studio.raw.log')),
  });
}

function validate(root) {
  const manifest = read(join(root, 'studio.json'));
  requireThat(
    manifest.runtime === 'Roblox Studio' && manifest.cases.length > 0,
    'Missing Studio capture',
  );
  if (manifest.method === 'local Studio playtest') {
    requireThat(
      digest(join(root, 'studio.raw.log')) === manifest.studioLogSha256 &&
        digest(join(root, playFile)) === manifest.placeSha256,
      'Changed Studio log or scratch place',
    );
  }
  for (const entry of manifest.cases) {
    requireThat(
      digest(fixture(root, entry.id)) === entry.fixtureSha256,
      `Changed fixture ${entry.id}`,
    );
    requireThat(
      digest(trace(root, entry.id)) === entry.traceSha256,
      `Changed Studio trace ${entry.id}`,
    );
  }
  return manifest;
}

function compare(root, binary, repeat) {
  const studio = validate(root);
  const replay = validate(repeat);
  requireThat(
    studio.method === replay.method &&
      studio.placeSha256 === replay.placeSha256 &&
      JSON.stringify(studio.cases) === JSON.stringify(replay.cases),
    'Studio reload differs; compare both capture manifests and traces',
  );
  const banana = join(root, 'banana');
  mkdirSync(banana);
  cpSync(join(root, 'cases'), join(banana, 'cases'), { recursive: true });
  cpSync(join(root, 'expected'), join(banana, 'expected'), { recursive: true });
  save(join(banana, 'banana.json'), {
    runtime: 'Banana / Rook',
    executableSha256: digest(binary),
    studioManifestSha256: digest(join(root, 'studio.json')),
    repeatManifestSha256: digest(join(repeat, 'studio.json')),
  });
  const output = run(binary, banana, 'run');
  requireThat(
    output.includes(`${studio.cases.length} passed, 0 failed, 0 without expectations`),
    'Banana did not compare every case; see run.stdout',
  );
  console.log(output.trim());
}

try {
  const [action, directory, executable, argument, ...ids] = process.argv.slice(2);
  requireThat(directory && executable, 'Supply a command, output directory and arguments');
  const root = resolve(directory);
  switch (action) {
    case 'capture':
      capture(root, resolve(executable), argument, ids);
      break;
    case 'prepare':
      prepare(root, process.argv.slice(4));
      break;
    case 'ingest':
      ingest(root, resolve(executable));
      break;
    case 'compare':
      requireThat(
        argument && resolve(argument) !== root,
        'Supply a separate Studio reload capture',
      );
      compare(root, resolve(executable), resolve(argument));
      break;
    default:
      throw Error('Expected capture, prepare, ingest or compare');
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
