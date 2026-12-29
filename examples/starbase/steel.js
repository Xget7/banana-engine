import { coast } from './coast.js';
import { optics } from './optics.js';
import { temper } from './temper.js';

const parts = [
  ['HeavyVents', 0, 0.0, 1.705, 0.0],
  ['HeavySteel', 0, -0.00013, 0.79306, -0.17924],
  ['HeavyBody', 0, -0.00013, 11.82875, -0.00425],
  ['HeavyDark', 0, -0.00013, -0.73854, 1.81372],
  ['HeavyRaptor', 0, -0.00385, -34.36024, 1e-5],
  ['HeavyMouthCenter', 0, -0.09117, -34.96759, 0.14161],
  ['HeavyMouthMiddle', 0, -0.00053, -34.85516, -0.00855],
  ['HeavyMouthOuter', 0, -0.00385, -34.6421, 2e-5],
  ['HeavyAlloy', 0, -0.004497, -0.100014, 0.001368],
  ['StageDome', 0, 0.0, 34.08531, 0.0],
  ['StageStruts', 0, 0.00107, 34.02428, -0.01457],
  ['StageFeet', 0, 0.0, 32.39701, -0.02702],
  ['StageRing', 0, 0.0, 35.3975, 0.0],
  ['StageGuides', 0, 0.04954, 35.5245, 0.00264],
  ['StagePorts', 0, 0.00012, 31.35, 0.08339],
  ['LoomChannel', 0, -4.294296, 23.690001, 1.490491],
  ['LoomConduit', 0, -4.233845, 23.690001, 1.514425],
  ['LoomClamps', 0, -4.333078, 23.690002, 1.510785],
  ['CatchPin', 0, 0.0, 27.665, 5.38212],
  ['CatchPin', 0, -0.0, 27.665, -5.38212, -1],
  ['ShipBody', 1, -0.00012, -7.25528, -2.2456],
  ['ShipTiles', 1, 6e-5, 0.088511, 0.58484],
  ['ShipDark', 1, 6e-5, -1.362671, -0.188266],
  ['ShipSteel', 1, 6e-5, -1.41195, -0.12108],
  ['ShipRaptor', 1, 0.0, -23.7703, 0.0],
  ['ShipMouthCenter', 1, 0.04839, -24.8214, -0.13449],
  ['ShipMouthVacuum', 1, -5e-5, -24.3153, 0.75376],
  ['NearConduit', 2, -0.0155, 0.82191, 0.5534],
  ['NearRail', 2, -1.65, 0.65, 0.03991],
  ['NearHardware', 2, -3.1437, -0.68801, -0.38166],
  ['NearWalkway', 2, -3.60918, 0.87932, -0.26125],
  ['NearArmTruss', 2, -2.41968, -3.6983, 0.30683],
  ['NearArmRoot', 2, -14.8898, -8.24702, -3.12387],
  ['NearArmFittings', 2, -3.612, -4.78, 0.23525],
  ['FarConduit', 3, -0.0155, 0.82191, -0.5534],
  ['FarRail', 3, -1.65, 0.65, -0.03991],
  ['FarHardware', 3, -3.1437, -0.68801, 0.38166],
  ['FarWalkway', 3, -3.60918, 0.87932, 0.26125],
  ['FarArmTruss', 3, -2.41968, -3.6983, -0.30683],
  ['FarArmRoot', 3, -14.8898, -8.17202, 3.12387],
  ['FarArmFittings', 3, -3.612, -4.78, -0.23525],
  ['BocaDistrict', 4, -3220.0, 0.030401, 1050.0],
  ['Starfactory', 5, -3214.341505, 11.3, 1004.082161],
  ['BocaHighBays', 5, -3397.655732, 52.76, 1095.397497],
  ['BocaGirders', 5, -3312.737596, 35.71, 1199.631288],
  ['Stargate', 5, -3004.026342, 6.99, 904.446063],
  ['RocketGarden', 5, -3511.887959, 33.2, 1202.253472],
  ['BocaService', 5, -3096.324753, 45.23, 1022.135315],
  ['BocaCommons', 5, -3171.380022, 1.072764, 1003.808442],
  ['BocaVillage', 5, -2942.311646, 3.551674, 517.978859],
  ['BocaTraffic', 5, -2293.052728, 0.801466, 920.515539],
];

async function mesh([name, body, x, y, z, sign = 1]) {
  const file = await fetch(`/packages/avatar/${name}.mesh`);
  if (!file.ok) throw Error(`Missing Starbase mesh ${name}`);
  const data = await file.arrayBuffer();
  const view = new DataView(data);
  const count = view.getUint32(17, true);
  const triangles = view.getUint32(21, true);
  const end = 25 + count * 32;
  if (
    view.getUint8(15) !== 32 ||
    view.getUint8(16) !== 12 ||
    end + triangles * 12 !== data.byteLength
  )
    throw Error(`Unexpected mesh format for ${name}`);
  const vertices = new Float32Array(count * 7);
  const src = new Float32Array(data.slice(25, end));
  for (let i = 0; i < count; i++) {
    const j = i * 8,
      k = i * 7;
    vertices[k] = src[j] * sign + x;
    vertices[k + 1] = src[j + 1] + y;
    vertices[k + 2] = src[j + 2] * sign + z;
    vertices[k + 3] = body;
    vertices[k + 4] = src[j + 3] * sign;
    vertices[k + 5] = src[j + 4];
    vertices[k + 6] = src[j + 5] * sign;
  }
  return { vertices, indices: new Uint32Array(data.slice(end)), body };
}

