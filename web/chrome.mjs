// The Chrome the tests drive (run.mjs, tab.mjs). CHROME names its program; Google Chrome's usual place on macOS otherwise.
// On Linux the full Chrome run headless composites in software and keeps WebGPU in its readback mode: the WebGPU canvas
// never reaches a screenshot or a 2D canvas, and the tests that look at the picture fail with a blank one. Chrome for
// Testing's headless shell composites on the GPU there, so CHROME names the shell. The shell, though, reports the
// held mouse's return to where it was held as a move of its own, undoing every move: a run that holds the mouse
// sets HELD_MOUSE=1 and takes the full Chrome of the same version, which CHROME_FULL names.
export function chromePath() {
  const full = process.platform === 'linux' && process.env.HELD_MOUSE === '1';
  const variable = full ? 'CHROME_FULL' : 'CHROME';
  const path =
    process.env[variable] || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
  if (
    process.platform === 'linux' &&
    (!process.env[variable] || path.endsWith('chrome-headless-shell') === full)
  )
    throw new Error(
      `${variable} names ${process.env[variable] || 'nothing'}; on Linux ` +
        (full
          ? 'a run that holds the mouse needs the full Chrome'
          : "the tests need Chrome for Testing's chrome-headless-shell") +
        ' (web/chrome.mjs says why)',
    );
  return path;
}
// Linux Chrome keeps WebGPU behind flags, and a headless one has no window surface for Vulkan to draw to.
// CHROME_SANDBOX=off runs it without its sandbox, for a Chrome that cannot make one (Chrome for Testing on
// Ubuntu, whose AppArmor refuses it the namespaces); the tests' pages are only the local server's.
export const chromeFlags = [
  '--mute-audio',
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
