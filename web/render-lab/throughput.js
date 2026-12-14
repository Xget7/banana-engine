// Bound outstanding submissions like the interactive renderer. Whole-window
// elapsed time includes the final drain. This is offscreen render throughput,
// independent of display refresh, compositor pacing and simulation.
export async function throughput(count, draw, fence, now = () => performance.now()) {
  const pending = [];
  const rows = [];
  const start = now();
  for (let index = 0; index < count; index++) {
    const from = now();
    draw(index);
    const sent = now();
    const row = { index, submit: sent - from };
    rows.push(row);
    pending.push(
      fence().then(() => {
        row.latency = now() - from;
      }),
    );
    if (pending.length === 2) await pending.shift();
  }
  await Promise.all(pending);
  const elapsed = now() - start;
  return { rows, elapsed, framesPerSecond: (count * 1000) / elapsed };
}
