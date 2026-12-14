// Local Rook client packages. This module does not need the relay or any credentials.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve, sep } from 'node:path';

const packages = resolve(
  process.env.ROBLOX_PACKAGES ||
    join(homedir(), 'Library/Application Support/Rook/content/packages'),
);
/** Every file under the packages folder as [path, bytes], paths with forward slashes. */
export function packageIndex() {
  const out = [];
  const walk = (dir, prefix) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const at = join(dir, entry.name),
        name = prefix + entry.name;
      if (entry.isDirectory()) walk(at, name + '/');
      else if (entry.isFile()) out.push([name, statSync(at).size]);
    }
  };
  if (existsSync(packages)) walk(packages, '');
  return out;
}

/** A package file's bytes, or nothing for a path outside the folder or not there. */
export function packageFile(path) {
  const at = resolve(packages, path);
  if (!at.startsWith(packages + sep)) return;
  try {
    return readFileSync(at);
  } catch {}
}
