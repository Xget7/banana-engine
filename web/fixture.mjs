// A solid-color decoder test vector just above COMPRESS_OVER, with 4x4 alignment.

import { writeFileSync } from 'node:fs';
import { crc32, deflateSync } from 'node:zlib';

const word = (n) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
};
function chunk(id, body) {
  const data = Buffer.concat([Buffer.from(id), body]);
  return Buffer.concat([word(body.length), data, word(crc32(data))]);
}
const row = Buffer.concat([Buffer.of(0), Buffer.alloc(1028 * 4, Buffer.of(50, 120, 210, 255))]);
writeFileSync(
  new URL('sample.png', import.meta.url),
  Buffer.concat([
    Buffer.from('89504e470d0a1a0a', 'hex'),
    chunk('IHDR', Buffer.concat([word(1028), word(4), Buffer.of(8, 6, 0, 0, 0)])),
    chunk('IDAT', deflateSync(Buffer.concat(Array(4).fill(row)))),
    chunk('IEND', Buffer.alloc(0)),
  ]),
);
