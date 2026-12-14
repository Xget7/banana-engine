// Reuse the web lab's tab harness, but launch this player's run.mjs.
import {fileURLToPath} from 'node:url';
export {openTab,wait} from '../web/tab.mjs';
process.chdir(fileURLToPath(new URL('.',import.meta.url)));
