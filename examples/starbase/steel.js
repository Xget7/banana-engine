import { coast } from './coast.js';
import { optics } from './optics.js';
import { bindGeometry, lighting } from './rays.js';
import { temper } from './temper.js';

const parts = [
  ['HeavyVents', 0, 0.0, 18.105, 0.0],
  ['HeavySteel', 0, -0.00013, 0.79306, -0.17924],
  ['HeavyBody', 0, -0.00013, 11.82875, -0.00425],
  ['HeavyDark', 0, 1.93634, -1.46958, 0.00013],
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
  ['CatchPin', 0, 0.0, 27.885, 5.34335],
  ['CatchPin', 0, -0.0, 27.885, -5.34335, -1],
  ['ShipBody', 1, -0.00012, -7.25528, -2.2456],
  ['ShipTiles', 1, 6e-5, 0.088511, 0.58484],
  ['ShipDark', 1, 6e-5, -1.362671, -0.188266],
  ['ShipSteel', 1, 6e-5, -1.41195, -0.12108],
  ['ShipRaptor', 1, 0.0, -23.7703, 0.0],
  ['ShipMouthVacuum', 1, -5e-5, -24.3153, 0.75376],
  ['NearRail', 2, 0.14, 0.63903, 0.705],
  ['NearWalkway', 2, -4.03852, 0.8227, -1.30642],
  ['NearArmTruss', 2, -4.6, -7.51, -1.90122],
  ['FarRail', 3, 0.14, 0.63903, -0.705],
  ['FarWalkway', 3, -4.03852, 0.8227, 1.30642],
  ['FarArmTruss', 3, -4.6, -7.435, 1.90122],
  ['BocaDistrict', 4, -3220.0, -0.159962, 1050.0],
  ['CampusGroundWest', 4, -3610.546065, -0.007394, 1476.655993],
  ['CampusGroundEast', 4, -3234.712002, 0.127029, 1088.907676],
  ['Starfactory', 5, -3214.341505, 11.3, 1004.082161],
  ['BocaHighBays', 5, -3397.655732, 52.76, 1095.397497],
  ['BocaGirders', 5, -3312.737596, 35.71, 1199.631288],
  ['Stargate', 5, -3004.026342, 6.99, 904.446063],
  ['RocketGarden', 5, -3511.887959, 33.2, 1202.253472],
  ['BocaService', 5, -3096.324753, 45.23, 1022.135315],
  ['BocaCommons', 5, -3174.733872, 1.281509, 1020.178919],
  ['BocaVillage', 5, -2942.311646, 3.551674, 517.978859],
  ['BocaTraffic', 5, -2293.052728, 0.801466, 920.515539],
  ['Mount', 6, 0, 6.29486, 0],
  ['GantryPad', 6, 0, 1.3125, 0],
  ['GantryFrame', 6, -26, 74.2425, 0],
  ['GantryCrown', 6, -23.75, 142.41, 0],
  ['GantryBase', 6, -9.76527, 6.095, -0.96858],
  ['GantryAccess', 6, -25.87632, 70.9, 0.21768],
  ['GantryServices', 6, -31.185, 71.4, 2.27262],
  ['FarmTanks', 6, -25.74245, 3.91, -67.790816],
  ['FarmWorks', 6, -23.018429, 3.775, -59.79],
  ['RaptorThree', 7, 0, 1.382855, -0.040117],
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
    vertices[k + 3] = name === 'ShipTiles' ? 1.125 : name === 'ShipMouthVacuum' ? 1.25 : body;
    vertices[k + 4] = src[j + 3] * sign;
    vertices[k + 5] = src[j + 4];
    vertices[k + 6] = src[j + 5] * sign;
  }
  return { name, vertices, indices: new Uint32Array(data.slice(end)), body };
}

async function flatsMap() {
  const file = await fetch('/packages/textures/boca_tidal.jpg');
  if (!file.ok) throw Error('Missing Boca Chica tidal map');
  return createImageBitmap(await file.blob(), { colorSpaceConversion: 'none' });
}

