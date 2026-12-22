import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';

const script = join(import.meta.dirname, 'checkout.mjs');
const identity = {
  GIT_AUTHOR_NAME: 'Test',
  GIT_AUTHOR_EMAIL: 'test@example.invalid',
  GIT_COMMITTER_NAME: 'Test',
  GIT_COMMITTER_EMAIL: 'test@example.invalid',
  GIT_CONFIG_GLOBAL: '/dev/null',
};
const env = { ...process.env, ...identity };
delete env.BANANA_CHECKOUTS;

function git(cwd, ...args) {
  const result = spawnSync('git', ['-C', cwd, ...args], { encoding: 'utf8', env });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}

function fixture(t) {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), 'checkout-test-')));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const source = join(dir, 'repo');
  const root = join(dir, 'copies');
  mkdirSync(source);
  git(source, 'init', '--quiet', '--initial-branch=main');
  writeFileSync(join(source, '.gitignore'), 'target/\n');
  writeFileSync(join(source, 'file'), 'committed\n');
  git(source, 'add', '--all');
  git(source, 'commit', '--quiet', '-m', 'first');
  const cli = (...args) =>
    spawnSync(process.execPath, [script, ...args], { cwd: source, env, encoding: 'utf8' });
  const sh = (code) => cli('run', '--root', root, '--', 'sh', '-c', code);
  const copies = () => (existsSync(root) ? readdirSync(root) : []);
  const registered = () => cli('list').stdout.trim().split('\n').filter(Boolean);
  const branches = () => git(source, 'branch', '--list', 'agent-checkout/*');
  return { dir, source, root, cli, sh, copies, registered, branches };
}

async function until(condition) {
  for (let attempt = 0; attempt < 200; attempt++) {
    if (condition()) return;
    await sleep(50);
  }
  assert.fail('condition not reached');
}

function assertGone({ copies, registered, branches }) {
  assert.deepEqual(copies(), []);
  assert.deepEqual(registered(), []);
  assert.equal(branches(), '');
}

function assertKept(f, result, reason) {
  assert.match(result.stderr, reason);
  assert.equal(f.copies().length, 1);
  assert.equal(f.registered().length, 1);
}

test('removes the checkout when its command succeeds or fails', (t) => {
  const f = fixture(t);
  assert.equal(f.sh('test -f file').status, 0);
  assertGone(f);
  assert.equal(f.sh('mkdir target && touch target/built && exit 7').status, 7);
  assertGone(f);
});

test('removes the checkout when the command cannot start', (t) => {
  const f = fixture(t);
  assert.notEqual(f.cli('run', '--root', f.root, '--', 'no-such-command-here').status, 0);
  assertGone(f);
});

test('snapshots uncommitted files and leaves the source index and files alone', (t) => {
  const f = fixture(t);
  writeFileSync(join(f.source, 'file'), 'edited\n');
  writeFileSync(join(f.source, 'staged'), 'staged\n');
  git(f.source, 'add', 'staged');
  writeFileSync(join(f.source, 'untracked'), 'new\n');
  const index = readFileSync(join(f.source, '.git/index'));
  const head = git(f.source, 'rev-parse', 'HEAD');
  const out = join(f.dir, 'seen');
  assert.equal(f.sh(`cat file staged untracked > ${out} && git status --porcelain`).status, 0);
  assert.equal(readFileSync(out, 'utf8'), 'edited\nstaged\nnew\n');
  assert.deepEqual(readFileSync(join(f.source, '.git/index')), index);
  assert.equal(git(f.source, 'rev-parse', 'HEAD'), head);
  assertGone(f);
});

test('keeps a checkout with uncommitted files and says why', (t) => {
  for (const change of ['echo more >> file', 'touch new', 'echo x > new && git add new']) {
    const f = fixture(t);
    const result = f.sh(change);
    assert.equal(result.status, 1);
    assertKept(f, result, /kept .*uncommitted files/s);
    assert.match(f.cli('prune').stdout, /uncommitted files/);
    assert.equal(f.copies().length, 1);
  }
});

