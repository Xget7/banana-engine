import { createHash } from 'node:crypto';
import { parse } from 'node:path';
import { build } from 'esbuild';

// Keep the editor and React on the same origin as the game. No source or keys from the adapter.
export async function bundleEditor(connected, world = '') {
  const { outputFiles } = await build({
    absWorkingDir: import.meta.dirname,
    entryPoints: ['../interview/ui.jsx'],
    format: 'esm',
    jsx: 'automatic',
    bundle: true,
    minify: true,
    write: false,
    define: {
      'process.env.NODE_ENV': '"production"',
      CONTROL_CONNECTED: String(!!connected),
      WORLD_NAME: JSON.stringify(connected ? parse(world).name : ''),
      RETRY_WORLD: JSON.stringify(
        createHash('sha256')
          .update(connected ? world : '')
          .digest('hex'),
      ),
    },
  });
  return outputFiles[0].text;
}
