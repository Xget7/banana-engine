import { readFileSync } from 'node:fs';
import { capture } from './preview-motion.mjs';

const fixture = (name) =>
  readFileSync(new URL(`./preview-effects/${name}.luau`, import.meta.url), 'utf8');
const stage = fixture('stage');
const effects = ['sparks', 'portal', 'rain', 'fireflies'];
const selected = process.argv.slice(2);
await capture(
  effects
    .filter((name) => !selected.length || selected.includes(name))
    .map((name) => ({
      name,
      source: [stage, fixture(name), 'print("STAGE READY")'].join('\n'),
      warmup: 60,
      frames: 90,
      filter:
        'split[body][start];[body]trim=start_frame=15,setpts=PTS-STARTPTS[body];' +
        '[start]trim=end_frame=15,setpts=PTS-STARTPTS[start];' +
        '[body][start]xfade=duration=0.5:offset=2',
    })),
);
