import { readFileSync } from 'node:fs';
import { diagnose } from './gate.mjs';

const files = process.argv.slice(2);
if (new Set(files).size !== files.length) throw Error('supply independent reports');
const result = diagnose(files.map((path) => JSON.parse(readFileSync(path)).runs));
console.log(JSON.stringify(result, null, 2));
if (['invalid', 'repeat'].includes(result.decision)) process.exitCode = 1;
