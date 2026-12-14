// A fixed aerial view for Clearview, which has no SpawnLocation.
// Only the temporary runner gets the camera script.

import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

if (!process.argv[2]) throw Error('Usage: node checks/graphics/clearview.mjs place.rbxl');
const lab = fileURLToPath(new URL('../../', import.meta.url));
const dir = mkdtempSync(join(tmpdir(), 'rook-clearview-'));
try {
  const shot = join(dir, 'city.png');
  const run = spawnSync(process.execPath, ['run.mjs', 'play-paced-look-shot&steps=1800'], {
    cwd: lab,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
    env: {
      ...process.env,
      ADDON: 'checks/graphics/clearview',
      WORLD: resolve(process.argv[2]),
      RELAY_CACHE: resolve(process.env.RELAY_CACHE || join(lab, '../out/relay-cache')),
      TIMEOUT: '300000',
      SHOT: shot,
    },
  });
  const at = run.stdout.indexOf('{');
  if (run.status !== 0 || at < 0)
    throw Error(run.error?.message || run.stdout.slice(-500) || run.stderr.slice(-500));
  const j = JSON.parse(run.stdout.slice(at));
  if (j.failure || j.diagnostics?.length) throw Error(j.failure || j.diagnostics.join('\n'));
  const output = mkdtempSync(join(tmpdir(), 'clearview-result-'));
  copyFileSync(shot, join(output, 'city.png'));
  console.log(
    JSON.stringify(
      {
        output,
        canvas: j.canvas.slice(0, 2),
        startupToSubmitMs: j.initial.startupToSubmitMs,
        frames: j.n,
        elapsedMs: j.elapsed,
        averageFps: (1000 * (j.n - 1)) / j.elapsed,
        steps: j.steps,
        lastAssetRequestStep: j.loadedAt,
        lastFrame: j.scene.slice(j.scene.lastIndexOf(' parts ')),
      },
      null,
      2,
    ),
  );
} finally {
  rmSync(dir, { recursive: true, force: true });
}
