const BLOCK = 0,
  WEDGE = 1,
  CORNER = 2,
  CYLINDER = 3,
  BALL = 4,
  TRUSS = 5,
  HEAD = 6,
  FILE = 7;
const partTypes = [BALL, BLOCK, CYLINDER, WEDGE, CORNER];
const meshTypes = { 1: BLOCK, 2: WEDGE, 3: BALL, 4: CYLINDER, 6: BLOCK };
const classes = { WedgePart: WEDGE, CornerWedgePart: CORNER };

const child = (parent, tag) => [...(parent?.children ?? [])].find((node) => node.tagName === tag);
const numbers = (node, tags) =>
  node && tags.map((tag) => Number(child(node, tag)?.textContent ?? NaN));
const vector = (node) => numbers(node, ['X', 'Y', 'Z']);
const frame = (node) => numbers(node, 'X Y Z R00 R01 R02 R10 R11 R12 R20 R21 R22'.split(' '));

function properties(item) {
  const found = new Map();
  for (const node of child(item, 'Properties')?.children ?? [])
    found.set(node.getAttribute('name')?.toLowerCase(), node);
  return found;
}
const number = (node, or) => {
  const value = Number.parseFloat(node?.textContent);
  return Number.isFinite(value) ? value : or;
};
const asset = (...nodes) =>
  nodes.map((node) => node?.textContent.match(/(?:assetid:\/\/|[?&]id=)(\d+)/i)?.[1]).find(Boolean);

function luminance(own) {
  const packed = own.get('color3uint8') ?? own.get('color');
  let color = [0.64, 0.64, 0.65];
  if (packed && child(packed, 'R')) color = numbers(packed, ['R', 'G', 'B']);
  else if (packed) {
    const value = number(packed, 0xa3a2a5);
    color = [16, 8, 0].map((shift) => ((value >>> shift) & 255) / 255);
  }
  return color[0] * 0.299 + color[1] * 0.587 + color[2] * 0.114;
}

function meshed(item, size) {
  for (const inner of item.children) {
    const kind = inner.getAttribute('class');
    if (!/^(Special|Block|Cylinder|File)Mesh$/.test(kind ?? '')) continue;
    const own = properties(inner);
    const scale = vector(own.get('scale')) ?? [1, 1, 1];
    const offset = vector(own.get('offset')) ?? [0, 0, 0];
    const sized = size.map((side, i) => side * scale[i]);
    const type = kind === 'FileMesh' ? 5 : number(own.get('meshtype'), 0);
    if (kind === 'BlockMesh') return { shape: BLOCK, size: sized, offset, fixed: 1 };
    if (kind === 'CylinderMesh')
      return { shape: CYLINDER, size: [sized[1], sized[0], sized[2]], offset, fixed: 1, up: true };
    if (type === 5) {
      const file = asset(own.get('meshid'));
      return file && { shape: FILE, size: scale, offset, file };
    }
    if (type === 0) {
      const across = Math.min(sized[0], sized[2]) / 1.25;
      return { shape: HEAD, size: [across, sized[1] / 1.25, across], offset };
    }
    return { shape: meshTypes[type] ?? BLOCK, size: sized, offset, fixed: 1 };
  }
}

function drawn(item, own, size) {
  const kind = item.getAttribute('class');
  if (kind === 'MeshPart') {
    const file = asset(own.get('meshid'), own.get('meshcontent'));
    const saved = vector(own.get('initialsize'));
    const initial = saved?.every((side) => side > 0) ? saved : [1, 1, 1];
    if (file) return { shape: FILE, size: size.map((side, i) => side / initial[i]), file };
  }
  if (kind === 'TrussPart') return { shape: TRUSS, size, fixed: number(own.get('style'), 0) };
  return (
    meshed(item, size) ?? {
      shape: classes[kind] ?? partTypes[number(own.get('shape'), 1)] ?? BLOCK,
      size,
    }
  );
}

export function blueprintParts(xml) {
  const page = new DOMParser().parseFromString(xml, 'text/xml');
  if (page.documentElement.tagName !== 'roblox') throw Error('Not a Roblox model');
  const parts = [];
  for (const item of page.getElementsByTagName('Item')) {
    const own = properties(item);
    const size = vector(own.get('size'));
    const at = own.get('cframe')?.tagName === 'CoordinateFrame' && frame(own.get('cframe'));
    if (!size || !at || ![...size, ...at].every(Number.isFinite)) continue;
    if (number(own.get('transparency'), 0) > 0.98) continue;
    const look = drawn(item, own, size);
    const [x, y, z, ...turn] = at;
    const [dx, dy, dz] = look.offset ?? [0, 0, 0];
    const place = [x, y, z].map(
      (value, i) => value + turn[i * 3] * dx + turn[i * 3 + 1] * dy + turn[i * 3 + 2] * dz,
    );
    const axes = look.up
      ? [0, 3, 6].flatMap((row) => [turn[row + 1], -turn[row], turn[row + 2]])
      : turn;
    parts.push({ ...look, box: size, place, axes, tone: luminance(own) });
  }
  return parts;
}

export function blueprintRows(parts, files) {
  const rows = new Float32Array(parts.length * 18);
  for (const [i, part] of parts.entries()) {
    const file = part.file && files.get(part.file);
    const lost = part.shape === FILE && file === undefined;
    const row = lost
      ? [BLOCK, 1, ...part.place, ...part.axes, ...part.box]
      : [part.shape, file ?? part.fixed ?? 0, ...part.place, ...part.axes, ...part.size];
    rows.set([...row, part.tone], i * 18);
  }
  return rows;
}
