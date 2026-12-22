import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';

const usage = `Usage:
  node scripts/checkout.mjs run [--from DIR] [--root DIR] -- COMMAND...
  node scripts/checkout.mjs create --owner PID [--from DIR] [--root DIR]
  node scripts/checkout.mjs list [--from DIR]
  node scripts/checkout.mjs remove ID [--from DIR]
  node scripts/checkout.mjs prune [--from DIR]`;

const targets = ['engine/rook/target', 'web/host/target', 'web/draw/target'];
const signals = ['SIGINT', 'SIGTERM', 'SIGHUP'];

class Refusal extends Error {}

function git(cwd, args, env) {
  const result = spawnSync('git', ['-C', cwd, ...args], {
    encoding: 'utf8',
    env: { ...process.env, ...env },
    maxBuffer: 1 << 28,
  });
  if (result.status !== 0)
    throw Error(`git ${args.join(' ')}: ${result.error?.message ?? result.stderr.trim()}`);
  return result.stdout.trim();
}

const common = (cwd) => resolve(cwd, git(cwd, ['rev-parse', '--git-common-dir']));
const registry = (repo) => join(repo, 'agent-checkouts');
const recordPath = (repo, id) => join(registry(repo), `${id}.json`);

function save(record) {
  mkdirSync(registry(record.repo), { recursive: true });
  const path = recordPath(record.repo, record.id);
  writeFileSync(`${path}.tmp`, `${JSON.stringify(record, null, 2)}\n`);
  renameSync(`${path}.tmp`, path);
}

function load(repo, id) {
  if (!/^[0-9a-f]{12}$/.test(id) || !existsSync(recordPath(repo, id)))
    throw new Refusal(`${id} is not a checkout this tool created`);
  return JSON.parse(readFileSync(recordPath(repo, id), 'utf8'));
}

function records(repo) {
  if (!existsSync(registry(repo))) return [];
  return readdirSync(registry(repo))
    .filter((name) => name.endsWith('.json'))
    .map((name) => load(repo, name.slice(0, -5)));
}

function started(pid) {
  const result = spawnSync('ps', ['-o', 'stat=,lstart=', '-p', String(pid)], {
    encoding: 'utf8',
    env: { ...process.env, LC_ALL: 'C' },
  });
  const [state = '', ...time] = result.stdout.trim().split(/\s+/);
  return state.startsWith('Z') ? '' : time.join(' ');
}

const alive = (process) => !!process?.start && started(process.pid) === process.start;
const busy = (record) =>
  alive(record.owner) || alive(record.child) || (!record.ready && alive(record.creator));

