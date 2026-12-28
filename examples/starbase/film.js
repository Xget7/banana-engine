import { depthPass } from './depth.js';
import { exhaust } from './exhaust.js';
import { optics, readLens } from './optics.js';
import { ports } from './ports.js';
import { steam } from './steam.js';

const composite = `
@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var smoke: texture_2d<f32>;
@group(1) @binding(2) var fire: texture_2d<f32>;
@group(1) @binding(3) var bilinear: sampler;

fn hot(uv:vec2f)->vec3f {
  return textureSampleLevel(fire,bilinear,uv,0.0).rgb;
}

@fragment
fn finish(in:Screen)->@location(0) vec4f{
  let uv=in.uv;
  let pixelSize=1.0/vec2f(f.width,f.height);
  let emission=textureSampleLevel(fire,bilinear,uv,0.0);
  let gas=emission.rgb;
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
  let offset=heat*delta*(0.00145*min(0.77,intensity));
  let screenColor=textureSampleLevel(scene,bilinear,uv+offset,0.0).rgb;
  let average=(textureSampleLevel(scene,bilinear,uv+pixelSize*vec2f(1.0,0.0),0.0).rgb+
               textureSampleLevel(scene,bilinear,uv-pixelSize*vec2f(1.0,0.0),0.0).rgb+
               textureSampleLevel(scene,bilinear,uv+pixelSize*vec2f(0.0,1.0),0.0).rgb+
               textureSampleLevel(scene,bilinear,uv-pixelSize*vec2f(0.0,1.0),0.0).rgb)*0.25;
  let clarity=clamp((screenColor-average)*0.22,vec3f(-0.015),vec3f(0.015));
  var color=screenColor+clarity*(1.0-min(1.0,intensity*6.0));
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
  const values = new Float32Array(48 + ports.length * 4);
  values.set(ports.flat(), 48);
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
      usage: GPUTextureUsage.COPY_DST | GPUTextureUsage.TEXTURE_BINDING,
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
      if (state && !(state.usage & GPUTextureUsage.COPY_SRC)) {
        context.configure({ ...state, usage: state.usage | GPUTextureUsage.COPY_SRC });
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
      cover(encoder, mask);
      draw(cloud, mist, 3);
      draw(glow, jets, 6, values[15] > 0 || values[19] > 0 ? 39 : 0);
      draw(target, grade, 3, 1, images);
      device.queue.submit([encoder.finish()]);
    },
  };
}
