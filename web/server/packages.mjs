// Local Rook client packages. This module does not need the relay or any credentials.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve, sep } from 'node:path';

const packages = resolve(
  process.env.ROBLOX_PACKAGES ||
    join(homedir(), 'Library/Application Support/Rook/content/packages'),
);
const needed = [
  'avatar',
  'ExtraContent/LuaPackages',
  'ExtraContent/models',
  'ExtraContent/textures',
  'PlatformContent/pc/textures',
  'sounds',
  'textures',
];
const patch = 'ExtraContent/models/DataModelPatch/DataModelPatch.rbxm';
const available = process.env.ROBLOX_PACKAGES
  ? existsSync(packages)
  : existsSync(join(packages, patch));
const studio =
  !available &&
  [join(homedir(), 'Applications'), '/Applications']
    .map((dir) => join(dir, 'RobloxStudio.app/Contents/Resources'))
    .find((root) => existsSync(join(root, patch)));
const mounts = studio
  ? [
      ...needed,
      'configs',
      'fonts',
      'models',
      'sky',
      'ExtraContent/translations',
      'PlatformContent/pc/fonts',
      'PlatformContent/pc/terrain',
      'PlatformContent/pc/shared_compression_dictionaries',
      'StudioContent/textures',
    ].map((name) => [name + '/', join(studio, name.includes('/') ? '' : 'content', name)])
  : [['', packages]];
function packagePath(path) {
  const mount = mounts.find(([prefix]) => path.startsWith(prefix));
  if (!mount) return;
  const [prefix, root] = mount;
  const at = resolve(root, path.slice(prefix.length));
  if (at === root || at.startsWith(root + sep)) return at;
}
const held = (folder) => {
  try {
    return readdirSync(packagePath(folder + '/')).length > 0;
  } catch {
    return false;
  }
};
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
  for (const [prefix, root] of mounts) if (existsSync(root)) walk(root, prefix);
  return out;
}

/** A package file's bytes, or nothing for a path outside the folder or not there. */
export function packageFile(path) {
  const at = packagePath(path);
  if (!at) return;
  try {
    return readFileSync(at);
  } catch {}
}

if (import.meta.main) {
  const missing = needed.filter((folder) => !held(folder));
  if (missing.length)
    console.error(
      `Content will fail to load. Client packages missing in ${studio || packages}: ${missing.join(', ')}`,
    );
}
