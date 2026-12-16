import { collectFailures } from './failures.js';
import { loading } from './loading.js';

const post = async (name, body) => {
  const r = await fetch('tape/' + name, { method: 'POST', body });
  if (!r.ok) throw Error('capture ' + name + ' ' + r.status + ' ' + (await r.text()));
};
export async function run() {
  const worker = new Worker('worker.js');
  const size = [1280, 812],
    warm = 12,
    samples = 72;
  const gate = loading();
  const clock = {};
  const jobs = window.traceFailures ? [] : undefined;
  let frames = 0,
    step = 0,
    atStart,
    prelude = null;
  return new Promise((resolve, reject) => {
    worker.onerror = (e) => reject(Error(e.message));
    worker.onmessage = async ({ data }) => {
      try {
        if (data.failure) throw Error(data.failure);
        if (jobs) collectFailures(jobs, data.host, frames, data.content.failed);
        await post(frames++, data.buffer);
        const ready = gate.submitted(performance.now(), step, data.content, [...data.ms, 0]);
        // A place can enqueue more content after entry. Give it ten simulated
        // seconds without a new job before beginning the optional settled run.
        if (window.observeContent && prelude === null) {
          window.observeContent(clock, gate.status, step);
          if (clock.idleSince != null && step - clock.idleSince >= 600) {
            prelude = frames;
            atStart = data.content;
          }
        } else if (ready) {
          prelude = frames;
          atStart = gate.status.atReady;
        }
        if (prelude !== null) {
          const i = frames - prelude;
          if (i === warm + samples) {
            worker.terminate();
            const meta = {
              jobs,
              size,
              frames,
              prelude,
              warm,
              samples,
              startStep: step - i,
              content: data.content,
              atStart,
            };
            await post('finish', JSON.stringify(meta));
            resolve(meta);
            return;
          }
          if (i === warm) worker.postMessage({ button: 3, down: true });
          if (i >= warm) worker.postMessage({ motion: [i < warm + samples / 2 ? 4 : -4, 0] });
        }
        const advance = prelude === null ? 4 : 1;
        step += advance;
        worker.postMessage({ advance });
      } catch (e) {
        worker.terminate();
        reject(e);
      }
    };
    worker.postMessage({ query: '?play', view: size, density: 1, foreground: true });
  });
}
