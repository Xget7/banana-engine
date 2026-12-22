const shapes = { ball: 0, block: 1, cylinder: 2, wedge: 3, corner: 4 };
const multiply = (a, b) =>
  [0, 3, 6].flatMap((row) =>
    [0, 1, 2].map((col) => a[row] * b[col] + a[row + 1] * b[col + 3] + a[row + 2] * b[col + 6]),
  );
const yaw = (turn) => {
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  return [c, 0, s, 0, 1, 0, -s, 0, c];
};
const pitch = (turn) => {
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  return [1, 0, 0, 0, c, -s, 0, s, c];
};
const roll = (turn) => {
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  return [c, -s, 0, s, c, 0, 0, 0, 1];
};
const flat = yaw(0);

export function part(
  name,
  at,
  size,
  { turn = flat, shape = 'block', color = 0xa3a2a5, extra = '' } = {},
) {
  const names = 'X Y Z R00 R01 R02 R10 R11 R12 R20 R21 R22'.split(' ');
  const frame = [...at, ...turn].map((n, i) => `<${names[i]}>${+n.toFixed(5)}</${names[i]}>`);
  return `<Item class="${shape === 'mesh' ? 'MeshPart' : 'Part'}" referent="R${name}"><Properties>
<string name="Name">${name}</string><bool name="Anchored">true</bool>
<CoordinateFrame name="CFrame">${frame.join('')}</CoordinateFrame>
<Vector3 name="size"><X>${size[0]}</X><Y>${size[1]}</Y><Z>${size[2]}</Z></Vector3>
<token name="shape">${shapes[shape] ?? 1}</token>
<Color3uint8 name="Color3uint8">${0xff000000 + color}</Color3uint8>${extra}
</Properties></Item>`;
}

export function model(name, parts) {
  return `<roblox version="4"><Item class="Model" referent="M"><Properties><string name="Name">${name}</string></Properties>${parts.join('\n')}</Item></roblox>`;
}

function group(add, [x, y, z], angle = 0) {
  const turned = yaw(angle);
  return ([dx, dy, dz], size, options = {}) =>
    add([x + turned[0] * dx + turned[2] * dz, y + dy, z + turned[6] * dx + turned[8] * dz], size, {
      ...options,
      turn: multiply(turned, options.turn ?? flat),
    });
}

