const cat = [
  '..oo.......oo..',
  '..ofooooooofo..',
  '..ofpfffffpfo..',
  '.offfffffffffo.',
  '.offffcffffffo.',
  '.offcoffcofffo.',
  '.offcocccocffo.',
  '.ofpcccooccpfo.',
  '..oocccccccoo..',
  '...obbbbbbbo...',
  '...offccfffo...',
  '...oofccffoo...',
  '....ooooooo....',
];
const fur = { o: '#211636', f: '#ff6800', c: '#fff3d2', p: '#ff003c', b: '#00eeff' };
const phase = (time, start, duration) => Math.max(0, Math.min(1, (time - start) / duration));
const arc = (fraction) => 4 * fraction * (1 - fraction);
const color = (n) => ['#00ffff', '#fff4f3', '#ff0060', '#9900ff'][n % 4];

function draw(canvas) {
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  function box(x, y, w, h, paint) {
    ctx.fillStyle = paint;
    ctx.fillRect(Math.round(x), Math.round(y), w, h);
  }
  function star(x, y, r, paint) {
    box(x - r, y, 2 * r + 1, 1, paint);
    box(x, y - r, 1, 2 * r + 1, paint);
  }
  function glow(x, y, r, paint) {
    const light = ctx.createRadialGradient(x, y, 0, x, y, r);
    light.addColorStop(0, paint);
    light.addColorStop(1, 'transparent');
    box(x - r, y - r, 2 * r, 2 * r, light);
  }
  function pine(x, y, n, paint) {
    box(x - 1, y - n * 4, 2, n * 4, paint);
    for (let tier = 0; tier < 3; tier++) {
      for (let i = 0; i < n + tier; i++)
        box(x - i, y - n * 5 + tier * n + 2 * i, 2 * i + 1, 2, paint);
    }
  }
  const sky = ctx.createLinearGradient(0, 0, 0, 80);
  sky.addColorStop(0, '#000f47');
  sky.addColorStop(0.55, '#2430cd');
  sky.addColorStop(0.83, '#006bff');
  sky.addColorStop(1, '#00bfff');
  box(0, 0, 320, 80, sky);
  glow(206, 19, 27, '#c1d8ff75');
  for (let y = -8; y <= 8; y++) {
    const r = Math.floor(Math.sqrt(68 - y * y));
    box(206 - r, 19 + y, r * 2 + 1, 1, '#edfcff');
  }
  for (const [x, y] of [
    [20, 30],
    [126, 22],
    [191, 26],
    [268, 15],
  ]) {
    box(x, y, 28, 2, '#b8b4ed65');
    box(x + 6, y - 2, 12, 2, '#b8b4ed65');
    box(x - 6, y + 3, 15, 1, '#d8c7f56b');
  }
  for (let x = 0; x < 320; x += 2) {
    const y =
      50 + Math.round(6 * Math.sin(x * 0.069) + 4 * Math.cos(x * 0.12) + 6 * Math.cos(x * 0.035));
    box(x, y, 2, 80 - y, '#0034c9');
    box(x, y, 2, 1, '#a899db');
  }
  for (let i = 0; i < 47; i++) pine(i * 7, 82, 3 + ((i * 19) % 6), '#001e88');
  for (let side = 0; side < 2; side++) {
    const end = side ? 212 : 116;
    const x = side ? end : 0;
    const width = side ? 108 : 116;
    for (let i = 0; i < 4; i++)
      pine(side ? 312 - i * 9 : 4 + i * 9, 56, 6 + ((i * 7) % 5), '#001045');
    box(x, 56, width, 24, '#151831');
    for (let i = 0; i < width - 5; i += 6) {
      const h = 4 + ((i * 17) % 13);
      box(x + i, 59, 6, h, '#0b1750');
      box(x + i, 60, 2, h, '#10267b');
    }
    box(x, 56, width, 5, '#00757a');
    box(x, 56, width, 3, '#00ef94');
    box(x, 55, width, 1, '#00ffcc');
    for (let i = 0; i < width; i += 3) {
      if (i % 5 < 2) box(x + i, 58, 2, 1 + (i % 7), '#00757a');
      if (i % 4 === 0) box(x + i, 54, 1, 2, '#70ebbf');
    }
    for (const offset of [4, 9, 17]) {
      const vine = end + (side ? offset : -offset);
      box(vine, 58, 1, offset + 3, '#339891');
      box(vine - 1, 58 + offset, 3, 2, '#4ed0aa');
    }
    for (const offset of [16, 24, 35, 39]) {
      const bloom = side ? 320 - offset : offset;
      box(bloom, 52 - (offset % 3), 1, 4 + (offset % 3), '#60d7a1');
      star(bloom, 51 - (offset % 3), 1, offset % 2 ? '#ff0048' : '#ffffff');
    }
  }
  const scenery = ctx.getImageData(0, 0, 320, 80);
  function character(x, y, t, running, airborne) {
    const step = running ? Math.sin(t * 28) * 2 : 0;
    const tail = Math.sin(t * 6) * 1.7;
    box(x - 10, y - 7 + tail, 4, 5, '#ff6b00');
    box(x - 11, y - 9 + tail, 4, 3, '#fff3d2');
    box(x - 8, y - 4, 6, 3, '#f4704f');
    box(x - 10, y - 6, 7, 2, '#54dcd9');
    for (const sign of [-1, 1]) {
      box(x - 2 + sign * (3 + step), y - 2, 4, 2, '#211636');
      box(x - 1 + sign * (3 + step), y - 3, 3, 2, '#ffd0a8');
    }
    const top = y - 15 + (airborne ? 0 : Math.round(Math.sin(t * 4) * 0.7));
    for (const [j, row] of cat.entries()) {
      for (let i = 0; i < row.length; i++)
        if (fur[row[i]]) box(x - 7 + i, top + j, 1, 1, fur[row[i]]);
    }
  }
  return (time, choice) => {
    ctx.putImageData(scenery, 0, 0);
    for (let i = 1; i < 42; i++) {
      const shine = Math.sin(time * 3 + i * 37);
      star(
        (i * 137) % 318,
        ((i * 19) % 34) + 2,
        shine > 0.91 ? 1 : 0,
        shine > 0 ? '#e6faff' : '#9796da',
      );
    }
    const start = choice ? phase(time, 0.05, 0.54) : 0;
    const hit = start === 1;
    const fly = choice === 'fly';
    const run = hit ? phase(time, fly ? 0.72 : 1.23, fly ? 1.12 : 1.03) : 0;
    const won = run === 1;
    const x = 62 + 38 * start + 151 * run;
    const lift =
      23 * arc(start) + (fly ? 32 * arc(run) : Math.abs(Math.sin(run * Math.PI * 5)) * 3);
    const y = 55 - lift;
    glow(100, 52, 12, hit ? '#a5fffdaa' : '#ff96c872');
    box(91, 52, 18, 3, '#26223c');
    box(92, hit ? 53 : 50, 16, hit ? 2 : 4, hit ? '#00ff99' : '#ff0055');
    box(93, hit ? 53 : 50, 14, 1, '#fff3ff');
    if (!hit) {
      const arrow = 40 + Math.sin(time * 4) * 1.5;
      for (let i = 0; i < 4; i++) box(97 + i, arrow + i, 7 - i * 2, 1, '#ffe7f7');
    }
    if (choice === 'bridge') {
      for (let i = 0; i < 8; i++) {
        const progress = phase(time, 0.59 + i * 0.065, 0.21);
        if (!progress) continue;
        const height = 55 + Math.round((1 - progress) ** 2 * 26);
        box(116 + i * 12, height, 11, 6, '#367ea0');
        box(116 + i * 12, height, 11, 3, '#70eddd');
        box(116 + i * 12, height, 11, 1, '#dafff1');
        if (progress < 1) star(121 + i * 12, height - 4, 1, '#f6fff8');
      }
    }
    if (fly && run > 0 && run < 1) {
      for (let i = 1; i < 20; i++) {
        const trail = Math.max(0, run - i * 0.009);
        star(
          100 + 151 * trail,
          49 - 32 * arc(trail) + Math.sin(i * 3.6) * i * 0.2,
          i % 4 === 0 ? 1 : 0,
          color(i),
        );
      }
    }
    box(259, 30, 2, 25, '#d5d9ff');
    box(257, 54, 6, 2, '#494569');
    for (let i = 0; i < 17; i++) {
      box(
        261 + i,
        31 + Math.sin(time * 5 - i / 4),
        1,
        11 - Math.floor(i / 2),
        won ? '#00ff95' : '#ff0055',
      );
    }
    star(260, 29, 1, '#ffefff');
    if (lift < 5) box(x - 6, 54, 12, 1, '#285e80');
    character(x, y, time, run > 0 && run < 1, lift > 0);
    if (won) {
      const burst = phase(time, fly ? 1.84 : 2.26, 0.78);
      for (let i = 0; i < 18; i++) {
        const dx = Math.sin(i * 4) * 24 * burst;
        const dy = -(10 + ((i * 13) % 26)) * arc(burst);
        if (burst < 1) star(250 + dx, 46 + dy, i % 3 ? 0 : 1, color(i));
      }
    }
  };
}

export function animateExample(canvas, choice, complete) {
  const render = draw(canvas);
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const end = choice ? 3.1 : 4;
  let id,
    start,
    previous = -1;
  function frame(now) {
    start ??= now;
    const time = reduced.matches ? end : Math.min((now - start) / 1000, end);
    if (time - previous >= 1 / 30 || time === end) {
      render(time, choice);
      previous = time;
    }
    if (time < end) id = requestAnimationFrame(frame);
    else if (choice) complete();
  }
  frame(performance.now());
  return () => cancelAnimationFrame(id);
}
