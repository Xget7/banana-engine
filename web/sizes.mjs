import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';

for (const path of process.argv.slice(2)) {
  const b = readFileSync(path);
  let pos = 8;
  function u() {
    let v = 0,
      shift = 0,
      x;
    do {
      x = b[pos++];
      v += (x & 127) * 2 ** shift;
      shift += 7;
    } while (x & 128);
    return v;
  }
  const parts = {};
  while (pos < b.length) {
    const id = b[pos++],
      n = u();
    const end = pos + n;
    const nameLength = id === 0 ? u() : 0;
    const key =
      id === 0
        ? 'custom:' + b.toString('utf8', pos, pos + nameLength)
        : [
            '',
            'type',
            'import',
            'function',
            'table',
            'memory',
            'global',
            'export',
            'start',
            'element',
            'code',
            'data',
            'dataCount',
            'tag',
          ][id];
    if (id === 5) {
      const n = u(),
        flags = u(),
        initial = u(),
        max = flags & 1 ? u() : null;
      parts.memoryPages = { n, flags, initial, max };
    }
    parts[key] = (parts[key] || 0) + n;
    pos = end;
  }
  console.log(path, b.length, gzipSync(b, { level: 9 }).length, JSON.stringify(parts));
}
