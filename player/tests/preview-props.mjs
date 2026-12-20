import { readFileSync } from 'node:fs';
import { capture } from './preview-motion.mjs';

const planner = readFileSync(new URL('../planner.luau', import.meta.url), 'utf8');
const scene = readFileSync(new URL('./preview-props.luau', import.meta.url), 'utf8');
function section(start, end) {
  const first = planner.indexOf(start),
    last = planner.indexOf(end, first);
  if (first < 0 || last <= first) throw Error('Missing recipe source ' + start);
  return planner.slice(first, last);
}
const recipes =
  section('local V, CF, rgb', 'local jobs') +
  section('local function block', 'local function report');
await capture(
  ['lights', 'tree', 'bench', 'path'].map((name) => ({
    name,
    frames: 1,
    warmup: 12,
    still: true,
    source: 'local prop="' + name + '"\n' + recipes + '\n' + scene,
  })),
);
