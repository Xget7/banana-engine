// Optional evidence for a single openTab reproduction. Keep the browser alive
// until the encoder has flushed, even if the test's assertion failed.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync } from 'node:fs';
import { dirname, isAbsolute } from 'node:path';

export function record(output) {
  if (!isAbsolute(output) || !output.endsWith('.mp4'))
    throw Error('VIDEO needs an absolute .mp4 path');
  mkdirSync(dirname(output), { recursive: true });
  const encoder = spawn(
    'ffmpeg',
    [
      '-nostdin',
      '-loglevel',
      'error',
      '-n',
      '-f',
      'image2pipe',
      '-framerate',
      '8',
      '-vcodec',
      'mjpeg',
      '-i',
      'pipe:0',
      '-vf',
      'pad=ceil(iw/2)*2:ceil(ih/2)*2',
      '-pix_fmt',
      'yuv420p',
      '-c:v',
      'libx264',
      '-preset',
      'veryfast',
      '-movflags',
      '+faststart',
      output,
    ],
    { stdio: ['pipe', 'ignore', 'inherit'] },
  );
  let frame, error;
  const exited = once(encoder, 'close').catch((e) => {
    error = e;
    return [1];
  });
  encoder.stdin.on('error', (e) => {
    error = e;
  });
  // Chrome emits only when the page changes. Repeat the last frame at
  // 8 fps so static views and pauses are visible at their actual duration.
  const timer = setInterval(() => {
    if (frame && !error && !encoder.stdin.writableNeedDrain) encoder.stdin.write(frame);
  }, 125);
  return {
    update(data) {
      frame = Buffer.from(data, 'base64');
    },
    async finish() {
      clearInterval(timer);
      encoder.stdin.end(frame);
      const [code] = await exited;
      if (error) throw error;
      if (code !== 0 || !frame) throw Error('Could not record ' + output);
    },
  };
}
