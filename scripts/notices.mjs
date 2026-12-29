import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const output = 'THIRD_PARTY_NOTICES.txt';
const simulation = 'engine,platform,scene,content,render,types,audio,dom';
const builds = [
  ['web/host', 'wasm32-unknown-emscripten', ['--features', simulation]],
  ['web/draw', 'wasm32-unknown-unknown', []],
  ['player/model-inspect', null, []],
];
const locks = [...builds.map(([folder]) => `${folder}/Cargo.lock`), 'package-lock.json'];
const bundled = ['motion', 'react', 'react-dom'];
const upstream = [
  [/^bcdec_rs /, 'bcdec_rs.txt'],
  [/^mlua-sys /, 'mlua.txt'],
  [/^rbx_/, 'rbx-dom.txt'],
  [/^symphonia/, 'mpl-2.0.txt'],
  [/^xml-rs /, 'xml-rs.txt'],
];
const isText = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;
const isCode = /\.(rs|c|h|cpp|js|mjs|ts|json|toml|py)$/i;

function texts(folder, depth = 0) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory() && depth < 4 && !/^(target|node_modules|tests?)$/.test(entry.name))
      return texts(path, depth + 1);
    return entry.isFile() && isText.test(entry.name) && !isCode.test(entry.name) ? [path] : [];
  });
}

function crates([folder, target, options]) {
  const manifest = join(root, folder, 'Cargo.toml');
  const platform = target ? ['--filter-platform', target] : [];
  const { packages, resolve: graph } = JSON.parse(
    execFileSync(
      'cargo',
      [
        'metadata',
        '--format-version=1',
        '--locked',
        '--offline',
        '--manifest-path',
        manifest,
      ].concat(platform, options),
      { cwd: root, encoding: 'utf8', maxBuffer: 2 ** 28 },
    ),
  );
  const nodes = new Map(graph.nodes.map((node) => [node.id, node]));
  const sources = new Set(packages.filter(({ name }) => name.endsWith('-src')).map(({ id }) => id));
  const shipped = new Set();
  const visit = (id) => {
    if (shipped.has(id)) return;
    shipped.add(id);
    for (const { pkg, dep_kinds } of nodes.get(id).deps)
      if (sources.has(pkg) || dep_kinds.some(({ kind }) => kind === null)) visit(pkg);
  };
  visit(graph.root);
  return packages
    .filter(({ id, source }) => shipped.has(id) && source)
    .map(({ name, version, license, repository, manifest_path }) => ({
      name: `${name} ${version}`,
      license,
      home: repository,
      folder: dirname(manifest_path),
    }));
}

function modules() {
  const lock = JSON.parse(readFileSync(join(root, 'package-lock.json'), 'utf8')).packages;
  const found = new Map();
  const visit = (name) => {
    const entry = lock[`node_modules/${name}`];
    if (!entry || found.has(name)) return;
    found.set(name, {
      name: `${name} ${entry.version}`,
      license: entry.license,
      home: `https://www.npmjs.com/package/${name}`,
      folder: join(root, 'node_modules', name),
    });
    Object.keys(entry.dependencies ?? {}).forEach(visit);
  };
  bundled.forEach(visit);
  return [...found.values()];
}

function toolchain() {
  const sdk = process.env.EMSDK ?? join(root, '.tools/emsdk');
  const base = join(sdk, 'upstream/emscripten');
  const version = readFileSync(join(base, 'emscripten-version.txt'), 'utf8').replace(/["\s]/g, '');
  return [
    ['Emscripten runtime', 'MIT OR NCSA', ''],
    ['musl', 'MIT', 'system/lib/libc/musl'],
    ['libc++', 'Apache-2.0 WITH LLVM-exception', 'system/lib/libcxx'],
    ['libc++abi', 'Apache-2.0 WITH LLVM-exception', 'system/lib/libcxxabi'],
    ['compiler-rt', 'Apache-2.0 WITH LLVM-exception', 'system/lib/compiler-rt'],
  ].map(([name, license, folder]) => ({
    name: `${name} (Emscripten ${version})`,
    license,
    home: 'https://github.com/emscripten-core/emscripten',
    files: readdirSync(join(base, folder))
      .filter((file) => isText.test(file))
      .map((file) => join(base, folder, file)),
  }));
}

function vendored() {
  return [
    [
      'rapier3d 0.36.1, modified',
      'Apache-2.0',
      'https://github.com/dimforge/rapier',
      'web/vendor/rapier3d',
    ],
    ['meshoptimizer', 'MIT', 'https://github.com/zeux/meshoptimizer', 'web/vendor/meshoptimizer'],
    ['Rook', 'Apache-2.0', 'https://github.com/AsyncFinn/rook', 'engine/rook'],
  ].map(([name, license, home, folder]) => ({
    name,
    license,
    home,
    files: readdirSync(join(root, folder))
      .filter((file) => isText.test(file))
      .map((file) => join(root, folder, file)),
  }));
}

function algorithms() {
  const bullet = 'https://github.com/bulletphysics/bullet3';
  return [
    ['ConvexDecomposition, rewritten in Rust', 'BSD-3-Clause', 'convex-decomposition.txt'],
    ['btConvexHullComputer, its grid rewritten in Rust', 'Zlib', 'convex-hull-computer.txt'],
  ].map(([name, license, file]) => ({
    name,
    license,
    home: bullet,
    files: [join(root, 'scripts/licenses', file)],
  }));
}

function licenseFiles({ name, license, folder, files }) {
  const found = files ?? texts(folder);
  if (found.length) return found;
  const known = upstream.find(([pattern]) => pattern.test(name));
  if (known) return [join(root, 'scripts/licenses', known[1])];
  if (license.includes('Apache-2.0')) return [join(root, 'LICENSE')];
  throw Error(`No license text for ${name} (${license}): add it to scripts/licenses`);
}

function render(packages) {
  const bodies = new Map();
  for (const item of packages) {
    for (const file of licenseFiles(item)) {
      const text = readFileSync(file, 'utf8').replace(/\r\n?/g, '\n').trim();
      if (!bodies.has(text)) bodies.set(text, new Set());
      bodies.get(text).add(item.name);
    }
  }
  const line = '='.repeat(80);
  const list = packages.map(({ name, license, home }) => `${name}\n  ${license}\n  ${home ?? ''}`);
  const sections = [...bodies].map(([text, names]) => [line, ...names, line, '', text].join('\n'));
  return ['Third-party software in Banana Engine', list.join('\n'), ...sections]
    .join('\n\n')
    .concat('\n');
}

const digest = () =>
  locks
    .reduce((hash, file) => hash.update(readFileSync(join(root, file))), createHash('sha256'))
    .digest('hex');

const path = join(root, output);
const stamp = `Locks ${digest()}\n\n`;
if (process.argv.includes('--check')) {
  if (!existsSync(path) || !readFileSync(path, 'utf8').startsWith(stamp))
    throw Error(`${output} is older than the lockfiles: run npm run notices`);
} else {
  const all = [
    ...builds.flatMap(crates),
    ...modules(),
    ...toolchain(),
    ...vendored(),
    ...algorithms(),
  ];
  const unique = [...new Map(all.map((item) => [item.name, item])).values()];
  const packages = unique.sort((a, b) => a.name.localeCompare(b.name, 'en'));
  writeFileSync(path, stamp + render(packages));
  console.log(`${packages.length} packages in ${output}`);
}
