import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

// Export only the compiled game-identity member tables. The simulator bundle
// has separate build provenance and may still contain an older dispatcher.
const cwd = fileURLToPath(new URL('../engine/rook/', import.meta.url));
const run = (file, args) =>
  execFileSync(file, args, {
    cwd,
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
const marker = 'BANANA_API=';
const output = run('cargo', [
  'test',
  '--locked',
  '-p',
  'rook-lua-characters',
  '--lib',
  'game_api_inventory',
  '--',
  '--nocapture',
]);
const lines = output.split('\n').filter((line) => line.startsWith(marker));
if (lines.length !== 1) throw Error('Expected one compiled game API inventory');
const inventory = JSON.parse(lines[0].slice(marker.length));
inventory.engineRevision = run('git', ['rev-parse', 'HEAD']).trim();
inventory.dirty = Boolean(run('git', ['status', '--porcelain', '--', '.']).trim());
console.log(JSON.stringify(inventory, null, 2));
