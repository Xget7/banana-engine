import { depthPass } from './depth.js';
import { exhaust } from './exhaust.js';
import { optics, readLens } from './optics.js';
import { ports } from './ports.js';
import { steam } from './steam.js';
import { weatherPass } from './steel.js';

const composite = `
@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var smoke: texture_2d<f32>;
@group(1) @binding(2) var fire: texture_2d<f32>;
@group(1) @binding(3) var bilinear: sampler;

fn hot(uv:vec2f)->vec3f {
  return textureSampleLevel(fire,bilinear,uv,0.0).rgb;
}

fn wash(uv:vec2f,source:vec4f)->vec3f{
  let d=ray(uv);
  let p=f.eye-f.booster+35.75*f.axis;
  let flat=p-f.axis*dot(p,f.axis);
  let offAxis=d-f.axis*dot(d,f.axis);
  let side=length(offAxis);
  let t=-dot(flat,offAxis)/max(.0001,side*side);
  let q=p+t*d;
  let transverse=cross(f.lateral,f.axis);
  let down=-dot(q,f.axis);
  let radius=4.65+.087*max(down,0.);
  let across=vec2f(dot(q,f.lateral),dot(q,transverse));
  let pan=length(across)/radius;
  let ramp=smoothstep(-.02,3.06,down)*smoothstep(.37,.67,side);
  let amplitude=ramp*(1.-smoothstep(.96,1.2,pan));
  let base=source.rgb;
  if(t<=0. || amplitude<.001){return base;}
  let altitude=down/(1.+.032*down);
  let flow=vec3f(across,.61*altitude-f.time*8.83);
  let curls=field(flow*.83);
  let billow=field(1.74*flow+1.38*curls.rgb);
  let seam=field(vec3f(flow.xy*6.2,flow.z*2.11)+3.7*billow.zxy+2.1*curls.xyw);
  let shear=field(vec3f(across*17.23,flow.z*3.75)+2.9*seam.gbr+2.4*billow.gbr);
  let scatter=saturate(.51+1.68*(curls.r-.5)+.75*(billow.z-.5)+.57*(seam.r-.5)+.31*(shear.g-.5));
  let falloff=1.-smoothstep(.17,1.09,pan+.25*(billow.r-.55));
  let cold=vec3f(.51,.68,1.16);
  let warm=vec3f(1.12,.82,.93);
  let glow=vec3f(.49,.36,.65)*falloff*scatter;
  let ribbon=pow(max(.0,(seam.r+shear.r)*.5),3.);
  let drift=mix(cold,warm,saturate(.95*falloff-.37+.77*billow.r+.22*(seam.r-.5)));
  let scale=(.26+.44*scatter+.54*ribbon)*(.75+.25*falloff);
  let g=base*drift*scale+glow*min(1.,base.b*2.);
  return mix(base,g,amplitude);
}

fn seatShade(dir:vec3f)->f32{
  if(f.eye.y<=f.railTop || dir.y>=-.001){return 1.;}
  let t=(f.railTop-f.eye.y)/dir.y;
  let point=f.eye+t*dir;
  let side=sign(point.z);
  if(abs(abs(point.z)-6.)>.483){return 1.;}
  let shoe=f.booster+27.*f.axis+side*6.*cross(f.lateral,f.axis);
  let gap=max(0.,shoe.y-f.railTop);
  if(gap>1.){return 1.;}
  let v=abs(point.xz-shoe.xz)-vec2f(.744,.418);
  let outside=length(max(v,vec2f(0.)))+min(max(v.x,v.y),0.);
  let radius=.068+gap*.78;
  let penumbra=1.-smoothstep(-.023,radius,outside);
  let term=1.-smoothstep(.0,.97,gap);
  let h=gap+.085;
  let projection=point.xz+f.sun.xz*gap/max(.025,f.sun.y);
  let span=abs(projection-shoe.xz)-vec2f(.744,.418);
  let sunlit=smoothstep(.025,.15,f.sun.y);
  let direct=sunlit*(1.-smoothstep(-.012,.036+.073*gap,max(span.x,span.y)));
  let entry=(f.eye.y-shoe.y)/max(.001,-dir.y);
  let raypoint=abs(f.eye.xz+max(0.,entry)*dir.xz-shoe.xz);
  let blocker=step(0.,entry)*step(raypoint.x,.747)*step(raypoint.y,.418);
  let contact=.63*penumbra*exp(-3.6*gap);
  let broad=.30*(1.-smoothstep(-.13,.43+h,outside));
  return 1.-term*min(.93,contact+broad+.22*direct)*(1.-blocker);
}

@fragment
fn finish(in:Screen)->@location(0) vec4f{
  let uv=in.uv;
  let pixelSize=1.0/vec2f(f.width,f.height);
  let emission=textureSampleLevel(fire,bilinear,uv,0.0);
  var gas=emission.rgb;
  if(f.engines>16. && f.time>4.2 && gas.b>.005){
    gas=wash(uv,emission)*(1.-.092*min(1.,emission.a));
  }
  let vapor=textureSampleLevel(smoke,bilinear,uv,0.0)*(1.0-0.87*min(1.0,emission.a));
  var aura=vec3f(0);
  let delta=vec2f(1.0/f.aspect,1.0);
  for(var i=0;i<13;i++){
    let a=f32(i)*2.399963;
    let p=uv+delta*vec2f(cos(a),sin(a))*(0.002+0.00021*f32(i*i));
    aura+=min(hot(p),vec3f(1.7));
  }
  aura*=0.033;
  let intensity=dot(gas+aura,vec3f(0.42,0.44,0.14));
  let heat=field(vec3f(uv*vec2f(230.0*f.aspect,64.0),f.time*23.0)).xy-0.5;
  let boil=field(vec3f(uv*vec2f(88.*f.aspect,54.)+heat*.27,f.time*14.33)).zw-.5;
  let shimmer=(heat+boil*1.4)*delta*(.00093+.00165*smoothstep(.23,.88,intensity));
  let offset=shimmer*smoothstep(.01,.35,intensity);
  let screenColor=textureSampleLevel(scene,bilinear,uv+offset,0.0).rgb;
  let average=(textureSampleLevel(scene,bilinear,uv+pixelSize*vec2f(1.0,0.0),0.0).rgb+
               textureSampleLevel(scene,bilinear,uv-pixelSize*vec2f(1.0,0.0),0.0).rgb+
               textureSampleLevel(scene,bilinear,uv+pixelSize*vec2f(0.0,1.0),0.0).rgb+
               textureSampleLevel(scene,bilinear,uv-pixelSize*vec2f(0.0,1.0),0.0).rgb)*0.25;
  let clarity=clamp((screenColor-average)*0.22,vec3f(-0.015),vec3f(0.015));
  var color=screenColor+clarity*(1.0-min(1.0,intensity*6.0));
  if(f.time<0.){
    let view=ray(uv);
    let elevation=max(0.,-view.y);
    let distance=min(25000.,f.eye.y/max(.001,elevation));
    let shore=smoothstep(.0,.083,elevation);
    let sky=vec3f(.694,.762,.813)+vec3f(.143,.068,-.041)*(.6+.4*dot(view,normalize(f.sun.xyz)));
    let luma=dot(color,vec3f(.2126,.7152,.0722));
    let exposure=1.+.575*(1.-smoothstep(.17,.79,luma));
    let land=saturate((color*vec3f(1.05,1.075,1.05)-.031)*exposure+vec3f(.073,.071,.068));
    let air=1.-exp(-max(0.,distance-315.)*.000079);
    let haze=pow(max(0.,1.-abs(view.y)*7.4),2.);
    let moist=field(vec3f(view.xz*16.,view.y*10.)).x;
    let horizon=(1.-smoothstep(-.05,.22,view.y))*(.39+.085*moist+.313*haze);
    let bank=smoothstep(.085,.24,elevation)*(1.-smoothstep(.32,.72,elevation));
    let bounce=vec3f(1.,.879,.74)*(.012*bank+.023*haze);
    color=mix(mix(color,sky,horizon),mix(land,sky,air),shore)+bounce;
  }
  if(f.time>32. && abs(f.eye.z)<28. && abs(f.booster.y+27.-f.railTop)<1.){
    color*=seatShade(ray(uv));
  }
  if(f.time>=12.35 && f.time<24.37){
    let v=ray(uv);
    let depth=vehicleDepth(v,uv);
    if(depth>550.){
      let air=select(.32,.69,f.time<17.4);
      let cloud=smoothstep(.44,.92,dot(color,vec3f(.3,.48,.22)));
      let lift=smoothstep(.055,.235,color.b);
      let scatter=color*vec3f(.62,.84,1.085)+vec3f(.016,.107,.265)*lift;
      color=mix(color,scatter,(1.-cloud*.46)*air);
    }
  }
  if(f.time>23.){
    let opacity=1.-exp(-.98*max(0.,gas.b-.3*gas.r));
    color*=mix(vec3f(1.),vec3f(.28,.556,.893),opacity*(1.-min(1.,emission.a)));
  }
  let flare=gas+aura*vec3f(0.45,0.416,0.4);
  color=vec3f(1.0)-(1.0-color)*exp(-flare);
  color=color*(1.0-vapor.a)+vapor.rgb;
  let luma=dot(color,vec3f(0.2126,0.7152,0.0722));
  let shade=smoothstep(0.05,0.85,luma);
  let lift=mix(vec3f(0.012,0.022,0.039),vec3f(0.026,0.016,-0.003),shade);
  let edge=uv-vec2f(0.5);
  let grain=(hash(in.position.xy+floor(f.time*48.0))-0.5)*0.0065;
  let graded=(color-0.36)*1.065+0.36+lift;
  let outColor=graded*(1.0-0.19*dot(edge,edge))+grain;
  return vec4f(saturate(outColor),1.0);
}
`;