const [models, tidal] = await Promise.all([Promise.all(parts.map(mesh)), flatsMap()]);

const surface = (tracing) => `
@group(0) @binding(4) var uncoated: texture_2d<f32>;
@group(0) @binding(6) var occluders: texture_depth_2d_array;
@group(0) @binding(7) var sunTest: sampler_comparison;

struct Finish {
  @builtin(position) position: vec4f,
  @location(0) local: vec3f,
  @location(1) normal: vec3f,
  @location(2) @interpolate(flat) nozzle: u32,
  @location(3) @interpolate(flat) body: f32,
}

fn install(local:vec3f,i:u32)->vec3f{
  let port=f.ports[i];
  let turn=normalize(port.xz)*select(1.,-1.,i>=13u && i<33u);
  return vec3f(turn.y*local.x+turn.x*local.z,local.y,turn.y*local.z-turn.x*local.x);
}

fn part(model:vec4f,i:u32)->vec4f{
  if(model.w!=7.){return model;}
  return vec4f(bell(install(model.xyz,i),i)+f.ports[i].xyz,select(0.,1.,i>=33u));
}

fn frame(x:vec3f,y:vec3f)->mat3x3f{
  return mat3x3f(x,y,cross(x,y));
}

fn hullBasis(ship:bool)->mat3x3f{
  return frame(select(f.lateral,f.transverse,ship),select(f.axis,f.nose,ship));
}

fn relative(p:vec4f,eye:vec3f)->vec3f{
  if(p.w>3.5){return p.xyz-eye;}
  if(p.w>=2.){
    let arm=f.arms[u32(p.w)-2u];
    return arm.origin.xyz-eye+frame(arm.right.xyz,arm.up.xyz)*p.xyz;
  }
  let ship=p.w>=1.;
  return select(f.booster,f.ship,ship)-eye+hullBasis(ship)*p.xyz;
}

fn sunSpace(p:vec3f)->vec4f{
  let light=normalize(f.sun.xyz);
  let horizontal=normalize(cross(vec3f(0.,1.,0.),light));
  let up=cross(light,horizontal);
  return vec4f(dot(horizontal,p)/39.,dot(up,p)/39.,.5-dot(light,p)/384.,1.);
}

@vertex
fn shadow(@location(0) model:vec4f,@builtin(instance_index) index:u32)->@builtin(position) vec4f{
  let p=part(model,index&63u);
  return sunSpace(relative(p,select(f.booster,f.ship,index>=64u)));
}

@vertex
fn project(@location(0) model:vec4f,@location(1) n:vec3f,@builtin(instance_index) i:u32)->Finish{
  let pos=part(model,i);
  var normal=n;
  if(model.w==7.){normal=install(n,i);if(directs(i)){normal=swivel(normal);}}
  let p=relative(pos,f.eye);
  let clip=vec4f(dot(p,f.right)/(f.lens*f.aspect),dot(p,f.up)/f.lens,.06,dot(p,f.forward));
  var nozzle=select(39u,i,model.w==7.);
  if(model.w==1.25){
    nozzle=select(select(36u,37u,model.x<0.),38u,model.z>1.);
  }
  return Finish(clip,pos.xyz,normal,nozzle,pos.w);
}

fn sunlightOnHull(v:vec3f,n:vec3f,layer:i32,cosine:f32)->f32{
  if(cosine<=0.){return 0.;}
  let p=sunSpace(v+n*(.024+.039*(1.-cosine)));
  let coord=p.xy*vec2f(.5,-.5)+.5;
  let inv=.58/vec2f(textureDimensions(occluders));
  let d=p.z-.000053;
  let a=textureSampleCompareLevel(occluders,sunTest,coord+inv*vec2f(.37,1.),layer,d);
  let b=textureSampleCompareLevel(occluders,sunTest,coord-inv*vec2f(.37,1.),layer,d);
  let c=textureSampleCompareLevel(occluders,sunTest,coord+inv*vec2f(1.,-.37),layer,d);
  let e=textureSampleCompareLevel(occluders,sunTest,coord-inv*vec2f(1.,-.37),layer,d);
  return .25*(a+b+c+e)*smoothstep(0.,.12,cosine);
}

fn chamber(rgb:vec3f,p:vec3f,n:vec3f,i:u32)->vec3f{
  let state=f.thermal[i];
  let adjacent=f.reflections[i];
  if(state.y+state.z+state.w+adjacent.w<.001){return rgb;}
  let port=f.ports[i];
  let along=select(vec3f(0.,1.,0.),swivel(vec3f(0.,1.,0.)),directs(i));
  let relative=p-port.xyz-bell(vec3f(0.),i);
  let scale=.5865/port.w;
  let height=dot(relative,along);
  let side=relative-along*height;
  let r=side*inverseSqrt(max(1e-6,dot(side,side)));
  let h=height*scale;
  let cone=1.-smoothstep(.91,1.36,h);
  let lip=1.-smoothstep(.008,.084,h);
  let inner=cone*smoothstep(.14,.73,-dot(n,r));
  let seed=f32(i)*8.3953;
  let pattern=heatGrain(p*vec3f(21.4,3.64,17.2)+seed);
  let grain=heatGrain(p*vec3f(47.1,20.2,36.4)+pattern.rgb*.73);
  let fleck=.74*(pattern.x-.5)+.26*(grain.w-.5);
  let hot=saturate(state.y*1.4);
  let jacket=saturate(state.z*1.64);
  let skin=saturate(jacket*(.57+.29*cone+.33*fleck));
  let oxide=mix(rgb,rgb*heatPatina(skin)+vec3f(.031,.011,.009)*skin,skin);
  let ribs=.5+.5*cos(81.*atan2(r.x+.00001,r.z)+.7*pattern.z);
  let glow=hot*hot*sqrt(hot)*(.86+.42*fleck+.1*ribs);
  let soak=smoothstep(.09,.68,h)*(1.-smoothstep(.78,1.29,h));
  let heat=mix(vec3f(.7,.095,.025),vec3f(1.,.49,.145),smoothstep(.35,.97,glow*(.62+.57*soak)));
  let rim=glow*(.032*cone+.112*lip+(.185+.677*soak)*inner);
  let w=f.sky.z;
  let relight=select(147.5,367.6,w>300.);
  let transient=select(-1.18,relight,(w>146. && i>=3u) || w>300.);
  let start=1.-smoothstep(.24,1.65,w-select(transient,142.05,i>=33u));
  let flame=mix(vec3f(.64,.76,1.),vec3f(1.,.44,.185),start);
  let bounce=clamp(dot(adjacent.xyz,n)+.21*adjacent.w,0.,1.);
  let spill=(.17+.4*cone+.07*fleck)*bounce;
  let reflected=flame*(spill+.076*state.w*(.25+cone)*(1.+fleck));
  let throat=vec3f(1.,.889,.719)*inner*state.w*(.28+.74*smoothstep(.1,1.,h));
  return oxide+(1.-oxide)*saturate(heat*rim+reflected+throat);
}

fn orbitLight(rgb:vec3f,pos:vec4f,n:vec3f,view:vec3f)->vec3f{
  let ship=pos.w>.5;
  let basis=hullBasis(ship);
  let rel=basis*pos.xyz;
  let wn=basis*n;
  let see=abs(dot(wn,view));
  let light=normalize(f.sun.xyz);
  let solar=dot(wn,light);
  let lit=sunlightOnHull(rel,wn,select(0,1,ship),solar);
  let bounce=vec3f(.051,.112,.2)*smoothstep(-.36,.95,-wn.y);
  let grazing=pow(1.-saturate(see),3.);
  if(pos.w==1.125){
    let roughness=heatGrain(pos.xyz*3.2).x-.5;
    let body=vec3f(.032,.036,.043)+rgb*.88;
    let panel=body*(.42+.77*lit+roughness*.115);
    return panel+bounce*.19+lit*vec3f(.096,.088,.074)*grazing;
  }
  let backing=mix(vec3f(.305,.365,.457),vec3f(.54,.607,.69),smoothstep(-.3,.96,-wn.y));
  let daylight=vec3f(1.07,1.037,.984)*(.838+.24*max(0.,solar));
  let diffuse=rgb*mix(backing,daylight,lit);
  let reflected=reflect(view,wn);
  let glint=max(.0,dot(reflected,light));
  let gloss=pow(glint,226.)*.55+pow(glint,25.)*.132;
  let rim=smoothstep(-.12,.11,-reflected.y);
  let horizon=exp(-abs(reflected.y+.136)*28.);
  let ocean=vec3f(.04,.116,.224)*rim+vec3f(.27,.39,.51)*horizon;
  let skyBounce=ocean*(.11+.64*grazing)+bounce*.134;
  let flash=vec3f(1.,.954,.856)*gloss*lit;
  return diffuse+(flash+skyBounce)*(1.-diffuse);
}

fn stagnation(rgb:vec3f,p:vec4f,n:vec3f,view:vec3f)->vec3f{
  let climb=rising();
  if(max(f.air.z,f.wind.w)<.028 || climb!=(p.w>=1.) || f.sky.x<0.){return rgb;}
  let y=select(35.7+p.y,26.-p.y,climb);
  let tip=1.-smoothstep(1.,select(13.,19.,climb),y);
  let heat=smoothstep(.028,select(.48,.15,climb),f.air.z);
  let facing=abs(dot(view,hullBasis(climb)*n));
  let edge=1.-smoothstep(.08,.69,facing);
  let pressure=saturate(.21+edge*.57+select(-n.y,n.y,climb)*.23);
  if(climb){return rgb+(1.-rgb)*vec3f(.161,.103,.062)*heat*tip*pressure;}
  let load=smoothstep(.034,.463,f.wind.w);
  let flow=f.wind.xyz/max(1.,length(f.wind.xyz));
  let windward=saturate(-dot(flow,hullBasis(false)*n));
  let wash=smoothstep(-.4,.6,windward);
  let envelope=1.-smoothstep(.5,17.,y);
  let mottling=field(p.xyz*vec3f(.47,.23,.47)).x;
  let rim=smoothstep(2.18,4.36,length(p.xz));
  let exposure=(.19+.35*wash+.56*pressure)*(.61+.55*mottling);
  let energy=load*envelope*exposure*(.42+.58*rim);
  return rgb+(1.-rgb)*vec3f(.83,.167,.023)*saturate(energy);
}

@fragment
fn weather(input: Finish)->@location(0) vec4f{
  let p=vec4f(input.local,input.body);
  let base=textureLoad(uncoated,vec2i(input.position.xy),0);
  if(p.w>3.5 && p.w<4.5){return vec4f(tidalFlat(base.rgb,p.xyz),base.a);}
  if(${tracing ? 'p.w>3.5 && p.w<5.5' : 'p.w>=2.'}){return base;}
  let n=input.normal*inverseSqrt(max(.000001,dot(input.normal,input.normal)));
  let view=ray(input.position.xy/vec2f(f.width,f.height));
  var rgb=base.rgb;
  if(p.w<.5){
    let worldNormal=hullBasis(false)*n;
    rgb=heatStain(rgb,p.xyz,n,abs(dot(view,worldNormal)));
  }
  let airless=smoothstep(2700.,18500.,f.sky.x);
  if(airless>0. && p.w<2.){
    rgb=mix(rgb,orbitLight(rgb,p,n,view),airless);
  }
  ${tracing ? 'rgb=traceLighting(rgb,p,n,view,input.position,input.nozzle);' : ''}
  if(p.w<2.){rgb=stagnation(rgb,p,n,view);}
  if(input.nozzle<39u && f.sky.x>=0.){
    rgb=chamber(rgb,p.xyz,n,input.nozzle);
  }
  return vec4f(rgb,base.a);
}
`;

