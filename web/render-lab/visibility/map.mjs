import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { crc32, deflateSync } from 'node:zlib';
import { rgba } from '../../tab.mjs';
import { visibilityEvidence } from '../gate.mjs';
import { coverage } from './coverage.mjs';

const label = process.argv[2];
assert(label && /^[a-z0-9_-]+$/.test(label));
const prefix = resolve('../out/render-lab', label);
const { runs } = JSON.parse(readFileSync(`${prefix}.json`, 'utf8'));
assert.equal(runs.length, 4);
const [full, normal, , repeat] = runs;
assert.equal(full.binary, repeat.binary);
assert.equal(new Set(runs.map((run) => run.binary)).size, 3);
assert.match(normal.build, /^[a-z0-9_-]+-normal$/);
const base = normal.build.slice(0, -7);
assert.deepEqual(
  runs.map((run) => run.build),
  ['full', 'normal', 'low', 'full'].map((kind) => `${base}-${kind}`),
);
const comparisons = runs.map((run) => visibilityEvidence(full, run));
for (const comparison of comparisons) assert(!comparison.error, comparison.error);

// Palette index is the coverage code. Darken matching pixels over the reference.
const palette = ['101b30', '22e6df', 'bb95ff', 'ff593f', 'ffe05b'];
function overlay(mask, width, height) {
  const word = (n) => {
    const bytes = Buffer.alloc(4);
    bytes.writeUInt32BE(n);
    return bytes;
  };
  function chunk(id, bytes) {
    const data = Buffer.concat([Buffer.from(id), bytes]);
    return Buffer.concat([word(bytes.length), data, word(crc32(data))]);
  }
  const rows = Buffer.alloc((width + 1) * height);
  for (let y = 0; y < height; y++)
    rows.set(mask.subarray(y * width, (y + 1) * width), y * (width + 1) + 1);
  return Buffer.concat([
    Buffer.from('89504e470d0a1a0a', 'hex'),
    chunk('IHDR', Buffer.concat([word(width), word(height), Buffer.of(8, 3, 0, 0, 0)])),
    chunk('PLTE', Buffer.from(palette.join(''), 'hex')),
    chunk('tRNS', Buffer.of(165)),
    chunk('IDAT', deflateSync(rows)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

const frames = full.checkpoints.map((point, i) => {
  const { index, sceneSize } = point;
  const [width, height] = sceneSize.split('x').map(Number);
  const settings = ({ rgba, mainTriangles, shadowTriangles, ...rest }) => rest;
  const images = runs.map((run, arm) => {
    const check = run.checkpoints[i];
    assert.deepEqual(settings(check), settings(point));
    const png = readFileSync(`${prefix}-${arm}-${run.build}-${index}.png`);
    assert.equal(png.readUInt32BE(16), width);
    assert.equal(png.readUInt32BE(20), height);
    const pixels = rgba(png);
    assert.equal(createHash('sha256').update(pixels).digest('hex'), check.rgba);
    return pixels;
  });
  const triangles = runs.map((run) => +run.checkpoints[i].mainTriangles);
  assert.equal(triangles[0], triangles[3]);
  const thresholds = [0, 8].map((tolerance) => {
    const { mask, counts } = coverage(...images, tolerance);
    writeFileSync(`${prefix}-map-${index}-${tolerance}.png`, overlay(mask, width, height));
    return { tolerance, ...counts };
  });
  return { index, width, height, triangles, thresholds };
});
const summary = {
  completeWorld: comparisons.every((c) => c.completeWorld),
  failed: full.content.failed,
  frames,
};
writeFileSync(`${prefix}-map.json`, JSON.stringify(summary, null, 2));
console.log(JSON.stringify(summary));

const views = frames.map(({ index, width, height, triangles, thresholds }, i) => {
  const layers = thresholds.map(
    ({ tolerance, unchanged, normalOnly, fullOnly, lowOnly, unstable }) => {
      const percent = (n) => `${((100 * n) / (width * height)).toFixed(2)}%`;
      const keys = [
        ['Both match', unchanged],
        ['Normal only', normalOnly],
        ['Coarse only', lowOnly],
        ['Full only', fullOnly],
        ['Unstable', unstable],
      ];
      const legend = keys
        .map(
          ([name, count], k) =>
            `<span><i style="background:#${palette[k]}"></i>${name} <b>${percent(count)}</b></span>`,
        )
        .join('');
      return `<section data-limit="${tolerance}"><img alt="Detail overlay" src="${label}-map-${index}-${tolerance}.png"><aside>${legend}</aside></section>`;
    },
  );
  const counts = triangles.slice(0, 3).map((n) => `${(n / 1e6).toFixed(2)}M`);
  return `<article ${i ? 'hidden' : ''}><div><img alt="Full detail, frame ${index}" src="${label}-0-${base}-full-${index}.png">${layers.join('')}</div>
    <footer>Main triangles · Full ${counts[0]} &nbsp; Normal ${counts[1]} &nbsp; Coarse ${counts[2]}</footer></article>`;
});
const template = readFileSync(new URL('map.html', import.meta.url), 'utf8');
writeFileSync(
  `${prefix}-map.html`,
  template
    .replace('<!--views-->', views.join(''))
    .replace(
      '<!--status-->',
      summary.completeWorld
        ? ''
        : `Incomplete recording · ${Number(summary.failed)} failed content jobs`,
    ),
);
