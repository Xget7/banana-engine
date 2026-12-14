// Overlap loopback HTTP, decompression and digest work with setup only. Keep
// application order and the original fence schedule, even for outsize packets.
export async function* preload(entries, start, end, read, width = 4, limit = 64 * 1024 * 1024) {
  const waiting = [];
  let bytes = 0;
  let next = start;
  while (next < end || waiting.length) {
    while (next < end && waiting.length < width) {
      const size = entries[next][1];
      if (!Number.isSafeInteger(size) || size <= 0) throw Error('invalid packet size');
      if (waiting.length && bytes + size > limit) break;
      bytes += size;
      // Attach the rejection handler immediately. A later read may fail first.
      waiting.push(
        read(next++).then(
          (data) => ({ data }),
          (error) => ({ error }),
        ),
      );
    }
    const response = await waiting.shift();
    if ('error' in response) throw response.error;
    bytes -= response.data.length;
    yield response.data;
  }
}