async function flatsMap() {
  const file = await fetch('/packages/textures/boca_tidal.jpg');
  if (!file.ok) throw Error('Missing Boca Chica tidal map');
  return createImageBitmap(await file.blob(), { colorSpaceConversion: 'none' });
}

const [models, tidal] = await Promise.all([Promise.all(parts.map(mesh)), flatsMap()]);

const surface = `
@group(0) @binding(4) var uncoated: texture_2d<f32>;
struct Finish {
  @builtin(position) position: vec4f,
  @location(0) local: vec4f,
  @location(1) normal: vec3f,
}

@vertex
fn project(@location(0) pos:vec4f, @location(1) normal:vec3f) -> Finish {
  if(pos.w>3.5){
    let p=pos.xyz-f.eye;
    let clip=vec4f(dot(p,f.right)/(f.lens*f.aspect),dot(p,f.up)/f.lens,.06,dot(p,f.forward));
    return Finish(clip,pos,normal);
  }
  var origin=f.booster;
  var x=f.lateral;
  var y=f.axis;
  if(pos.w==1.){
    origin=f.ship;
    x=f.transverse;
    y=f.nose;
  } else if(pos.w>=2.){
    let arm=f.arms[u32(pos.w)-2u];
    origin=arm.origin.xyz;
    x=arm.right.xyz;
    y=arm.up.xyz;
  }
  let p=origin-f.eye+x*pos.x+y*pos.y+cross(x,y)*pos.z;
  let clip=vec4f(dot(p,f.right)/(f.lens*f.aspect),dot(p,f.up)/f.lens,.06,dot(p,f.forward));
  return Finish(clip,pos,normal);
}

@fragment
fn weather(input: Finish)->@location(0) vec4f{
  let base=textureLoad(uncoated,vec2i(input.position.xy),0);
  if(input.local.w>3.5 && input.local.w<4.5){return vec4f(tidalFlat(base.rgb,input.local.xyz),base.a);}
  if(input.local.w>.5){return base;}
  let n=input.normal*inverseSqrt(max(.000001,dot(input.normal,input.normal)));
  let worldNormal=n.x*f.lateral+n.y*f.axis+n.z*cross(f.lateral,f.axis);
  let view=ray(input.position.xy/vec2f(f.width,f.height));
  return vec4f(heatStain(base.rgb,input.local.xyz,n,abs(dot(view,worldNormal))),base.a);
}
`;

export function weatherPass(device, format, uniform, noise, repeat) {
  function allocate(key, usage) {
    const size = models.reduce((sum, model) => sum + model[key].byteLength, 0);
    return device.createBuffer({ size, usage, mappedAtCreation: true });
  }
  const vertex = allocate('vertices', GPUBufferUsage.VERTEX);
  const index = allocate('indices', GPUBufferUsage.INDEX);
  const points = new Float32Array(vertex.getMappedRange());
  const faces = new Uint32Array(index.getMappedRange());
  const end = [];
  let at = 0,
    count = 0;
  for (const { vertices, indices, body } of models) {
    points.set(vertices, at * 7);
    for (const i of indices) faces[count++] = at + i;
    at += vertices.length / 7;
    end[body] = count;
  }
  vertex.unmap();
  index.unmap();
  const size = [tidal.width, tidal.height];
  const atlas = device.createTexture({
    size,
    format: 'rgba8unorm',
    usage:
      GPUTextureUsage.TEXTURE_BINDING |
      GPUTextureUsage.COPY_DST |
      GPUTextureUsage.RENDER_ATTACHMENT,
  });
  device.queue.copyExternalImageToTexture({ source: tidal }, { texture: atlas }, size);
  const flats = atlas.createView();
  const module = device.createShaderModule({
    code: optics + temper + coast + surface,
    label: 'Starbase steel',
  });
  const pipeline = device.createRenderPipeline({
    layout: 'auto',
    vertex: {
      module,
      entryPoint: 'project',
      buffers: [
        {
          arrayStride: 28,
          attributes: [
            { shaderLocation: 0, format: 'float32x4', offset: 0 },
            { shaderLocation: 1, format: 'float32x3', offset: 16 },
          ],
        },
      ],
    },
    fragment: { module, entryPoint: 'weather', targets: [{ format }] },
    depthStencil: { format: 'depth32float', depthWriteEnabled: true, depthCompare: 'greater' },
  });
  const field = noise.createView();
  return (encoder, target, source, depth, time) => {
    if (time >= 0 && time < 2.9) return;
    const inputs = device.createBindGroup({
      layout: pipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: { buffer: uniform } },
        { binding: 1, resource: field },
        { binding: 2, resource: repeat },
        { binding: 4, resource: target.createView() },
        { binding: 5, resource: flats },
      ],
    });
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ view: source.createView(), loadOp: 'load', storeOp: 'store' }],
      depthStencilAttachment: {
        view: depth,
        depthLoadOp: 'clear',
        depthStoreOp: 'discard',
        depthClearValue: 0,
      },
    });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, inputs);
    pass.setVertexBuffer(0, vertex);
    pass.setIndexBuffer(index, 'uint32');
    if (time < 0) {
      pass.drawIndexed(end[5] - end[3], 1, end[3]);
    } else {
      pass.drawIndexed(time < 20.95 ? end[1] : end[0]);
      if (time < 10.86 || time > 28.5) pass.drawIndexed(end[3] - end[1], 1, end[1]);
    }
    pass.end();
  };
}