export function base(count = Infinity) {
  const parts = [];
  let seed = 7;
  const random = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  const add = (at, size, options) => parts.push([at, size, options]);
  const green = 0x5f8a4a,
    sand = 0xc2a878,
    steel = 0x8d949b,
    dark = 0x4a4e52;

  add([0, 0.1, 0], [40, 0.2, 170], { color: dark });
  add([0, 0.1, -10], [170, 0.18, 36], { color: dark });
  for (const [x, z, w, d] of [
    [-52, -52, 60, 44],
    [54, -50, 56, 48],
    [-54, 48, 58, 56],
    [56, 50, 58, 52],
  ])
    add([x, 0.08, z], [w, 0.16, d], { color: green });
  for (let i = -3; i <= 3; i++) add([i * 22, 0.24, -10], [8, 0.08, 0.6], { color: 0xffffff });

  const wall = (at, size) => add(at, size, { color: steel });
  wall([0, 5, -96], [192, 10, 1]);
  wall([0, 5, 96], [192, 10, 1]);
  wall([-96, 5, 0], [1, 10, 192]);
  wall([96, 5, 0], [1, 10, 192]);
  for (const side of [-96, 96]) {
    add([0, 10.4, side], [192, 0.4, 1.8], { color: dark });
    add([side, 10.4, 0], [1.8, 0.4, 192], { color: dark });
  }

  const container = (at, angle) => {
    const put = group(add, at, angle);
    put([0, 4, 0], [20, 8, 8], { color: 0x3f6f8f });
    for (let i = 0; i < 11; i++) {
      const x = -9.5 + i * 1.9;
      put([x, 4, 4.15], [0.7, 7.4, 0.3], { color: 0x3f6f8f });
      put([x, 8.1, 0], [0.7, 0.2, 7.6], { color: 0x3f6f8f });
    }
  };
  container([-34, 0, -44], 0.35);
  container([44, 0, -30], -1.2);
  container([12, 0, 44], 0.3);

  const crate = (x, y, z, angle, size = 5) => {
    const put = group(add, [x, y, z], angle);
    put([0, size / 2, 0], [size, size, size], { color: sand });
    for (const side of [-1, 1]) {
      put([side * size * 0.46, size / 2, 0], [0.5, size * 1.04, size * 1.06], { color: sand });
      put([0, size / 2, side * size * 0.5], [size * 0.9, 0.5, 0.5], { color: dark });
    }
  };
  crate(20, 0, 10, 0.2);
  crate(25.5, 0, 11, 0.2);
  crate(22, 5, 10.5, 0.4);
  crate(-62, 0, 10, 0.7);
  crate(-24, 0, 58, 0.5);
  crate(66, 0, 20, 0.1);
  crate(40, 0, 66, 0.9);

  const bags = (at, angle, rows = 3, length = 5) => {
    const put = group(add, at, angle);
    for (let row = 0; row < rows; row++)
      for (let i = 0; i < length - (row % 2); i++)
        put([(i - length / 2 + (row % 2) / 2) * 3.1, 0.6 + row * 1.1, 0], [3, 1.1, 1.9], {
          color: sand,
          turn: roll((random() - 0.5) * 0.12),
        });
  };
  bags([-18, 0, -22], 0.1);
  bags([24, 0, -14], -0.9);
  bags([-30, 0, 16], 1.3);

  const building = (at, angle, w, d) => {
    const put = group(add, at, angle);
    put([0, 11.5, 0], [w + 4, 1, d + 4], { color: steel });
    put([0, 5.5, -d / 2], [w, 11, 1], { color: sand });
    put([-w / 2, 5.5, 0], [1, 11, d], { color: sand });
    put([w / 2, 3, 0], [1, 6, d], { color: sand });
    for (const x of [-0.5, -0.15, 0.2, 0.5])
      put([x * w, 5.5, d / 2], [1.4, 11, 1.4], { color: sand });
    put([0, 2, d / 2], [w * 0.5, 4, 0.8], { color: sand });
  };
  building([-54, 0, 46], 0, 38, 28);
  building([58, 0, 52], 0, 36, 26);
  building([56, 0, -62], 0, 34, 24);

  const stairs = group(add, [0, 0, 20], 0.25);
  for (let i = 0; i < 11; i++) stairs([0, 0.6 + i, -i * 1.6], [9, 0.5, 1.7], { color: steel });
  for (const x of [-4.8, 4.8])
    stairs([x, 6.5, -8], [0.5, 1, 21], { color: steel, turn: pitch(Math.atan2(11, 17.6)) });
  stairs([0, 11.2, -23], [16, 0.8, 13], { color: steel });
  for (const x of [-7, 7])
    for (const z of [-18, -28]) stairs([x, 5.6, z], [1, 11, 1], { color: steel });

  const tower = group(add, [-6, 0, -46], 0.3);
  tower([0, 1.5, 0], [12, 3, 12], { color: steel });
  for (const [x, z] of [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ])
    tower([x * 2.6, 26, z * 2.6], [0.6, 47, 0.6], {
      color: steel,
      turn: multiply(pitch(-z * 0.05), roll(x * 0.05)),
    });
  for (let level = 0; level < 7; level++) {
    const y = 6 + level * 6.4,
      reach = 3.5 - level * 0.31;
    for (const side of [0, 1, 2, 3]) {
      const face = yaw((side * Math.PI) / 2);
      const out = [face[2] * reach, y, face[8] * reach];
      tower(out, [reach * 2, 0.35, 0.35], { color: steel, turn: face });
      tower([out[0], y + 3.2, out[2]], [Math.hypot(reach * 2, 6.4), 0.3, 0.3], {
        color: steel,
        turn: multiply(face, roll((level % 2 ? 1 : -1) * Math.atan2(6.4, reach * 2))),
      });
    }
  }
  tower([0, 40, 4], [0.6, 7, 7], { shape: 'cylinder', color: 0xffffff, turn: yaw(1.2) });
  tower([0, 52, 0], [2.4, 2.4, 2.4], { shape: 'ball', color: 0xffffff });

  for (const [x, z] of [
    [-84, -20],
    [84, -78],
    [-40, 82],
    [84, 14],
  ]) {
    add([x, 12, z], [24, 0.9, 0.9], { shape: 'cylinder', color: steel, turn: roll(Math.PI / 2) });
    add([x, 24.4, z], [7, 0.6, 1], { color: steel });
    for (const dx of [-2.6, 0, 2.6]) add([x + dx, 25.4, z], [1.8, 1.4, 1], { color: 0xffffff });
  }

  for (let i = 0; i < 14; i++) {
    const angle = (i / 14) * Math.PI * 2 + 0.2,
      far = 122 + random() * 12;
    const [x, z] = [Math.cos(angle) * far, Math.sin(angle) * far];
    add([x, 3, z], [6, 1.6, 1.6], { shape: 'cylinder', color: 0x6b4a2f, turn: roll(Math.PI / 2) });
    for (const [y, wide] of [
      [7, 9],
      [11, 6.5],
      [15, 4],
    ])
      add([x, y, z], [4, wide, wide], { shape: 'cylinder', color: green, turn: roll(Math.PI / 2) });
  }
  for (let i = 0; i < 16; i++) {
    const angle = (i / 16) * Math.PI * 2,
      far = 165 + random() * 25,
      high = 26 + random() * 26,
      wide = 58 + random() * 34;
    const hill = group(add, [Math.cos(angle) * far, 0, Math.sin(angle) * far], random() * 6);
    hill([0, high / 2, -wide / 4], [wide, high, wide / 2], { shape: 'wedge', color: green });
    hill([0, high / 2, wide / 4], [wide, high, wide / 2], {
      shape: 'wedge',
      color: green,
      turn: yaw(Math.PI),
    });
    hill([wide * 0.55, high * 0.35, 0], [wide * 0.6, high * 0.7, wide * 0.7], {
      shape: 'corner',
      color: green,
      turn: yaw(random() * 6),
    });
  }
  while (parts.length < count && Number.isFinite(count)) {
    const angle = random() * Math.PI * 2,
      far = 20 + random() * 180;
    const at = [Math.cos(angle) * far, 0, Math.sin(angle) * far];
    if (random() < 0.5) crate(at[0], 0, at[2], random() * 3, 3 + random() * 3);
    else bags(at, random() * 3);
  }
  return parts.slice(0, count).map(([at, size, options], i) => part('P' + i, at, size, options));
}
