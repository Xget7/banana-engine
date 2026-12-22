import { build } from 'esbuild';

// Keep the editor and React on the same origin as the game. No source or keys from the adapter.
export async function bundleEditor(connected) {
  const { outputFiles } = await build({
    absWorkingDir: import.meta.dirname,
    entryPoints: ['../interview/ui.jsx'],
    format: 'esm',
    jsx: 'automatic',
    bundle: true,
    minify: true,
    write: false,
    define: { 'process.env.NODE_ENV': '"production"', CONTROL_CONNECTED: String(!!connected) },
  });
  return outputFiles[0].text;
}
