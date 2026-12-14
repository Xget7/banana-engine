// The Chrome the tests drive (run.mjs, tab.mjs). CHROME names its program; Google Chrome's usual place on macOS otherwise.
export const chromePath =
  process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
// Linux Chrome keeps WebGPU behind flags, and a headless one has no window surface for Vulkan to draw to.
// CHROME_SANDBOX=off runs it without its sandbox, for a Chrome that cannot make one (Chrome for Testing on
// Ubuntu, whose AppArmor refuses it the namespaces); the tests' pages are only the local server's.
export const chromeFlags = [
  ...(process.platform === 'linux'
    ? [
        '--enable-unsafe-webgpu',
        '--enable-features=Vulkan',
        '--use-angle=vulkan',
        '--disable-vulkan-surface',
        '--ignore-gpu-blocklist',
      ]
    : []),
  ...(process.env.CHROME_SANDBOX === 'off' ? ['--no-sandbox'] : []),
];
