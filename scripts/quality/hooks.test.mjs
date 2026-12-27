import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';

function repo(t) {
  const cwd = mkdtempSync(join(tmpdir(), 'banana-engine-check-'));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !key.startsWith('GIT_')),
  );
  function run(args, { input, status = 0, variables } = {}) {
    const result = spawnSync(args[0], args.slice(1), {
      cwd,
      env: { ...env, ...variables },
      encoding: 'utf8',
      input,
      timeout: 30000,
    });
    assert.equal(
      result.status,
      status,
      [args.join(' '), result.error, result.stdout, result.stderr].join('\n'),
    );
    return result.stdout;
  }
  const git = (...args) => run(['git', ...args]);
  const put = (name, text) => writeFileSync(join(cwd, name), text);
  const read = (name) => readFileSync(join(cwd, name), 'utf8');
  git('init', '-q');
  git('config', 'core.hooksPath', 'scripts/hooks');
  for (const file of ['scripts/quality', 'scripts/hooks', 'scripts/batch', 'biome.json'])
    cpSync(file, join(cwd, file), { recursive: true });
  symlinkSync(resolve('node_modules'), join(cwd, 'node_modules'), 'dir');
  mkdirSync(join(cwd, 'player/quests'), { recursive: true });
  mkdirSync(join(cwd, 'docs'));
  put('README.md', '[Index](docs/README.md)\n');
  put('AGENTS.md', '[Index](docs/README.md)\n');
  put('docs/README.md', '# Guides\n');
  put('.gitignore', 'node_modules/\n');
  put('player/quests/config.js', "import './types.js';\n");
  put('player/quests/types.js', 'export const base = 1;\n');
  git('add', '.');
  git(
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.invalid',
    'commit',
    '-qm',
    'Base',
    '--no-verify',
  );
  return { cwd, git, put, read, run };
}

test('commits never trigger a post-commit push', () => {
  assert(!existsSync('scripts/hooks/post-commit'));
});

test('commit hook fixes staged content, preserves unstaged hunks and checks the index', (t) => {
  const { git, put, read, run } = repo(t);
  const file = 'player/quests/types.js';
  const middle = Array.from({ length: 12 }, (_, i) => 'export const line' + i + ' = 1;\n').join('');
  const content = 'export const base=2\n' + middle;
  put(file, content + 'export const tail = 3;\n');
  git('add', file);
  put(file, content + 'export const tail = 4;\n');
  run(['git', 'hook', 'run', 'pre-commit']);
  const staged = git('show', ':' + file);
  assert.equal(staged, 'export const base = 2;\n' + middle + 'export const tail = 3;\n');
  assert.equal(read(file), staged.replace('tail = 3', 'tail = 4'));
  put(file, "import './config.js';\n");
  git('add', file);
  put(file, staged);
  run(['node', 'scripts/quality/audit.mjs', '--check', '--staged'], { status: 1 });
  put(file, 'export const base=JSON.parse(data).guess;\n');
  git('add', file);
  run(['git', 'hook', 'run', 'pre-commit'], { status: 1 });
  assert.match(git('show', ':' + file), /JSON.parse/);
  git('rm', '-fq', file);
  run(['node', 'scripts/quality/audit.mjs', '--check', '--staged'], { status: 1 });
});
test('turn fixes new edits only, never stages them and blocks a failure once', (t) => {
  const { git, put, read, run } = repo(t);
  const event = (name, status) =>
    run(['node', 'scripts/quality/turn.mjs'], {
      status,
      input: JSON.stringify({ session_id: 'turn/1', hook_event_name: name }),
    });
  const untouched = 'player/quests/config.js';
  const file = 'player/quests/types.js';
  put(untouched, "import './types.js'\n");
  event('UserPromptSubmit');
  put(file, 'export const base=5\n');
  event('Stop');
  assert.equal(read(file), 'export const base = 5;\n');
  assert.equal(read(untouched), "import './types.js'\n");
  assert.equal(git('diff', '--cached', '--name-only'), '');
  event('UserPromptSubmit');
  put(file, "import './config.js';\n");
  const failure = JSON.parse(event('Stop'));
  assert.equal(failure.decision, 'block');
  assert.match(failure.reason, /types cannot import/);
  event('Stop', 1);
  assert.equal(event('Stop'), '');
});

