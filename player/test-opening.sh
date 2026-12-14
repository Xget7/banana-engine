#!/bin/sh
set -eu
cd "$(dirname "$0")"
. ./world.sh
export SHOT="../out/clearview/opening.png" TIMEOUT=150000
node run.mjs 'play-paced-look-fill-opening-shot&steps=110' >../out/clearview/opening.log 2>../out/clearview/opening.err
node --input-type=module <<'JS'
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const s=readFileSync('../out/clearview/opening.log','utf8');
const j=JSON.parse(s.slice(s.indexOf('{')));
const {startupToSubmitMs,previewMs,loadMs,changed}=j.initial;
console.log({previewMs,startupToSubmitMs,loadMs,changed});
assert(previewMs>0&&previewMs<startupToSubmitMs);
assert(changed>100000);
assert.deepEqual(j.diagnostics||[],[]);
JS
