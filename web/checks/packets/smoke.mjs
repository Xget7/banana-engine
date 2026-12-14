// Run the real worker binary in Node, using the receiver compiled for the
// WASM probe. There is no Chrome, GPU, server, user data or external fetch.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { runInThisContext } from 'node:vm';

const web = resolve(import.meta.dirname, '../..');
const lab = resolve(web, '../out/packet-lab');
const label = process.argv[2];
assert(label && /^[a-z0-9_-]+$/.test(label), 'smoke.mjs pair-label');
const { Trial } = createRequire(import.meta.url)(resolve(lab, 'packets.js'));
globalThis.self = globalThis;
globalThis.location = { href: 'http://localhost/worker.js' };
globalThis.fetch = async () => new Response(null, { status: 404 });

async function simulate(dir, compact) {
  const boot = runInThisContext(
    '(function(){' + readFileSync(resolve(dir, 'browser.js'), 'utf8') + '\nreturn Rook;})()',
  );
  const mod = await WebAssembly.compile(readFileSync(resolve(dir, 'browser.wasm')));
  const m = await boot({
    instantiateWasm(imports, done) {
      const inst = new WebAssembly.Instance(mod, imports);
      done(inst, mod);
      return inst.exports;
    },
  });
  const give = (bytes) => {
    const p = m._reserve(bytes.length) >>> 0;
    m.HEAPU8.set(bytes, p);
  };
  m._core_scripts(0);
  give(readFileSync(resolve(web, 'baseplate.rbxlx')));
  m._load();
  m._viewport(1280, 812);
  const script = (text) => {
    give(Buffer.from(text));
    assert.equal(m.UTF8ToString(m._script(0) >>> 0), '');
  };
  script(`for i=1,64 do
    local p=Instance.new('Part')
    p.Name='Lamp'..i
    p.Anchored=true
    p.Position=Vector3.new(i, 8, 0)
    p.Parent=workspace
    Instance.new('PointLight',p)
  end`);
  const receiver = new Trial();
  const frames = [];
  let sent = 0;
  try {
    for (let i = 0; i < 32; i++) {
      if (i)
        script(
          'workspace.Lamp1.CFrame=CFrame.new(' +
            i +
            ',10,0) workspace.Lamp1.PointLight.Brightness=' +
            i,
        );
      if (i === 9) script('workspace.Lamp1.Color=Color3.new(1,0,0)');
      if (i === 15) script('workspace.Lamp5:Destroy()');
      m._step();
      const n = m._snapshot(),
        p = m._ptr() >>> 0;
      const bytes = m.HEAPU8.slice(p, p + n);
      assert.equal(bytes[0], compact ? 0x94 : 0x93);
      frames.push(receiver.receive(bytes));
      assert.equal(receiver.lights(), i < 15 ? 64 : 63);
      sent += n;
    }
  } finally {
    receiver.free();
  }
  return { frames, sent };
}

const a = await simulate(web, false);
const b = await simulate(resolve(lab, label), true);
for (const [i, bytes] of a.frames.entries()) {
  assert(Buffer.from(bytes).equals(b.frames[i]), 'sender mismatch on step ' + i);
}
assert(b.sent < a.sent);
console.log({ frames: a.frames.length, baseline: a.sent, compact: b.sent });
