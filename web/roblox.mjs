#!/usr/bin/env node
// A place's sync with Roblox from the command line, through Open Cloud (opencloud.mjs) with this machine's key.
// What it is for, the place it works on and what each command asks of Roblox are in `usage` below.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { differ, inTab } from './oracle.mjs';
import { machineKey as key, openCloud, placeFormat, target } from './server/opencloud.mjs';

const usage = `A place's sync with Roblox.

  node roblox.mjs check                         what the key can do: pulls the place and runs one line there. Changes nothing.
  node roblox.mjs pull [place id] [file]        the place's file as Roblox has it   [--version n]
  node roblox.mjs save <place file> --yes       a new version of the place from a file   [--publish] [--via versions]
  node roblox.mjs run <script.luau>             runs a script in the place on Roblox's servers   [--version n] [--timeout seconds]
                                                It can change the experience: write to its data stores, save the place.
  node roblox.mjs inspect <place file> [probe]  what a probe says about a place file in the tab's engine. Needs no key.
  node roblox.mjs compare [probe]               the probe on Roblox and in the tab, on the same file   [--version n] [--at-least percent] [--out folder]

From the environment, which the project's own .env sets
(for example: node --env-file=../.env roblox.mjs check):
  ROBLOX_OPEN_CLOUD_API_KEY   the key. It is sent to apis.roblox.com and nowhere else.
  ROBLOX_PLACE_ID             the place. A save goes to this place and to no other.
  ROBLOX_UNIVERSE_ID          the experience the place is in. A script is run under it.

The key's permissions (create.roblox.com/dashboard/credentials), each for this experience:
  legacy-asset:manage                           pull
  universe-places:write                         save
  universe:publish                              save --publish (the key must be a person's, not a group's)
  universe.place.luau-execution-session:write   run, compare, check

A probe is a Luau file that returns a list of strings and never waits. Without one named, it is census.luau.
Roblox runs it as it runs any script: a probe is written to read, and nothing stops one that writes.`;

const lab = fileURLToPath(new URL('.', import.meta.url));
/** Stops with a message: 2 when nothing was asked of Roblox because of how this was called, 1 when something failed. */
class Stop extends Error {
  constructor(message, code = 2) {
    super(message);
    this.code = code;
  }
}
const options = {
  check: [],
  pull: ['--version'],
  save: ['--yes', '--publish', '--via'],
  run: ['--version', '--timeout'],
  inspect: [],
  compare: ['--version', '--at-least', '--out'],
};
// How many words a command takes besides its flags.
const takes = { check: 0, pull: 2, save: 1, run: 1, inspect: 2, compare: 1 };
const valued = ['--version', '--via', '--timeout', '--at-least', '--out'];
const count = (n) => n.toLocaleString('en-US');

const [command, ...rest] = process.argv.slice(2);
const flags = new Map(),
  words = [];
const number = (flag, least = 1) => {
  if (!flags.has(flag)) return;
  const value = Number(flags.get(flag));
  if (!(value >= least)) throw new Stop(`${flag} takes a number.`);
  return value;
};
const client = () => {
  if (!key())
    throw new Stop('This machine has no Open Cloud key: ROBLOX_OPEN_CLOUD_API_KEY is not set.');
  return openCloud({ key: key() });
};
/** The place this machine's sync is for; with `universe`, the experience it is in too. */
const configured = ({ universe } = {}) => {
  const { placeId, universeId } = target();
  if (!placeId) throw new Stop('No place is named: ROBLOX_PLACE_ID is not set to a place id.');
  if (universe && !universeId)
    throw new Stop('No experience is named: ROBLOX_UNIVERSE_ID is not set to a universe id.');
  return { placeId, universeId };
};
const file = (path) => {
  try {
    return readFileSync(path);
  } catch (e) {
    throw new Stop(`${path} could not be read: ${e.code || e.message}`);
  }
};
/** A place file's bytes and format, or a stop: nothing that is not a place file goes further. */
const placeFile = (path) => {
  if (!path) throw new Stop('A place file is needed: a .rbxl or a .rbxlx.');
  const bytes = file(path),
    format = placeFormat(bytes);
  if (!format) throw new Stop(`${path} is not a place file.`);
  return { bytes, format };
};
const probeFile = (path) => {
  path = resolve(path || join(lab, 'census.luau'));
  return { path, script: file(path).toString('utf8') };
};
/** What a probe returned on Roblox, as its lines. */
const listed = (task, what) => {
  if (task.state !== 'COMPLETE')
    throw new Stop(
      `${what} did not finish on Roblox: ${task.state}${task.error ? `, ${task.error.code}: ${task.error.message}` : ''}`,
      1,
    );
  const [lines] = task.results;
  // A list with nothing in it comes back as `{}` or `[]`.
  if (lines && typeof lines === 'object' && !Object.keys(lines).length) return [];
  if (!Array.isArray(lines) || lines.some((line) => typeof line !== 'string'))
    throw new Stop(`${what} is no probe: on Roblox it did not return a list of strings.`, 1);
  return lines;
};

