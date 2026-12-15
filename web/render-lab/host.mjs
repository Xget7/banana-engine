import { execFileSync } from 'node:child_process';
import { openSync } from 'node:fs';
import { setTimeout as delay } from 'node:timers/promises';

// Only persist aggregate resource use. Process command lines may contain private data.
export function processes() {
  return execFileSync('ps', ['-axo', 'pid=,ppid=,rss=,pcpu=,command='], {
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
  })
    .trim()
    .split('\n')
    .map((line) => {
      const [pid, ppid, rss, cpu] = line.trim().split(/\s+/, 4).map(Number);
      const headless =
        /^\s*\d+\s+\d+\s+\d+\s+[\d.]+\s+(?:\S+|\/Applications\/Google Chrome\.app\/Contents\/MacOS\/Google Chrome) --headless\b/.test(
          line,
        );
      return [pid, ppid, rss, cpu, headless];
    });
}

// Keep the reservation between tabs, including the gaps between controls.
// Like graphics-check.sh, let Python lock an inherited descriptor. The OS
// releases it when the benchmark exits, even if the process is killed.
export function tryReserve(fd) {
  const script = `import fcntl
try:
    fcntl.flock(3, fcntl.LOCK_EX | fcntl.LOCK_NB)
except BlockingIOError:
    print("busy")`;
  return (
    execFileSync('python3', ['-IS', '-c', script], {
      stdio: ['ignore', 'pipe', 'inherit', fd],
    }).length === 0
  );
}

let directory;
let reserved = false;

export async function quiet() {
  const start = performance.now();
  directory ??= openSync(new URL('.', import.meta.url), 'r');
  for (;;) {
    reserved ||= tryReserve(directory);
    if (reserved && !processes().some((row) => row[4])) return performance.now() - start;
    if (performance.now() - start > 300000) throw Error('headless browser still busy');
    await delay(1000);
  }
}

export function monitor(parent) {
  const rows = processes();
  const tree = new Set([parent]);
  let prev;
  do {
    prev = tree.size;
    for (const [pid, ppid] of rows) if (tree.has(ppid)) tree.add(pid);
  } while (prev !== tree.size);
  const otherBrowsers = [];
  let rssKiB = 0,
    cpuPct = 0,
    competing = false;
  for (const [pid, ppid, kb, pct, headless] of rows) {
    if (tree.has(pid)) {
      rssKiB += kb;
      cpuPct += pct;
    } else if (headless) {
      competing = true;
      otherBrowsers.push({ pid, ppid });
    }
  }
  return { rssKiB, cpuPct, competing, otherBrowsers };
}