test('staged Markdown respects list indentation, links, code and fences', (t) => {
  const { put, git, run } = repo(t);
  const tail =
    'An example: `fn. Code` and [a link](https://example.test).\n\n~~~\ntext. Code\n~~~\n';
  put('guide.md', '1. Read this. Then test.\n' + tail);
  git('add', 'guide.md');
  run(['git', 'hook', 'run', 'pre-commit']);
  assert.equal(git('show', ':guide.md'), '1. Read this.\n   Then test.\n' + tail);
});

test('overlapping turns check without rewriting each other in either stop order', (t) => {
  const { git, put, read, run } = repo(t);
  const file = 'player/quests/types.js';
  const event = (id, name) =>
    run(['node', 'scripts/quality/turn.mjs'], {
      input: JSON.stringify({ session_id: id, hook_event_name: name }),
    });
  for (const order of [
    ['one', 'two'],
    ['two', 'one'],
  ]) {
    put(file, 'export const base = 1;\n');
    event('one', 'UserPromptSubmit');
    event('two', 'UserPromptSubmit');
    put(file, 'export const base=2\n');
    for (const id of order) {
      const result = event(id, 'Stop');
      assert.equal(read(file), 'export const base=2\n');
      assert.equal(JSON.parse(result).decision, 'block');
      put(file, 'export const base = 2;\n');
      assert.equal(event(id, 'Stop'), '');
      put(file, 'export const base=2\n');
    }
    assert.equal(git('diff', '--cached', '--name-only'), '');
  }
});

test('the guide hook checks staged links, incoming references and orphans independently of drafts', (t) => {
  const { git, put, run } = repo(t);
  const hook = ['git', 'hook', 'run', 'pre-commit'];
  put('docs/README.md', '[Topic](topic.md#setup)\n');
  put('docs/topic.md', '# Setup\n');
  git('add', 'docs/README.md');
  run(hook, { status: 1 });
  git('add', 'docs/topic.md');
  put('docs/topic.md', '# Renamed\n');
  put('docs/draft.md', 'Unrelated work\n');
  run(hook);
  git('add', 'docs/draft.md');
  run(hook, { status: 1 });
  git('rm', '--cached', '-q', 'docs/draft.md');
  git('add', 'docs/topic.md');
  run(hook, { status: 1 });
});

test('handoff checks committed changes even when the author skipped local hooks', (t) => {
  const { git, put, run } = repo(t);
  const base = git('rev-parse', 'HEAD').trim();
  const commit = (file, text, message) => {
    put(file, text);
    git('add', file);
    git(
      '-c',
      'user.name=Test',
      '-c',
      'user.email=test@example.invalid',
      'commit',
      '--no-verify',
      '-qm',
      message,
    );
  };
  const handoff = ['bash', 'scripts/batch/handoff.sh', '--quick', '.', base];
  commit('AGENTS.md', 'Guide\n', 'Update process');
  run(handoff);
  commit('player/quests/types.js', 'export const base = 2;\n', 'Change behavior');
  run(handoff, { status: 1 });
  commit('player/quests/types.js', '// note\n', 'Change behavior (BE-123)');
  run(handoff, { status: 1 });
  commit('player/quests/types.js', 'export const base = 3;\n', 'Fix behavior');
  run(handoff);
  commit('AGENTS.md', 'Updated guide\n', 'Update process\n\nReviewed-by: Test');
  run(handoff, { status: 1 });
});

test('only the batch publisher can send engine changes to GitHub main', (t) => {
  const { cwd, git, put, run } = repo(t);
  mkdirSync(join(cwd, 'web'));
  const commit = (file) => {
    put(file, 'text');
    git('add', file);
    git(
      '-c',
      'user.name=Test',
      '-c',
      'user.email=test@example.invalid',
      'commit',
      '--no-verify',
      '-qm',
      file,
    );
    return git('rev-parse', 'HEAD').trim();
  };
  const base = git('rev-parse', 'HEAD').trim();
  const editor = commit('player/note.txt');
  const engine = commit('web/note.txt');
  const hook = ['scripts/hooks/pre-push', 'origin', 'git@github.com:Xget7/banana-engine.git'];
  const push = (from, to) => `HEAD ${to} refs/heads/main ${from}\n`;
  run(hook, { input: push(base, editor) });
  run(hook, { input: push(editor, engine), status: 1 });
  run(hook, { input: push('0'.repeat(40), editor), status: 1 });
  run(hook, { input: push(editor, engine), status: 1, variables: { BANANA_PUBLISH: 'other' } });
  run(hook, { input: push(editor, engine), variables: { BANANA_PUBLISH: engine } });
});