export function weatherPass(device, format, uniform, noise, repeat, full, tracing) {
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
  const acceleration = tracing ? bindGeometry(device, models) : [];
  const module = device.createShaderModule({
    code: optics + temper + coast + surface(tracing) + (tracing ? lighting : ''),
    label: 'Starbase steel',
  });
  const buffers = [
    {
      arrayStride: 28,
      attributes: [
        { shaderLocation: 0, format: 'float32x4', offset: 0 },
        { shaderLocation: 1, format: 'float32x3', offset: 16 },
      ],
    },
  ];
  const visibility = tracing
    ? device.createRenderPipeline({
        label: 'Starbase visible surfaces',
        layout: 'auto',
        vertex: { module, entryPoint: 'project', buffers },
        depthStencil: { format: 'depth32float', depthWriteEnabled: true, depthCompare: 'greater' },
      })
    : null;
  const surfaces = tracing
    ? device.createBindGroup({
        layout: visibility.getBindGroupLayout(0),
        entries: [{ binding: 0, resource: { buffer: uniform } }],
      })
    : null;
  const field = noise.createView();
  const rays = tracing
    ? device.createRenderPipeline({
        label: 'Starbase ray traced light',
        layout: 'auto',
        vertex: { module, entryPoint: 'project', buffers },
        fragment: { module, entryPoint: 'illuminate', targets: [{ format: 'rgba8unorm' }] },
        depthStencil: { format: 'depth32float', depthWriteEnabled: false, depthCompare: 'equal' },
      })
    : null;
  const geometry = tracing
    ? device.createBindGroup({
        layout: rays.getBindGroupLayout(0),
        entries: [
          { binding: 0, resource: { buffer: uniform } },
          { binding: 1, resource: field },
          { binding: 2, resource: repeat },
          ...acceleration,
        ],
      })
    : null;
  let lightingTarget, lightingDepth, sampleLight;
  function resizeLight(width, height) {
    const size = [Math.ceil(width / 2), Math.ceil(height / 2)];
    if (lightingTarget?.width === size[0] && lightingTarget.height === size[1]) return;
    lightingTarget?.destroy();
    lightingDepth?.destroy();
    const usage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT;
    lightingTarget = device.createTexture({ size, format: 'rgba8unorm', usage });
    lightingDepth = device.createTexture({ size, format: 'depth32float', usage });
    sampleLight = [
      { binding: 10, resource: lightingTarget.createView() },
      { binding: 11, resource: lightingDepth.createView() },
    ];
  }
  const pipeline = device.createRenderPipeline({
    layout: 'auto',
    vertex: { module, entryPoint: 'project', buffers },
    fragment: { module, entryPoint: 'weather', targets: [{ format }] },
    depthStencil: { format: 'depth32float', depthWriteEnabled: true, depthCompare: 'greater' },
  });
  const shade = device.createRenderPipeline({
    label: 'Solar depth',
    layout: 'auto',
    vertex: { module, entryPoint: 'shadow', buffers },
    depthStencil: {
      format: 'depth32float',
      depthWriteEnabled: true,
      depthCompare: 'less',
      depthBias: 1,
      depthBiasSlopeScale: 1,
      depthBiasClamp: 0.00045,
    },
  });
  const solarInputs = device.createBindGroup({
    layout: shade.getBindGroupLayout(0),
    entries: [{ binding: 0, resource: { buffer: uniform } }],
  });
  const side = full ? 1536 : 1024;
  const photometer = device.createTexture({
    label: 'Super Heavy and Starship solar depth',
    size: [side, side, 2],
    format: 'depth32float',
    usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT,
  });
  const shadows = photometer.createView({ dimension: '2d-array' });
  const compare = device.createSampler({
    compare: 'less-equal',
    minFilter: 'linear',
    magFilter: 'linear',
  });
  const layers = [0, 1].map((baseArrayLayer) =>
    photometer.createView({ dimension: '2d', baseArrayLayer, arrayLayerCount: 1 }),
  );
  function begin(pass, program, group) {
    pass.setPipeline(program);
    pass.setBindGroup(0, group);
    pass.setVertexBuffer(0, vertex);
    pass.setIndexBuffer(index, 'uint32');
  }
  function sunPass(encoder, layer, stack) {
    const pass = encoder.beginRenderPass({
      colorAttachments: [],
      depthStencilAttachment: {
        view: layers[layer],
        depthLoadOp: 'clear',
        depthClearValue: 1,
        depthStoreOp: 'store',
      },
    });
    begin(pass, shade, solarInputs);
    const start = layer * 64;
    if (layer === 0 || stack) {
      pass.drawIndexed(end[0], 1, 0, 0, start);
      pass.drawIndexed(end[7] - end[6], 33, end[6], 0, start);
    }
    if (layer === 1 || stack) {
      pass.drawIndexed(end[1] - end[0], 1, end[0], 0, start);
      pass.drawIndexed(end[7] - end[6], 3, end[6], 0, start + 33);
    }
    pass.end();
  }
  function submit(pass, time) {
    if (time < 0) {
      pass.drawIndexed(end[5] - end[3], 1, end[3]);
    }
    if (time >= -4.9) {
      pass.drawIndexed(time < 20.95 ? end[1] : end[0]);
      pass.drawIndexed(end[7] - end[6], time < 20.95 ? 36 : 33, end[6]);
      if (time < 10.86 || time > 28.5) pass.drawIndexed(end[3] - end[1], 1, end[1]);
    }
    if (time < 10.86 || time > 28.5) pass.drawIndexed(end[6] - end[5], 1, end[5]);
  }
  return (encoder, target, source, depth, values) => {
    const time = values[3];
    if (values[236] > 2700) {
      const both = time < 20.95;
      const stack =
        both &&
        Math.hypot(values[16] - values[28], values[17] - values[29], values[18] - values[30]) < 207;
      sunPass(encoder, 0, stack);
      if (both) sunPass(encoder, 1, stack);
    }
    if (visibility) resizeLight(target.width, target.height);
    if (visibility && values[236] >= 0 && time >= -4.9) {
      const visible = encoder.beginRenderPass({
        colorAttachments: [],
        depthStencilAttachment: {
          view: sampleLight[1].resource,
          depthLoadOp: 'clear',
          depthClearValue: 0,
          depthStoreOp: 'store',
        },
      });
      begin(visible, visibility, surfaces);
      submit(visible, time);
      visible.end();
      const light = encoder.beginRenderPass({
        colorAttachments: [
          {
            view: sampleLight[0].resource,
            loadOp: 'clear',
            storeOp: 'store',
            clearValue: [0, 0, 0, 0],
          },
        ],
        depthStencilAttachment: { view: sampleLight[1].resource, depthReadOnly: true },
      });
      begin(light, rays, geometry);
      submit(light, time);
      light.end();
    }
    const inputs = device.createBindGroup({
      layout: pipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: { buffer: uniform } },
        { binding: 1, resource: field },
        { binding: 2, resource: repeat },
        { binding: 4, resource: target.createView() },
        { binding: 5, resource: flats },
        { binding: 6, resource: shadows },
        { binding: 7, resource: compare },
        ...(sampleLight ?? []),
      ],
    });
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ view: source.createView(), loadOp: 'load', storeOp: 'store' }],
      depthStencilAttachment: {
        view: depth,
        depthLoadOp: 'clear',
        depthStoreOp: 'store',
        depthClearValue: 0,
      },
    });
    begin(pass, pipeline, inputs);
    submit(pass, time);
    pass.end();
  };
}
