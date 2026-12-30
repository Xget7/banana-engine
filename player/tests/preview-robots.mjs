import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { render } from './preview-motion.mjs';

const text = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const scoped = (source) => `task.spawn(function()\n${source}\nend)\n`;
const output = fileURLToPath(new URL('../../out/robots/', import.meta.url));
const states = { ready: 60, working: 84, waiting: 60, done: 65, stub: 60 };
const crews = {
  journey: ['models', 'vfx', 'ui'],
  close: ['models', 'vfx'],
  roam: ['models', 'vfx', 'map', 'ui'],
  trouble: ['gameplay'],
  hello: ['interviewer'],
  review: ['models'],
  playtest: ['models'],
  handoff: ['designer', 'planner'],
  upnext: ['gameplay', 'ui', 'vfx'],
  desk: ['interviewer', 'designer', 'planner'],
  later: ['map', 'sfx', 'animation', 'testing', 'supervisor'],
};
const state = process.argv[2] ?? 'working';
const crew = Object.hasOwn(crews, state) && crews[state];
if (!Object.hasOwn(states, state) && !crew && state !== 'portraits')
  throw Error('Unknown robot state');
const portraits = state === 'portraits';

const ending =
  {
    trouble: 'stuck',
    desk: 'home',
    hello: 'hello',
    review: 'review',
    roam: 'roam',
    close: 'close',
    playtest: 'playtest',
    handoff: 'handoff',
    upnext: 'upnext',
  }[state] ?? 'passed';
const roles =
  crew && `local roles = {${crew.map((role) => `"${role}"`)}}\nlocal ending = "${ending}"\n`;
const scene = crew
  ? {
      frames: { handoff: 240, upnext: 150 }[state] ?? 600,
      patience: 120000,
      width: 960,
      height: 540,
      cast: `${scoped(text('../robots.luau'))}${roles}${text('preview-robots/journey-cast.luau')}`,
      source: `${scoped(text('../robot-cast.luau'))}${scoped(text('../robot-path.luau'))}${roles}${text('preview-robots/journey-stage.luau')}`,
    }
  : {
      frames: portraits ? 98 : states[state],
      width: portraits ? 480 : 1280,
      height: portraits ? 480 : 720,
      cast: `${scoped(text('../robots.luau'))}local state = "${state}"\n${text('preview-robots/cast.luau')}`,
      source: `${scoped(text('../robot-cast.luau'))}local count, portraits = 12, ${portraits}\n${text('preview-robots/stage.luau')}`,
    };
const pngs = await render({ name: state, ...scene });
mkdirSync(output, { recursive: true });
if (portraits) {
  const faces = Array.from(
    { length: 12 },
    (_, i) => `${output}portrait-${String(i).padStart(2, '0')}.png`,
  );
  for (const [i, path] of faces.entries()) writeFileSync(path, pngs[i * 8 + 6]);
  const scaled = faces.map((_, i) => `[${i}]crop=400:400:40:20,scale=96:96:flags=lanczos[f${i}]`);
  const row = faces.map((_, i) => `[f${i}]`).join('');
  const joined = spawnSync(
    'ffmpeg',
    [
      ...'-loglevel error -y'.split(' '),
      ...faces.flatMap((path) => ['-i', path]),
      '-filter_complex',
      `${scaled.join(';')};${row}hstack=12`,
      `${output}faces.png`,
    ],
    { stdio: 'inherit' },
  );
  if (joined.status !== 0) throw joined.error || Error('Joining the faces failed');
  const sprite = fileURLToPath(new URL('../robot-faces.webp', import.meta.url));
  const packed = spawnSync('cwebp', ['-quiet', '-q', '90', `${output}faces.png`, '-o', sprite], {
    stdio: 'inherit',
  });
  if (packed.status !== 0) throw packed.error || Error('Packing the faces failed');
} else {
  const encoded = spawnSync(
    'ffmpeg',
    `-loglevel error -y -framerate 30 -f image2pipe -i pipe:0 -an -c:v libx264 -crf 18 -pix_fmt yuv420p ${output}${state}.mp4`.split(
      ' ',
    ),
    { input: Buffer.concat(pngs), stdio: ['pipe', 'inherit', 'inherit'] },
  );
  if (encoded.status !== 0) throw encoded.error || Error(`Encoding failed for ${state}`);
  writeFileSync(`${output}${state}.png`, pngs[Math.floor(pngs.length / 2)]);
}
