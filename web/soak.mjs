import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { openTab, wait } from './tab.mjs';

const minutes = Number(process.argv[2] ?? 30);
const report = process.argv[3];
if (!(minutes > 0)) throw Error('usage: WORLD=<place> node soak.mjs [minutes] [report.json]');

const meter = `(() => {
  let last;
  window.soak = { gaps: [] };
  const frame = (now) => {
    if (last !== undefined) window.soak.gaps.push(now - last);
    last = now;
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
})()`;

function megabytes(root) {
  if (process.platform !== 'linux') return null;
  const parents = new Map();
  for (const pid of readdirSync('/proc').filter((name) => /^\d+$/.test(name))) {
    try {
      const stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
      parents.set(Number(pid), Number(stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1]));
    } catch {}
  }
  const family = new Set([root]);
  for (let before = 0; before !== family.size; ) {
    before = family.size;
    for (const [pid, parent] of parents) if (family.has(parent)) family.add(pid);
  }
  let kilobytes = 0;
  for (const pid of family) {
    try {
      kilobytes += Number(
        /^Pss:\s+(\d+)/m.exec(readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8'))[1],
      );
    } catch {}
  }
  return Math.round(kilobytes / 1024);
}

const at = (sorted, share) =>
  sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))];

const tab = await openTab({ focused: true, early: [meter] });
let crashed = false;
const samples = [];
try {
  await tab.firstFrame();
  const readyMs = Math.round(await tab.playable());
  const key = (type, code, name, windowsVirtualKeyCode) =>
    tab.send('Input.dispatchKeyEvent', { type, code, key: name, windowsVirtualKeyCode });
  const hold = async (code, name, number, ms) => {
    await key('keyDown', code, name, number);
    await wait(ms);
    await key('keyUp', code, name, number);
  };
  const mouse = (type, x, more = {}) =>
    tab.send('Input.dispatchMouseEvent', { type, x, y: 400, ...more });
  const turn = async () => {
    await mouse('mousePressed', 640, { button: 'right', buttons: 2, clickCount: 1 });
    for (let i = 1; i <= 20; i++) {
      await mouse('mouseMoved', 640 + 12 * i, { button: 'right', buttons: 2 });
      await wait(16);
    }
    await mouse('mouseReleased', 880, { button: 'right', clickCount: 1 });
  };
  await tab.read('window.soak.gaps.length = 0');
  const began = Date.now();
  while (Date.now() - began < minutes * 60000) {
    await hold('KeyW', 'w', 87, 5000);
    await hold('Space', ' ', 32, 200);
    await turn();
    await hold('KeyD', 'd', 68, 2000);
    const gaps = (await tab.read('window.soak.gaps.splice(0)')).sort((a, b) => a - b);
    const picture = await tab.picture();
    const sample = {
      second: Math.round((Date.now() - began) / 1000),
      fps: Math.round((gaps.length / gaps.reduce((sum, gap) => sum + gap, 0)) * 1000),
      p50: Math.round(at(gaps, 0.5) * 10) / 10,
      p99: Math.round(at(gaps, 0.99) * 10) / 10,
      worst: Math.round(gaps.at(-1)),
      megabytes: megabytes(tab.chromePid),
      picture: picture[1],
    };
    samples.push(sample);
    if ((await tab.read('document.getElementById("out").textContent')).includes('failure'))
      throw Error('the page reported a failure');
    if (samples.length % 6 === 1) console.log(JSON.stringify(sample));
  }
  const pictures = new Set(samples.map((sample) => sample.picture)).size;
  const third = Math.ceil(samples.length / 3);
  const middle = (part, field) =>
    at(
      part.map((sample) => sample[field]).sort((a, b) => a - b),
      0.5,
    );
  const summary = {
    minutes,
    readyMs,
    samples: samples.length,
    pictures,
    fps: [middle(samples.slice(0, third), 'fps'), middle(samples.slice(-third), 'fps')],
    p99: [middle(samples.slice(0, third), 'p99'), middle(samples.slice(-third), 'p99')],
    megabytes: [
      middle(samples.slice(0, third), 'megabytes'),
      middle(samples.slice(-third), 'megabytes'),
    ],
    complaints: [...new Set(tab.complaints)],
  };
  console.log(JSON.stringify(summary, null, 1));
  if (report) writeFileSync(report, JSON.stringify({ summary, samples }));
  if (pictures < samples.length / 2) throw Error('the picture stopped changing');
} catch (error) {
  crashed = true;
  console.error(`soak failed after ${samples.at(-1)?.second ?? 0} seconds: ${error.message}`);
  console.error(tab.complaints.slice(-5).join('\n'));
} finally {
  await tab.close();
}
process.exit(crashed ? 1 : 0);
