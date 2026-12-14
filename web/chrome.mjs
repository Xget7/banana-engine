// The Chrome the tests drive (run.mjs, tab.mjs). CHROME names its program; Google Chrome's usual place on macOS otherwise.
export const chromePath =
  process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
// On Linux the full Chrome run headless composites in software and keeps WebGPU in its readback mode: the WebGPU canvas
// never reaches a screenshot or a 2D canvas, and the tests that look at the picture fail with a blank one. Chrome for
// Testing's headless shell composites on the GPU there, so the tests take that.
if (process.platform === 'linux' && !chromePath.endsWith('chrome-headless-shell'))
  throw new Error(
    `CHROME names ${chromePath}; on Linux the tests need Chrome for Testing's chrome-headless-shell (web/chrome.mjs says why)`,
  );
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
