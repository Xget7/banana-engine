import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { checkTypography } from './design.mjs';

test('the board and editor share the full type scale', () => {
  const path = 'player/design.css';
  const css = readFileSync(path, 'utf8');
  assert.deepEqual(checkTypography(path, css), []);
  assert.ok(checkTypography(path, css.replace('--type-body', '--type-caption')).length);
  assert.ok(checkTypography(path, css.replace('400 ', '450 ')).length);
});
test('player components must use type roles even in media queries', () => {
  const errors = (css) => checkTypography('player/extra.css', css);
  assert.deepEqual(errors('button {font: inherit} h2 { font:var(--type-section); }'), []);
  for (const declaration of [
    'font:var(--type-missing)',
    'font:13px Arial',
    'font-weight:900',
    'font-size:1em',
    'line-height:2',
    '--type-body:initial',
  ]) {
    assert.equal(errors('@media screen { .card {' + declaration + '} }').length, 1, declaration);
  }
  assert.equal(errors('@import "type.css"; @font-face {src:url(display.woff2)}').length, 2);
});
