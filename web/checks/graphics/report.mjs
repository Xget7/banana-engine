// Run the same paced scene as the web suite, reporting only graphics data.
// Usage: node checks/graphics/report.mjs [local-place.rbxl]
import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const world = process.argv[2] ? resolve(process.argv[2]) : process.env.WORLD;
const run = spawnSync(process.execPath, ['run.mjs', 'play-paced-look&steps=600'], {
  cwd: fileURLToPath(new URL('../../', import.meta.url)),
  encoding: 'utf8',
  maxBuffer: 1 << 26,
  env: { ...process.env, ...(world ? { WORLD: world } : {}), TIMEOUT: '180000' },
});
const at = run.stdout.indexOf('{');
if (at < 0 || run.status !== 0) throw Error('No complete scene report, exit ' + run.status);
const report = JSON.parse(run.stdout.slice(at));
if (report.failure || report.diagnostics?.length)
  throw Error(report.failure || report.diagnostics.join('\n'));
const fields = [
  'parts',
  'meshes',
  'lights',
  'mainTriangles',
  'shadowTriangles',
  'mainCalls',
  'shadowCalls',
  'reducedSlots',
  'lodSavedTriangles',
  'multiLevelMeshes',
  'lodScale',
  'shadowSoftness',
  'particles',
  'particleCalls',
  'beams',
  'trails',
];
const frame = {};
for (const field of fields) {
  const hit = report.scene.match(new RegExp('\\b' + field + ' ([0-9.]+)'));
  if (!hit) throw Error('Renderer did not report ' + field);
  frame[field] = Number(hit[1]);
}
console.log(
  JSON.stringify(
    {
      canvas: report.canvas.slice(0, 2),
      steps: report.steps,
      lastAssetRequestStep: report.loadedAt,
      meanPageDrawMs: report.timing.mean[2],
      lastFrame: frame,
    },
    null,
    2,
  ),
);