function snapshot(source) {
  const head = git(source, ['rev-parse', 'HEAD']);
  if (!git(source, ['status', '--porcelain', '--untracked-files=all'])) return head;
  const scratch = mkdtempSync(join(tmpdir(), 'checkout-index-'));
  try {
    const env = { GIT_INDEX_FILE: join(scratch, 'index') };
    git(source, ['read-tree', head], env);
    git(source, ['add', '--all'], env);
    const tree = git(source, ['write-tree'], env);
    return git(source, ['commit-tree', tree, '-p', head, '-m', 'Snapshot for an agent checkout']);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function cloneTarget(source, path) {
  if (!existsSync(source)) return 'absent';
  mkdirSync(dirname(path), { recursive: true });
  const flags = process.platform === 'darwin' ? ['-c', '-a'] : ['-a', '--reflink=always'];
  if (spawnSync('cp', [...flags, source, path], { stdio: 'ignore' }).status === 0) return 'cloned';
  rmSync(path, { recursive: true, force: true });
  return 'fresh';
}

export function create({ from, root, owner }) {
  const source = git(resolve(from), ['rev-parse', '--show-toplevel']);
  const repo = common(source);
  const start = started(owner);
  if (!start) throw new Refusal(`owner process ${owner} is not running`);
  const id = randomBytes(6).toString('hex');
  const parent = resolve(
    root ?? process.env.BANANA_CHECKOUTS ?? join(dirname(dirname(repo)), 'agent-checkouts'),
  );
  mkdirSync(parent, { recursive: true });
  const record = {
    id,
    repo,
    path: join(realpathSync(parent), `${basename(dirname(repo))}-${id}`),
    branch: `agent-checkout/${id}`,
    owner: { pid: owner, start },
    creator: { pid: process.pid, start: started(process.pid) },
    snapshot: '',
    ready: false,
  };
  if (existsSync(record.path)) throw new Refusal(`${record.path} already exists`);
  save(record);
  try {
    const head = git(source, ['rev-parse', 'HEAD']);
    const base = snapshot(source);
    if (base !== head) record.snapshot = base;
    save(record);
    git(source, ['worktree', 'add', '--quiet', '-b', record.branch, record.path, base]);
    const admin = resolve(record.path, git(record.path, ['rev-parse', '--git-dir']));
    writeFileSync(join(admin, 'agent-checkout'), id);
    for (const target of targets) {
      const result = cloneTarget(join(source, target), join(record.path, target));
      if (result !== 'absent') console.error(`${target}: ${result}`);
    }
    record.ready = true;
    save(record);
    return record;
  } catch (error) {
    discard(record);
    throw error;
  }
}

function branchTip(record) {
  const ref = `refs/heads/${record.branch}`;
  return git(record.repo, ['for-each-ref', '--format=%(objectname)', ref]);
}

function forget(record, tip) {
  if (tip) git(record.repo, ['update-ref', '-d', `refs/heads/${record.branch}`, tip]);
  rmSync(recordPath(record.repo, record.id), { force: true });
}

function owned(record) {
  try {
    const admin = resolve(record.path, git(record.path, ['rev-parse', '--git-dir']));
    return (
      realpathSync(git(record.path, ['rev-parse', '--show-toplevel'])) === record.path &&
      common(record.path) === record.repo &&
      readFileSync(join(admin, 'agent-checkout'), 'utf8') === record.id
    );
  } catch {
    return false;
  }
}

function discard(record) {
  if (existsSync(record.path)) {
    const listed = git(record.repo, ['worktree', 'list', '--porcelain']).split('\n');
    if (listed.includes(`worktree ${record.path}`))
      git(record.repo, ['worktree', 'remove', '--force', record.path]);
    else rmSync(record.path, { recursive: true, force: true });
  }
  git(record.repo, ['worktree', 'prune']);
  forget(record, branchTip(record));
}

function unpublished(record, cwd, tips) {
  if (!tips.length) return [];
  const others = [`--exclude=${record.branch}`, '--branches', '--remotes'];
  return git(cwd, ['rev-list', ...tips, '--not', ...others])
    .split('\n')
    .filter((commit) => commit && commit !== record.snapshot);
}

export function blocker(record) {
  const tip = branchTip(record);
  const present = existsSync(record.path);
  if (present && !owned(record))
    return `${record.path} is not the checkout this tool created at that path`;
  if (present) {
    const changed = git(record.path, ['status', '--porcelain', '--untracked-files=all']);
    if (changed) return `uncommitted files:\n${changed}`;
  }
  const tips = [tip, present ? git(record.path, ['rev-parse', 'HEAD']) : ''].filter(Boolean);
  const commits = unpublished(record, present ? record.path : record.repo, tips);
  if (commits.length)
    return `${commits.length} commit(s) on no other branch, newest ${commits[0].slice(0, 12)}`;
  return '';
}

export function remove(record) {
  if (!record.ready) {
    discard(record);
    return;
  }
  const reason = blocker(record);
  if (reason) throw new Refusal(`kept ${record.path}: ${reason}`);
  const tip = branchTip(record);
  if (existsSync(record.path)) git(record.repo, ['worktree', 'remove', record.path]);
  else git(record.repo, ['worktree', 'prune']);
  forget(record, tip);
}

async function run(options, command) {
  let received = '';
  let child;
  const relay = (signal) => {
    received = signal;
    child?.kill(signal);
  };
  for (const signal of signals) process.on(signal, relay);
  const record = create({ ...options, owner: process.pid });
  console.error(`checkout ${record.id}: ${record.path}`);
  let code = 1;
  try {
    if (!received)
      code = await new Promise((done, fail) => {
        child = spawn(command[0], command.slice(1), {
          cwd: record.path,
          stdio: 'inherit',
          env: { ...process.env, BANANA_CHECKOUT: record.path },
        });
        record.child = { pid: child.pid, start: started(child.pid) };
        save(record);
        child.on('error', fail);
        child.on('exit', (status, signal) => done(signal ? 1 : status));
      });
  } finally {
    try {
      remove(record);
    } catch (error) {
      console.error(error.message);
      code ||= 1;
    }
  }
  return received ? 1 : code;
}

function watch(repo, id) {
  for (const signal of signals) process.on(signal, () => {});
  const timer = setInterval(() => {
    if (!existsSync(recordPath(repo, id))) return clearInterval(timer);
    const record = load(repo, id);
    if (alive(record.owner)) return;
    clearInterval(timer);
    try {
      remove(record);
    } catch (error) {
      console.error(error.message);
    }
  }, 500);
}

function describe(record) {
  if (busy(record)) return 'in use';
  if (!record.ready) return 'abandoned';
  const reason = blocker(record);
  return reason ? `abandoned, kept: ${reason.replace(/\n\s*/g, '; ')}` : 'abandoned';
}

function prune(repo) {
  for (const record of records(repo)) {
    if (busy(record)) continue;
    try {
      remove(record);
      console.log(`${record.id} removed ${record.path}`);
    } catch (error) {
      console.log(`${record.id} ${error.message}`);
    }
  }
}

function parse(args) {
  const split = args.indexOf('--');
  const words = split < 0 ? args : args.slice(0, split);
  const command = split < 0 ? [] : args.slice(split + 1);
  const options = { from: process.cwd() };
  const rest = [];
  for (let index = 0; index < words.length; index++) {
    const word = words[index];
    if (!word.startsWith('--')) rest.push(word);
    else if (['--from', '--root', '--owner'].includes(word) && words[index + 1])
      options[word.slice(2)] = words[++index];
    else throw new Refusal(usage);
  }
  return { options, rest, command };
}

async function main([verb, ...args]) {
  if (verb === 'watch') return watch(args[0], args[1]);
  const { options, rest, command } = parse(args);
  if (verb === 'run' && command.length) return run(options, command);
  if (verb === 'create' && Number(options.owner) > 0) {
    const record = create({ ...options, owner: Number(options.owner) });
    spawn(process.execPath, [import.meta.filename, 'watch', record.repo, record.id], {
      cwd: record.repo,
      detached: true,
      stdio: 'ignore',
    }).unref();
    console.log(record.path);
    return 0;
  }
  const repo = common(resolve(options.from));
  if (verb === 'list') {
    for (const record of records(repo))
      console.log(`${record.id} ${record.path} ${describe(record)}`);
    return 0;
  }
  if (verb === 'remove' && rest.length === 1) {
    const record = load(repo, rest[0]);
    if (busy(record)) throw new Refusal(`kept ${record.path}: its owner is still running`);
    remove(record);
    console.log(`${record.id} removed ${record.path}`);
    return 0;
  }
  if (verb === 'prune') {
    prune(repo);
    return 0;
  }
  throw new Refusal(usage);
}

if (process.argv[1] && realpathSync(process.argv[1]) === import.meta.filename) {
  try {
    process.exitCode = await main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 2;
  }
}
