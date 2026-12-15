// A probe uses the same relative paths inside its installation and a source checkout.
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { lstatSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const root = resolve(import.meta.dirname, '..');
const protocol = 'banana-probe-v1';
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

function read(file) {
  const stat = lstatSync(file);
  if (!stat.isFile() || !stat.size) throw Error('Expected a nonempty regular file at ' + file);
  return readFileSync(file);
}

function payloads(base, sim) {
  const files = {
    'engine/probe.mjs': read(join(base, 'engine/probe.mjs')),
    'web/browser.js': read(join(sim, 'browser.js')),
    'web/browser.wasm': read(join(sim, 'browser.wasm')),
  };
  if (!WebAssembly.validate(files['web/browser.wasm'])) throw Error('Invalid browser.wasm');
  return files;
}

function manifest(engineRevision, probeTracked, files) {
  return {
    version: 1,
    protocol,
    engineRevision,
    probeTracked,
    // The two simulation files may be older than the checkout, even in web/.
    simulationSource: 'prebuilt',
    simulationRevision: null,
    files: Object.fromEntries(
      Object.entries(files).map(([name, bytes]) => [
        name,
        { size: bytes.length, sha256: sha256(bytes) },
      ]),
    ),
  };
}

function create(directory) {
  const files = payloads(root, process.env.SIM || join(root, 'web'));
  const revision = execFileSync('git', ['rev-parse', '--verify', 'HEAD'], {
    cwd: root,
    encoding: 'utf8',
  }).trim();
  const tracked = spawnSync('git', ['cat-file', 'blob', revision + ':engine/probe.mjs'], {
    cwd: root,
  });
  const matches = tracked.status === 0 && tracked.stdout.equals(files['engine/probe.mjs']);
  const bytes = JSON.stringify(manifest(revision, matches, files), null, 2) + '\n';
  mkdirSync(dirname(directory), { recursive: true });
  // Reserve a fresh directory before cleanup can run. Write the manifest last.
  mkdirSync(directory);
  try {
    mkdirSync(join(directory, 'engine'));
    mkdirSync(join(directory, 'web'));
    for (const [name, data] of Object.entries(files)) {
      writeFileSync(join(directory, name), data, { flag: 'wx' });
    }
    writeFileSync(join(directory, 'manifest.json'), bytes, { flag: 'wx' });
  } catch (error) {
    rmSync(directory, { recursive: true, force: true });
    throw error;
  }
  return sha256(bytes);
}

function contents(dir, expected) {
  if (!lstatSync(dir).isDirectory() || !isDeepStrictEqual(readdirSync(dir).sort(), expected)) {
    throw Error('Unexpected bundle contents at ' + dir);
  }
}

function verify(directory, expectedDigest) {
  // Use a fixed allowlist. The supplied manifest cannot direct filesystem access.
  contents(directory, ['engine', 'manifest.json', 'web']);
  contents(join(directory, 'web'), ['browser.js', 'browser.wasm']);
  contents(join(directory, 'engine'), ['probe.mjs']);
  const bytes = read(join(directory, 'manifest.json'));
  const digest = sha256(bytes);
  if (expectedDigest !== undefined && expectedDigest !== digest)
    throw Error('Manifest SHA-256 mismatch');
  const data = JSON.parse(bytes);
  if (data?.protocol !== protocol) throw Error('Incompatible probe protocol');
  if (
    typeof data.engineRevision !== 'string' ||
    !/^(?:[a-f0-9]{40}|[a-f0-9]{64})$/.test(data.engineRevision) ||
    typeof data.probeTracked !== 'boolean'
  )
    throw Error('Invalid engine provenance');
  const files = payloads(directory, join(directory, 'web'));
  if (!isDeepStrictEqual(data, manifest(data.engineRevision, data.probeTracked, files))) {
    throw Error('Invalid manifest or mismatched file sizes or hashes');
  }
  return digest;
}

const [command, directory, ...args] = process.argv.slice(2);
try {
  if (
    !directory ||
    !((command === 'create' && !args.length) || (command === 'verify' && args.length <= 1))
  ) {
    throw Error(
      'Usage: node scripts/bundle.mjs create <new-directory> | verify <directory> [manifest-sha256]',
    );
  }
  const destination = resolve(directory);
  const digest = command === 'create' ? create(destination) : verify(destination, args[0]);
  console.log(protocol + ' manifest_sha256=' + digest);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
