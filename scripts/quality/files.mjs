import { execFileSync } from 'node:child_process';

export function git(...args) {
  return execFileSync('git', args, { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
}

export function owner(path) {
  if (/^(?:engine|web)\//.test(path)) return 'engine';
  if (path.startsWith('player/')) return 'editor';
}

export function checkScope(args) {
  const flag = args.find((arg) => arg.startsWith('--scope='));
  if (!flag) return;
  const scope = flag.slice('--scope='.length);
  if (!['engine', 'editor'].includes(scope)) throw Error('Unknown check scope ' + scope);
  return scope;
}

export function source(path) {
  return (
    !/^(engine\/rook|web\/vendor|parity\/[^/]+|\.claude\/worktrees)\//.test(path) &&
    !path.endsWith('package-lock.json') &&
    (/\.(?:[cm]?js|tsx?|jsx|css|html|json|md|luau|rs|py|sh|toml)$/.test(path) ||
      path.startsWith('scripts/hooks/'))
  );
}

export function files(staged = false, scope) {
  const options = staged ? [] : ['--others', '--exclude-standard'];
  return git('ls-files', '-z', '--cached', ...options, '--', ':!engine/rook', ':!web/vendor')
    .split('\0')
    .filter((file) => source(file) && (!scope || owner(file) === scope));
}
