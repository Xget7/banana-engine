import {fileURLToPath} from 'node:url';
import {resolve} from 'node:path';

// Resolve before the test runner changes directories. Private places stay local.
export const world=process.env.WORLD ? resolve(process.env.WORLD)
  : fileURLToPath(new URL('../fixtures/clearview.rbxl',import.meta.url));