const commands = {
  async check() {
    const roblox = client(),
      { placeId, universeId } = configured();
    console.log(`key      set`);
    console.log(`place    ${placeId}${universeId ? ' in experience ' + universeId : ''}`);
    let failed = 0;
    const tried = async (name, ask) => {
      try {
        console.log(`${name} ok: ${await ask()}`);
      } catch (e) {
        failed++;
        console.log(`${name} failed: ${e.message}`);
      }
    };
    await tried('pull    ', async () => {
      const { bytes, format } = await roblox.place(placeId);
      return `${count(bytes.length)} bytes, ${format}`;
    });
    if (!universeId) {
      failed++;
      console.log('run      not tried: ROBLOX_UNIVERSE_ID is not set to a universe id.');
    } else
      await tried('run     ', async () => {
        const task = await roblox.run({
          universeId,
          placeId,
          script: 'return game.PlaceId',
          timeoutSeconds: 60,
        });
        if (task.state !== 'COMPLETE' || String(task.results[0]) !== placeId)
          throw Error(
            `the task ended ${task.state} and returned ${JSON.stringify(task.results)}${task.error ? `, ${task.error.code}: ${task.error.message}` : ''}`,
          );
        return `a script ran in place ${placeId}, version ${task.version}`;
      });
    console.log(
      'save     not tried: a save changes the place on Roblox (roblox.mjs save <place file> --yes).',
    );
    if (failed) throw new Stop('', 1);
  },

  async pull([id, to]) {
    const roblox = client();
    id ??= configured().placeId;
    if (!/^\d+$/.test(id)) throw new Stop('A place is asked for by its id, a number.');
    const version = number('--version');
    const { bytes, format } = await roblox.place(id, version);
    to ??= `place-${id}${version ? '-v' + version : ''}.${format}`;
    writeFileSync(to, bytes);
    console.log(
      `Place ${id}${version ? ', version ' + version : ''}: ${count(bytes.length)} bytes, ${format}, in ${to}`,
    );
  },

  async save([path]) {
    const { bytes } = placeFile(path),
      publish = flags.has('--publish'),
      via = flags.get('--via') || 'assets';
    if (!['assets', 'versions'].includes(via))
      throw new Stop(
        "--via takes assets (the publishing guide's route) or versions (the older one).",
      );
    const { placeId, universeId } = configured({ universe: via === 'versions' });
    const roblox = client();
    const what = `${path} (${count(bytes.length)} bytes) as a new version of Roblox place ${placeId}, ${publish ? 'PUBLISHED: players get it' : 'saved and not published'}`;
    if (!flags.has('--yes'))
      throw new Stop(`This would send ${what}.\nNothing was sent. Add --yes to send it.`);
    const { version, published } = await roblox.save({ placeId, universeId, bytes, publish, via });
    console.log(
      `Place ${placeId} is at version ${version} on Roblox, ${published ? 'published' : 'saved and not published'}.`,
    );
  },

  async run([path]) {
    if (!path) throw new Stop('A script is needed: a Luau file.');
    const script = file(path).toString('utf8');
    const { placeId, universeId } = configured({ universe: true });
    const task = await client().run({
      universeId,
      placeId,
      script,
      version: number('--version'),
      timeoutSeconds: number('--timeout'),
    });
    console.log(`${task.state} in place ${placeId}, version ${task.version}`);
    for (const line of task.logs) console.log('  | ' + line);
    if (task.error) throw new Stop(`${task.error.code}: ${task.error.message}`, 1);
    console.log(JSON.stringify(task.results, null, 1));
  },

  async inspect([path, probe]) {
    placeFile(path);
    const { path: asked } = probeFile(probe);
    const said = await inTab({ place: path, probe: asked });
    for (const line of said.lines) console.log(line);
    for (const line of said.warnings) console.error('warning: ' + line);
    console.error(
      `${count(said.lines.length)} lines from ${basename(asked)} in ${said.ms.toFixed(1)} ms`,
    );
    if (said.errors.length)
      throw new Stop('The probe stopped in the tab: ' + said.errors.join('\n'), 1);
  },

  async compare([probe]) {
    const { path: asked, script } = probeFile(probe),
      name = basename(asked);
    const { placeId, universeId } = configured({ universe: true });
    const least = number('--at-least', 0);
    const roblox = client();
    // Roblox first: its answer says which version of the place it ran in, and that version's file is what the tab gets.
    const task = await roblox.run({ universeId, placeId, script, version: number('--version') });
    const theirs = listed(task, name);
    const { bytes, format } = await roblox.place(placeId, task.version);
    const folder = resolve(flags.get('--out') || join(lab, '../out/compare'));
    mkdirSync(folder, { recursive: true });
    const place = join(folder, `place-${placeId}-v${task.version}.${format}`);
    writeFileSync(place, bytes);
    const ours = await inTab({ place, probe: asked });
    const {
      same,
      onlyFirst: onlyRoblox,
      onlySecond: onlyTab,
      agreement,
    } = differ(theirs, ours.lines);
    const report = join(
      folder,
      `place-${placeId}-v${task.version}-${name.replace(/\.luau$/, '')}.json`,
    );
    writeFileSync(
      report,
      JSON.stringify(
        {
          placeId,
          universeId,
          version: task.version,
          probe: name,
          at: new Date().toISOString(),
          place: basename(place),
          roblox: { lines: theirs.length, logs: task.logs },
          tab: {
            lines: ours.lines.length,
            ms: ours.ms,
            warnings: ours.warnings,
            errors: ours.errors,
          },
          same,
          agreement,
          onlyRoblox,
          onlyTab,
        },
        null,
        1,
      ),
    );
    const percent = (Math.floor(agreement * 1000) / 10).toFixed(1);
    console.log(`Place ${placeId}, version ${task.version}, asked ${name}.`);
    console.log(
      `Roblox says ${count(theirs.length)} lines and the tab ${count(ours.lines.length)}: ${count(same)} are the same, ${percent} % of all that is said.`,
    );
    const show = (title, lines) => {
      if (!lines.length) return;
      console.log(`${title} (${count(lines.length)}):`);
      for (const line of lines.slice(0, 20)) console.log('  ' + line);
      if (lines.length > 20) console.log(`  and ${count(lines.length - 20)} more, in the report`);
    };
    show('Only Roblox says', onlyRoblox);
    show('Only the tab says', onlyTab);
    for (const line of ours.errors) console.log('The probe stopped in the tab: ' + line);
    console.log('Report: ' + report);
    if (ours.errors.length) throw new Stop('', 1);
    if (least !== undefined && agreement * 100 < least)
      throw new Stop(`Under the ${least} % asked for.`, 1);
  },
};

