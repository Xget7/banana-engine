import { optics } from './optics.js';
import { ports } from './ports.js';

const vertex = `
@vertex
fn mask(@location(0) local:vec4f)->@builtin(position) vec4f{
  let ship=local.w>0.5;
  let y=select(f.axis,f.nose,ship);
  let x=select(f.lateral,f.transverse,ship);
  let base=select(f.booster,f.ship,ship);
  let p=base+x*local.x+y*local.y+cross(x,y)*local.z-f.eye;
  return vec4f(dot(p,f.right)/(f.lens*f.aspect),dot(p,f.up)/f.lens,0.06,dot(p,f.forward));
}`;

function hulls() {
  const points = [];
  function face(a, b, c, d) {
    points.push(...a, ...b, ...c, ...a, ...c, ...d);
  }
  function lathe(stage, profile, x = 0, z = 0, slices = 96) {
    function point(i, j) {
      const [y, r, cx = x, cz = z] = profile[j];
      const angle = (2 * Math.PI * i) / slices;
      return [cx + r * Math.cos(angle), y, cz + r * Math.sin(angle), stage];
    }
    for (let j = 1; j < profile.length; j++) {
      for (let i = 0; i < slices; i++) {
        face(point(i, j - 1), point(i + 1, j - 1), point(i + 1, j), point(i, j));
      }
    }
  }
  lathe(0, [
    [-33.28, 0],
    [-33.28, 3.34],
    [-32.78, 3.34],
    [-32.78, 4.45],
    [-32.44, 4.47],
    [32.74, 4.48],
    [34.12, 3.88],
    [35.05, 2.34],
    [35.46, 0],
  ]);
  lathe(1, [
    [-25.96, 4.47],
    [13.93, 4.47],
    [15.5, 4.36],
    [16.95, 4.15],
    [18.42, 3.79],
    [19.9, 3.31],
    [21.12, 2.8],
    [23.14, 2.01],
    [24.33, 1.42],
    [25.21, 0.9],
    [25.8, 0.43],
    [26.17, 0],
  ]);
  for (const sign of [-1, 1]) {
    const wing = (x, y, z) => [sign * x, y, z, 1];
    face(wing(4.4, -25.93, 0), wing(8.08, -25.93, 0), wing(8.08, -18.45, 0), wing(4.4, -12.65, 0));
    face(
      wing(4, 13.7, -1.81),
      wing(7.32, 15.64, -2.94),
      wing(7.19, 17.83, -3.27),
      wing(2.5, 22.7, -1.9),
    );
  }
  const pivots = [
    [0.6673, -0.3227],
    [-0.676, -0.3227],
    [-0.0261, 0.8056],
    [0.7555, 2.1143],
    [1.7985, 1.2745],
    [2.3334, 0.0022],
    [1.7985, -1.2903],
    [0.7568, -2.1579],
    [-0.7688, -2.1579],
    [-1.8019, -1.2903],
    [-2.3368, 0.0022],
    [-1.8019, 1.2745],
    [-0.7701, 2.1142],
  ];
  for (const [i, [x, y, z, radius]] of ports.entries()) {
    if (i < 33) {
      const [px, pz] = pivots[i] ?? [x, z];
      const shroud =
        i < 13
          ? [
              [-34.44, 0.45],
              [-33.28, 0.505],
            ]
          : [
              [-34.33, 0.37],
              [-34.15, 0.45],
              [-33.68, 0.47],
              [-33.45, 0.35],
              [-32.79, 0.31],
            ];
      lathe(
        0,
        [
          [y, radius * 1.045],
          [y + 0.44, 0.539, x * 0.76 + px * 0.24, z * 0.76 + pz * 0.24],
          [y + 0.75, 0.451, x * 0.37 + px * 0.63, z * 0.37 + pz * 0.63],
          [y + 1.03, 0.337, px, pz],
          ...shroud.map(([level, r]) => [level, r, px, pz]),
        ],
        x,
        z,
        24,
      );
      continue;
    }
    const vacuum = radius > 1;
    const liner = vacuum
      ? [
          [0, 1.03],
          [0.66, 0.97],
          [1.26, 0.85],
          [1.9, 0.7],
          [2.64, 0.56],
          [3.07, 0.23],
        ]
      : [
          [0, 1.03],
          [0.42, 0.91],
          [0.72, 0.79],
          [1.22, 0.46],
          [1.43, 0.25],
        ];
    lathe(
      1,
      liner.map(([h, r]) => [y + h, r * radius]),
      x,
      z,
      vacuum ? 40 : 24,
    );
  }
  return new Float32Array(points);
}

export function depthPass(device, uniform) {
  const vertices = hulls();
  const mesh = device.createBuffer({
    size: vertices.byteLength,
    usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
  });
  device.queue.writeBuffer(mesh, 0, vertices);
  const module = device.createShaderModule({
    code: optics + vertex,
    label: 'Starbase silhouettes',
  });
  const pipeline = device.createRenderPipeline({
    layout: 'auto',
    vertex: {
      module,
      entryPoint: 'mask',
      buffers: [
        { arrayStride: 16, attributes: [{ shaderLocation: 0, format: 'float32x4', offset: 0 }] },
      ],
    },
    depthStencil: { format: 'depth32float', depthWriteEnabled: true, depthCompare: 'greater' },
  });
  const input = device.createBindGroup({
    layout: pipeline.getBindGroupLayout(0),
    entries: [{ binding: 0, resource: { buffer: uniform } }],
  });
  return (encoder, view) => {
    const pass = encoder.beginRenderPass({
      colorAttachments: [],
      depthStencilAttachment: {
        view,
        depthLoadOp: 'clear',
        depthStoreOp: 'store',
        depthClearValue: 0,
      },
    });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, input);
    pass.setVertexBuffer(0, mesh);
    pass.draw(vertices.length / 4);
    pass.end();
  };
}
