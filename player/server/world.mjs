import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// Resolve before the test runner changes directories. Private places stay local.
export const world = process.env.WORLD
  ? resolve(process.env.WORLD)
  : fileURLToPath(new URL('../../fixtures/clearview.rbxl', import.meta.url));
