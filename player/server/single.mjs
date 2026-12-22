import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const patience = 5000;

function started(pid) {
  try {
    return execFileSync('ps', ['-o', 'lstart=', '-p', String(pid)], {
      encoding: 'utf8',
      env: { ...process.env, LC_ALL: 'C' },
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
  } catch {
    return '';
  }
}

function read(file) {
  try {
    const editor = JSON.parse(readFileSync(file, 'utf8'));
    if (
      Number.isSafeInteger(editor?.pid) &&
      editor.pid > 1 &&
      typeof editor.started === 'string' &&
      editor.started
    )
      return editor;
  } catch {}
}

const alive = (editor) => started(editor.pid) === editor.started;

function signal(editor, name) {
  try {
    process.kill(editor.pid, name);
  } catch (error) {
    if (error.code !== 'ESRCH') throw error;
  }
}

async function stop(editor) {
  signal(editor, 'SIGTERM');
  for (const end = Date.now() + patience; alive(editor); await wait(50)) {
    if (Date.now() < end) continue;
    signal(editor, 'SIGKILL');
    return;
  }
}

export async function onlyEditor(
  file = process.env.EDITOR_RECORD ||
    fileURLToPath(new URL('../../out/editor.json', import.meta.url)),
) {
  const record = resolve(file);
  const previous = read(record);
  if (previous && previous.pid !== process.pid && alive(previous)) {
    console.error('Replacing the running editor, process ' + previous.pid);
    await stop(previous);
  }
  mkdirSync(dirname(record), { recursive: true });
  const draft = record + '.' + process.pid;
  writeFileSync(draft, JSON.stringify({ pid: process.pid, started: started(process.pid) }));
  renameSync(draft, record);
  return () => {
    if (read(record)?.pid === process.pid) rmSync(record, { force: true });
  };
}
