// Each row names the only layers a caller may import. Arrows in the design
// point from supplier to consumer, so these lists read in the opposite direction.
export const imports = {
  types: [],
  config: ['types'],
  repo: ['config'],
  service: ['repo', 'providers'],
  runtime: ['service'],
  ui: ['runtime'],
  app: ['providers', 'runtime'],
  providers: ['utils'],
  utils: [],
};

// Public asset names stay stable even when they are served from a different folder.
const modules = {
  engine: { runtime: ['probe.mjs'] },
  web: {
    app: ['run.mjs', 'index.html', 'photos/photograph.mjs', 'photos/booth.mjs'],
    providers: [
      'chrome.mjs',
      'server/addon.mjs',
      'server/packages.mjs',
      'server/runtime-files.mjs',
      'server/responses.mjs',
      'host.js',
      'decode-worker.js',
      'photos/addon.mjs',
    ],
    runtime: [
      'roblox.mjs',
      'server/relay.mjs',
      'server/sync.mjs',
      'server/world-packs.mjs',
      'loading.js',
      'pads.js',
      'perf.js',
      'worker.js',
      'draw.js',
    ],
    service: ['oracle.mjs', 'server/opencloud.mjs', 'pack-client.js', 'decode-pool.js'],
    ui: ['play.js', 'sound.js', 'photos/page.js'],
    tests: [
      'tests/',
      'checks/',
      'addon-check/',
      'render-lab/',
      'photos/tests/',
      'tab.mjs',
      'manual.mjs',
      'sync.tab.mjs',
      'check.mjs',
      'soak.mjs',
      'fixture.mjs',
      'sizes.mjs',
    ],
  },
  player: {
    app: ['addon.mjs', 'tickets.html', 'start.html'],
    providers: ['server/'],
    runtime: ['ticket-model.js', 'blueprint-model.js', 'feedback.js'],
    ui: [
      'city.js',
      'planner.js',
      'blueprint.js',
      'models.js',
      'items.js',
      'robots.js',
      'test-copy.js',
      'test-world.js',
      'tickets.js',
      'start.js',
    ],
    tests: ['tests/'],
  },
};
function feature(file) {
  return file.match(/^[^/]+\/([\w-]+)\/(\w+)(?:\/|\.)/);
}
export function layer(file) {
  const [domain, ...parts] = file.split('/');
  const path = parts.join('/');
  for (const [role, names] of Object.entries(modules[domain] || {})) {
    if (names.some((n) => (n.endsWith('/') ? path.startsWith(n) : path === n))) return role;
  }
  // New features use named layers. Do not silently treat a new folder as a layer.
  const role = feature(file)?.[2];
  if (domain in modules && Object.hasOwn(imports, role)) return role;
}

// These links are explicit composition points, including the test harness.
const bridges = {
  // The packer and classic worker share the index decoder and key rules.
  'web/server/world-packs.mjs': ['web/pack-client.js'],
  // A photo is taken by the browser the tests drive.
  'web/photos/booth.mjs': ['web/tab.mjs'],
  'web/render-lab/addon.mjs': ['player/addon.mjs'],
  // The editor hands the photographer to its control adapter.
  'player/addon.mjs': ['web/photos/photograph.mjs'],
  // A test copy gets its model the way a photographed one does.
  'player/server/test-view.mjs': ['web/photos/addon.mjs'],
  // The React shell mounts the existing build and placement controller.
  'player/interview/ui.jsx': ['player/planner.js'],
  'player/tests/planner.mjs': ['web/browser.js', 'web/server/packages.mjs'],
};
export function allowed(from, to) {
  const role = layer(from);
  if (!role) return false;
  if (bridges[from]?.includes(to)) return true;
  if (from.startsWith('player/tests/') && to === 'web/tab.mjs') return true;
  if (from.split('/')[0] !== to.split('/')[0]) return false;
  if (role === 'tests') return true;
  if (!layer(to))
    return to === 'web/browser.js' && ['web/worker.js', 'web/decode-worker.js'].includes(from);
  // In the tab and editor, Node serves the browser modules as assets.
  if (/\.(?:html|js)$/.test(from) && to.endsWith('.mjs')) return false;
  if (/^(web|player)\/.*\.mjs$/.test(from) && /\.(?:html|js)$/.test(to)) return false;
  const a = feature(from),
    b = feature(to);
  if (a && b && a[1] !== b[1] && Object.hasOwn(imports, a[2]) && Object.hasOwn(imports, b[2]))
    return false;
  // Page entry points load their own UI. The simulation is a generated WASM binding.
  if (from === 'web/index.html' && to === 'web/play.js') return true;
  if (/^player\/(tickets|start)\.html$/.test(from) && to === from.replace('.html', '.js'))
    return true;

  return imports[role].includes(layer(to));
}