export function attach({ canvas, query, fire }) {
  let started = false;
  function progress({ state }) {
    if (started || state === 'loading') return;
    started = true;
    fire('Launch', options.has('cinema'));
  }
  const options = new URLSearchParams(query);
  const context = canvas.getContext('webgpu');
  const config = context?.getConfiguration?.();
  if (!config || options.has('raw')) return { progress };
  const { device, format } = config;
  const full = options.has('cinema');
  const values = new Float32Array(80 + ports.length * 4);
  values.set(ports.flat(), 80);
  values[27] = Number(full);
  const uniform = device.createBuffer({
    size: values.byteLength,
    usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
  });
  const noise = device.createTexture({
    size: [64, 64, 64],
    dimension: '3d',
    format: 'rgba8unorm',
    usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
  });
  const data = new Uint8Array(64 * 64 * 64 * 4);
  let random = 43219;
  for (let i = 0; i < data.length; i++) {
    random ^= random << 13;
    random ^= random >>> 17;
    random ^= random << 5;
    data[i] = random >>> 24;
  }
  device.queue.writeTexture(
    { texture: noise },
    data,
    { bytesPerRow: 256, rowsPerImage: 64 },
    [64, 64, 64],
  );
  const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  const repeat = device.createSampler({
    magFilter: 'linear',
    minFilter: 'linear',
    addressModeU: 'repeat',
    addressModeV: 'repeat',
    addressModeW: 'repeat',
  });
  const fs = GPUShaderStage.FRAGMENT,
    both = fs | GPUShaderStage.VERTEX;
  const inputs = device.createBindGroupLayout({
    entries: [
      { binding: 0, visibility: both, buffer: { type: 'uniform' } },
      { binding: 1, visibility: fs, texture: { viewDimension: '3d' } },
      { binding: 2, visibility: fs, sampler: {} },
      { binding: 3, visibility: fs, texture: { sampleType: 'depth' } },
    ],
  });
  function group(layout, resources) {
    return device.createBindGroup({
      layout,
      entries: resources.map((resource, binding) => ({ resource, binding })),
    });
  }
  const patina = weatherPass(device, format, uniform, noise, repeat);
  const cover = depthPass(device, uniform);
  let shared, depth, mask;
  const layers = device.createBindGroupLayout({
    entries: [
      ...[0, 1, 2].map((binding) => ({ binding, visibility: fs, texture: {} })),
      { binding: 3, visibility: fs, sampler: {} },
    ],
  });
  const add = { srcFactor: 'one', dstFactor: 'one', operation: 'add' };
  function pipeline(src, fragment, target, vertex = 'screen') {
    const module = device.createShaderModule({ code: optics + src, label: `Starbase ${fragment}` });
    const layout = device.createPipelineLayout({
      bindGroupLayouts: fragment === 'finish' ? [inputs, layers] : [inputs],
    });
    return device.createRenderPipeline({
      label: fragment,
      layout,
      vertex: { module, entryPoint: vertex },
      fragment: { module, entryPoint: fragment, targets: [target] },
    });
  }
  const mist = pipeline(steam, 'vapor', { format: 'rgba16float' });
  const jets = pipeline(
    exhaust,
    'gases',
    { format: 'rgba16float', blend: { color: add, alpha: add } },
    'nozzle',
  );
  const grade = pipeline(composite, 'finish', { format });
  let source,
    cloud,
    glow,
    images,
    frames = 0,
    valid = false;
  function resize(width, height) {
    for (const image of [source, cloud, glow, depth]) image?.destroy();
    depth = device.createTexture({
      size: [width, height],
      format: 'depth32float',
      usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING,
    });
    mask = depth.createView();
    shared = group(inputs, [{ buffer: uniform }, noise.createView(), repeat, mask]);
    source = device.createTexture({
      size: [width, height],
      format,
      usage:
        GPUTextureUsage.COPY_DST |
        GPUTextureUsage.TEXTURE_BINDING |
        GPUTextureUsage.RENDER_ATTACHMENT,
    });
    function layer(scale) {
      return device.createTexture({
        size: [Math.ceil(width / scale), Math.ceil(height / scale)],
        format: 'rgba16float',
        usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING,
      });
    }
    cloud = layer(full ? 2 : 3);
    glow = layer(1);
    images = group(layers, [source.createView(), cloud.createView(), glow.createView(), sampler]);
  }
  return {
    progress,
    frame() {
      const state = context.getConfiguration();
      const access = GPUTextureUsage.COPY_SRC | GPUTextureUsage.TEXTURE_BINDING;
      if (state && (state.usage & access) !== access) {
        context.configure({ ...state, usage: state.usage | access });
      }
    },
    read(lines) {
      valid = readLens(lines, values, canvas.width, canvas.height) || valid;
      if (window.rookLoad.frames === frames || !valid) return;
      frames = window.rookLoad.frames;
      const target = context.getCurrentTexture();
      const { width, height } = target;
      if (!source || source.width !== width || source.height !== height) resize(width, height);
      device.queue.writeBuffer(uniform, 0, values);
      const encoder = device.createCommandEncoder();
      encoder.copyTextureToTexture({ texture: target }, { texture: source }, [width, height]);
      function draw(output, program, count, instances = 1, material = null) {
        const pass = encoder.beginRenderPass({
          colorAttachments: [
            {
              view: output.createView(),
              loadOp: 'clear',
              clearValue: [0, 0, 0, 0],
              storeOp: 'store',
            },
          ],
        });
        if (instances) {
          pass.setPipeline(program);
          pass.setBindGroup(0, shared);
          if (material) pass.setBindGroup(1, material);
          pass.draw(count, instances);
        }
        pass.end();
      }
      patina(encoder, target, source, mask, values[3]);
      cover(encoder, mask);
      draw(cloud, mist, 3);
      const cooling = values[47] > 0 && values[3] - values[47] < 0.46;
      draw(glow, jets, 6, values[15] > 0 || values[19] > 0 || cooling ? 39 : 0);
      draw(target, grade, 3, 1, images);
      device.queue.submit([encoder.finish()]);
    },
  };
}
