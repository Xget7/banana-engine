// Only these names may be requested from the lab. Disk layout stays private.
const files = [
  'index.html',
  'worker.js',
  'pack-client.js',
  'decode-pool.js',
  'decode-worker.js',
  'world',
  'play.js',
  'loading.js',
  'pads.js',
  'perf.js',
  'sound.js',
  'bare.luau',
];
const scenarios = [
  'prompt.luau',
  'fall.luau',
  'drive.luau',
  'dash.luau',
  'talk.luau',
  'ignite.luau',
  'insert.luau',
  'align.luau',
  'slide.luau',
  'still.luau',
  'pose.luau',
  'jump.luau',
  'sound.luau',
  'view.luau',
  'dense.luau',
  'probe.luau',
  'skin.luau',
  'backpack.luau',
  'touch.luau',
];

export function runtimeFiles(variant, env) {
  const paths = new Map(files.map((name) => [name, name]));
  for (const name of scenarios) paths.set(name, 'scenarios/' + name);
  // Alternate builds can be checked without publishing them to the live lab.
  const binary = variant.includes('compact')
    ? 'compact'
    : variant.includes('small')
      ? 'small'
      : 'browser';
  const sim = env.SIM && binary === 'browser' ? env.SIM + '/' : '';
  paths.set('browser.wasm', sim + binary + '.wasm.gz');
  paths.set('browser.js', binary === 'compact' ? 'compact.js' : sim + 'browser.js');
  for (const name of ['draw.js', 'draw_bg.wasm'])
    paths.set(name, env.DRAW ? env.DRAW + '/' + name : name);
  paths.set('probe', env.PROBE);
  return paths;
}
