import { execFileSync } from 'node:child_process';
import { relative } from 'node:path';
import { checkScope, owner } from './files.mjs';

const manifests = {
  engine: [
    'engine/rook/Cargo.toml',
    'web/host/Cargo.toml',
    'web/draw/Cargo.toml',
    'web/lod-bake/Cargo.toml',
  ],
  editor: ['player/model-inspect/Cargo.toml'],
};

export function cargoIssues(packages) {
  const issues = [];
  for (const pkg of packages) {
    const file = relative(process.cwd(), pkg.manifest_path);
    const from = owner(file);
    for (const dep of pkg.dependencies) {
      if (!dep.path) continue;
      const target = relative(process.cwd(), dep.path);
      const to = owner(target);
      if (from && (from === to || (from === 'editor' && to === 'engine'))) continue;
      issues.push(file + ' cannot depend on ' + target);
    }
  }
  return issues;
}

if (import.meta.main) {
  const scope = checkScope(process.argv);
  for (const manifest of scope ? manifests[scope] : Object.values(manifests).flat()) {
    const metadata = JSON.parse(
      execFileSync(
        'cargo',
        [
          'metadata',
          '--locked',
          '--offline',
          '--no-deps',
          '--format-version',
          '1',
          '--manifest-path',
          manifest,
        ],
        { maxBuffer: 8 * 1024 * 1024 },
      ),
    );
    for (const issue of cargoIssues(metadata.packages)) {
      console.error(issue);
      process.exitCode = 1;
    }
  }
}
