// Banana Engine owns the Rook ABI. Run one candidate in a disposable process.
import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { runInThisContext } from 'node:vm';

async function simulate(server, client) {
  globalThis.self = globalThis;
  globalThis.location = { href: 'http://localhost/worker.js' };
  globalThis.fetch = async () => new Response(null, { status: 404 });
  const binary = (name) => readFileSync(new URL('../web/' + name, import.meta.url));
  const boot = runInThisContext('(function(){' + binary('browser.js') + '\nreturn Rook;})()');
  const mod = await WebAssembly.compile(binary('browser.wasm'));
  const m = await boot({
    instantiateWasm(imports, done) {
      const inst = new WebAssembly.Instance(mod, imports);
      done(inst, mod);
      return inst.exports;
    },
  });
  function give(bytes) {
    const ptr = m._reserve(bytes.length) >>> 0;
    m.HEAPU8.set(bytes, ptr);
  }
  const pending = new Map();
  function drain() {
    const logs = m.UTF8ToString(m._logs() >>> 0);
    for (const line of logs.split('\n')) {
      if (/^(server|client) Error\b/.test(line)) throw Error(line.slice(0, 512));
      const match = /^(server|client) Output (.+)$/.exec(line);
      if (match && pending.get(match[1]) === match[2]) pending.delete(match[1]);
    }
  }
  m._core_scripts(0);
  give(readFileSync(0));
  m._load();
  m._viewport(1280, 812);
  drain();
  const step = () => {
    m._step();
    drain();
  };
  for (let i = 0; i < 60; i++) step();
  for (const [side, path] of [
    ['server', server],
    ['client', client],
  ]) {
    if (!path) continue;
    const token = randomUUID();
    pending.set(side, token);
    const probe = readFileSync(path, 'utf8');
    if (!probe.trim()) throw Error('empty ' + side + ' probe');
    give(
      Buffer.from(
        `local function probe()\n${probe}\nend\nassert(probe() == true, "probe must return true")\nprint("${token}")`,
      ),
    );
    const failure = m.UTF8ToString(m._script(+(side === 'server')) >>> 0);
    if (failure) throw Error(side + ' ' + failure.slice(0, 512));
    drain();
  }
  for (let i = 0; i < 120; i++) step();
  if (pending.size) throw Error('probe did not finish on ' + [...pending.keys()].join(','));
  console.log(
    'banana-probe-v1 behavior=passed steps=180 server=passed' + (client ? ' client=passed' : ''),
  );
}

const [protocol, server, client] = process.argv.slice(2);
if (protocol !== 'banana-probe-v1' || !server || process.argv.length > 5) {
  console.error('expected banana-probe-v1 server.luau [client.luau] and RBXL on stdin');
  process.exitCode = 1;
} else {
  try {
    await simulate(server, client);
  } catch (e) {
    console.error('behavior=failed', e.message.slice(0, 512).replace(/[\r\n]/g, ' '));
    process.exitCode = 1;
  }
}
