// Build isolated Studio inputs from the same Luau sources as the WASM probes.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const verify = process.argv[3] === '--verify';
const destination = process.argv[2];
if (!destination || process.argv.length !== (verify ? 4 : 3))
  throw Error('Expected a new output directory');
const root = resolve(destination);
if (!verify) mkdirSync(root);
const cases = join(root, 'cases', 'physics');
if (!verify) mkdirSync(cases, { recursive: true });
function input(path, data) {
  if (!verify) return writeFileSync(path, data);
  if (!readFileSync(path).equals(Buffer.from(data))) throw Error(`Input changed: ${path}`);
}
const builds = new Set();
const inputs = [];
for (const name of ['shapecast', 'contacts', 'assembly-velocity', 'impulse', 'basepart-geometry']) {
  const source = readFileSync(new URL(`./fixtures/${name}.luau`, import.meta.url), 'utf8');
  const sha256 = createHash('sha256').update(source).digest('hex');
  for (const side of name === 'impulse' ? ['server'] : ['server', 'client']) {
    const id = `${name}-${side}`;
    const header = side === 'client' ? '--! client\n' : '';
    const body = `${header}local function probe()\n${source}\nend\nassert(probe() == true)\nlog("PASS ${id}")\n`;
    input(join(cases, `${id}.luau`), body);
    if (verify) {
      const text = readFileSync(join(root, 'expected', 'physics', `${id}.txt`), 'utf8').trimEnd();
      const [version, signals, result, ...rest] = text.split(/\r?\n/);
      if (
        !/^-- studio \d+(\.\d+){3}$/.test(version) ||
        !/^-- signals: (immediate|deferred)$/.test(signals) ||
        result !== `PASS ${id}` ||
        rest.length
      )
        throw Error(`Invalid Studio observation for ${id}`);
      builds.add(version);
    }
    inputs.push({ id, sha256 });
  }
}
input(join(root, 'inputs.json'), `${JSON.stringify(inputs, null, 2)}\n`);
input(
  join(root, 'BananaPhysics.rbxlx'),
  readFileSync(new URL('./fixtures/BananaPhysics.rbxlx', import.meta.url)),
);
if (verify) {
  if (builds.size !== 1) throw Error('Multiple Studio builds in one capture');
  console.log(`${inputs.length} observations passed ${[...builds][0]}`);
}
