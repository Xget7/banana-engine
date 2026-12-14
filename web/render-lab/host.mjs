import { execFileSync } from 'node:child_process';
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

export async function quiet() {
  const start = performance.now();
  while (processes().some((row) => row[4])) {
    if (performance.now() - start > 300000) throw Error('headless browser still busy');
    await delay(1000);
  }
  return performance.now() - start;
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
