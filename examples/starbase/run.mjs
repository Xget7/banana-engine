import { fileURLToPath } from 'node:url';

const here = (name) => fileURLToPath(new URL(name, import.meta.url));
process.env.ADDON = here('.');
process.env.WORLD = here('../catch.rbxlx');
process.env.ROBLOX_PACKAGES = here('packages');
process.env.PORT ||= '4173';
process.argv = [process.execPath, here('../../web/run.mjs'), 'play', '--serve'];
await import('../../web/run.mjs');