test('keeps commits that are on no other branch until another branch has them', (t) => {
  const f = fixture(t);
  const result = f.sh('echo work >> file && git commit --quiet -am work');
  assertKept(f, result, /1 commit\(s\) on no other branch/);
  git(f.source, 'branch', 'saved', f.branches().replace(/^[*+ ]+/, ''));
  assert.match(f.cli('prune').stdout, /removed/);
  assertGone(f);
  assert.equal(git(f.source, 'show', 'saved:file'), 'committed\nwork');
});

test('keeps commits made on a detached head', (t) => {
  const f = fixture(t);
  const result = f.sh('git checkout --quiet --detach && git commit --quiet --allow-empty -m work');
  assertKept(f, result, /1 commit\(s\) on no other branch/);
});

test('keeps commits on top of a snapshot and a checkout made from another checkout', (t) => {
  const f = fixture(t);
  writeFileSync(join(f.source, 'file'), 'edited\n');
  const result = f.sh('git commit --quiet --allow-empty -m work');
  assertKept(f, result, /1 commit\(s\) on no other branch/);
});

test('refuses checkouts it did not create', (t) => {
  const f = fixture(t);
  const other = join(f.dir, 'manual');
  git(f.source, 'worktree', 'add', '--quiet', '--detach', other);
  for (const id of [other, '0123456789ab', '../../x']) {
    const result = f.cli('remove', id);
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /not a checkout this tool created/);
  }
  assert.equal(f.cli('prune').status, 0);
  assert.ok(existsSync(join(other, 'file')));
});

test('refuses a different checkout that took the place of its own', (t) => {
  const f = fixture(t);
  f.sh('touch keep');
  const [name] = f.copies();
  const path = join(f.root, name);
  git(f.source, 'worktree', 'remove', '--force', path);
  git(f.source, 'worktree', 'add', '--quiet', '--detach', path);
  assert.match(f.cli('prune').stdout, /not the checkout this tool created/);
  assert.ok(existsSync(join(path, 'file')));
});

test('removes the checkout when the tool is interrupted', async (t) => {
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
    const f = fixture(t);
    const ready = join(f.dir, 'ready');
    const tool = spawn(
      process.execPath,
      [script, 'run', '--root', f.root, '--', 'sh', '-c', `touch ${ready} && exec sleep 30`],
      { cwd: f.source, env, stdio: 'ignore' },
    );
    const exit = new Promise((done) => tool.on('exit', done));
    await until(() => existsSync(ready));
    tool.kill(signal);
    assert.equal(await exit, 1);
    assertGone(f);
  }
});

test('lists and prunes a checkout whose tool was killed, once its command ends', async (t) => {
  const f = fixture(t);
  const ready = join(f.dir, 'ready');
  const tool = spawn(
    process.execPath,
    [script, 'run', '--root', f.root, '--', 'sh', '-c', `echo $$ > ${ready} && exec sleep 30`],
    { cwd: f.source, env, stdio: 'ignore' },
  );
  await until(() => existsSync(ready) && readFileSync(ready, 'utf8').endsWith('\n'));
  const exit = new Promise((done) => tool.on('exit', done));
  const records = join(f.source, '.git/agent-checkouts');
  await until(() =>
    readdirSync(records).some(
      (name) =>
        name.endsWith('.json') && readFileSync(join(records, name), 'utf8').includes('"child"'),
    ),
  );
  tool.kill('SIGKILL');
  await exit;
  assert.match(f.registered()[0], /in use$/);
  f.cli('prune');
  assert.equal(f.copies().length, 1);
  process.kill(Number(readFileSync(ready, 'utf8')), 'SIGKILL');
  await until(() => /abandoned$/.test(f.registered()[0]));
  assert.match(f.cli('prune').stdout, /removed/);
  assertGone(f);
});

test('create removes the checkout when its owner ends', async (t) => {
  const f = fixture(t);
  const owner = spawn('sleep', ['30'], { stdio: 'ignore' });
  t.after(() => owner.kill('SIGKILL'));
  const result = f.cli('create', '--root', f.root, '--owner', String(owner.pid));
  assert.equal(result.status, 0, result.stderr);
  assert.ok(existsSync(join(result.stdout.trim(), 'file')));
  const [id] = f.registered()[0].split(' ');
  assert.match(f.cli('remove', id).stderr, /owner is still running/);
  owner.kill('SIGKILL');
  await until(() => f.copies().length === 0);
  await until(() => f.registered().length === 0);
  assertGone(f);
});
