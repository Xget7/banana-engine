// Run only from graphics-check.sh after the private replay build passes its checks.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';

const wasm = readFileSync('draw_bg.wasm');
if (!wasm.includes('pending replay upload')) throw Error('missing replay upload check');
const digest = createHash('sha256').update(readFileSync('draw.js')).update(wasm).digest('hex');
writeFileSync('replay.sha256', digest, { flag: 'wx' });
