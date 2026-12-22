import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { openTab } from '../../web/tab.mjs';

function watch() {
  const send = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (data, ...args) {
    if (data?.advance && !window.stage) {
      const stage = {
        logs: [],
        frames: [],
        start: (source, cast) => {
          stage.active = true;
          if (cast) this.postMessage({ script: cast, server: true });
          this.postMessage({ script: source, server: false });
        },
      };
      window.stage = stage;
      this.addEventListener('message', ({ data }) => {
        if (!stage.active) return;
        stage.logs.push(...(data.logs || []));
        if (data.logs?.some((line) => line.includes('STAGE READY'))) stage.started = true;
        if (!stage.started || stage.frames.length >= stage.count) return;
        if (stage.warmup-- > 0) return;
        const image = document.querySelector('canvas').toDataURL('image/png');
        stage.frames.push(image.split(',')[1]);
      });
    }
    if (data?.advance && window.stage.active) data.advance = 2;
    return send.call(this, data, ...args);
  };
}

const output = fileURLToPath(new URL('../../out/visuals/', import.meta.url));
export async function render({
  source,
  cast,
  name,
  warmup = 0,
  frames,
  width = 640,
  height = 480,
  patience = 30000,
}) {
  const tab = await openTab({
    query: 'play&bake&nativeResolution&overlap=off',
    early: [`(${watch})()`],
    env: {
      WORLD: fileURLToPath(new URL('../../web/baseplate.rbxlx', import.meta.url)),
      RELAY_REPLAY: '1',
      PERF: '/dev/null',
      ADDON: '',
    },
  });
  try {
    await tab.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await tab.playable();
    await tab.read(
      `stage.count=${frames}; stage.warmup=${warmup}; stage.start(${JSON.stringify(source)}, ${JSON.stringify(cast)})`,
    );
    await tab.until(
      'stage.frames.length === stage.count || rookLoad.error || stage.logs.some(line=>line.includes("client Error"))',
      name,
      patience,
    );
    const logs = await tab.read('stage.logs');
    console.log(name, logs);
    if (await tab.read('stage.frames.length !== stage.count'))
      throw Error(`Incomplete capture of ${name}`);
    const pngs = [];
    for (let i = 0; i < frames; i += 10) {
      const batch = await tab.read(`stage.frames.slice(${i},${i + 10})`);
      for (const frame of batch) pngs.push(Buffer.from(frame, 'base64'));
    }
    return pngs;
  } catch (e) {
    console.error(await tab.read('window.stage?.logs.slice(-25)'), tab.complaints);
    throw e;
  } finally {
    await tab.close();
  }
}

export async function capture(clips) {
  mkdirSync(output, { recursive: true });
  for (const clip of clips) {
    if (!/^[a-z][a-z0-9-]*$/.test(clip.name)) throw Error('Invalid preview name');
    const pngs = await render(clip);
    const frame = clip.poster ?? Math.floor(clip.frames * 0.4);
    const poster = spawnSync(
      'cwebp',
      [
        '-quiet',
        '-q',
        '90',
        '-resize',
        '320',
        '240',
        '-o',
        `${output}${clip.name}.webp`,
        '--',
        '-',
      ],
      { input: pngs[frame], stdio: ['pipe', 'inherit', 'inherit'] },
    );
    if (poster.status !== 0) throw poster.error || Error(`Poster failed for ${clip.name}`);
    if (clip.still) continue;
    const input = Buffer.concat(pngs);
    const filter = ['scale=320:240:flags=lanczos', clip.filter].filter(Boolean).join(',');
    const result = spawnSync(
      'ffmpeg',
      [
        '-loglevel',
        'error',
        '-y',
        '-framerate',
        '30',
        '-f',
        'image2pipe',
        '-i',
        'pipe:0',
        '-filter_complex',
        filter,
        '-an',
        '-c:v',
        'libvpx-vp9',
        '-b:v',
        '0',
        '-crf',
        '24',
        '-pix_fmt',
        'yuv420p',
        `${output}${clip.name}.webm`,
      ],
      { input, stdio: ['pipe', 'inherit', 'inherit'] },
    );
    if (result.status !== 0) throw result.error || Error(`Encoding failed for ${clip.name}`);
  }
}

if (import.meta.main) {
  const stage = readFileSync(new URL('./preview-motion/stage.luau', import.meta.url), 'utf8');
  const clips = {
    wave: [54, 12],
    run: [57, 0],
    jump: [51, 23],
    dance: [65, 13],
  };
  await capture(
    Object.entries(clips).map(([name, [frames, poster]]) => ({
      poster,
      name,
      frames,
      source: `local motion = "${name}"\nlocal frames = ${frames}\n${stage}`,
    })),
  );
}