try {
  if (!command || command === 'help' || command === '--help') {
    console.log(usage);
    process.exit(command ? 0 : 2);
  }
  if (!Object.hasOwn(commands, command)) throw new Stop(`No such command: ${command}\n\n${usage}`);
  for (let i = 0; i < rest.length; i++) {
    const word = rest[i];
    // A flag this command doesn't know stops it, one dash or two: a mistyped one must not be read as a file's
    // name, nor a save meant to be published go out as a plain one.
    if (!word.startsWith('-')) {
      words.push(word);
      continue;
    }
    if (!options[command].includes(word)) throw new Stop(`${command} has no ${word}.`);
    if (valued.includes(word)) {
      if (i + 1 >= rest.length) throw new Stop(`${word} takes a value.`);
      flags.set(word, rest[++i]);
    } else flags.set(word, true);
  }
  if (words.length > takes[command])
    throw new Stop(
      `${command} takes ${['no word', 'one word', 'at most two words'][takes[command]]} besides its flags: ${words.slice(takes[command]).join(' ')} is one too many.`,
    );
  await commands[command](words);
} catch (e) {
  // An OpenCloudError says what Roblox answered and what the key lacks. It never holds the key.
  if (e.message) console.error(e.message);
  process.exitCode = e instanceof Stop ? e.code : 1;
}
