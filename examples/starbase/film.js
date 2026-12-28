const shader = `
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var linearSampler: sampler;

@vertex
fn vertex(@builtin(vertex_index) i:u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

fn bright(uv: vec2f) -> vec3f {
  let s = textureSampleLevel(scene, linearSampler, uv, 0.0).rgb;
  return s * smoothstep(0.74, 1.0, dot(s, vec3f(0.27,0.65,0.08)));
}

@fragment
fn film(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(scene));
  let uv = p.xy / size;
  let c = textureLoad(scene, vec2i(p.xy), 0).rgb;
  let edge = uv - vec2f(0.5);
  let radius = vec2f(1.0, 0.72) * size.y / size;
  var glow = vec3f(0);
  for (var i = 0; i < 12; i++) {
    let a = f32(i) * 2.399963;
    let v = vec2f(cos(a), sin(a));
    glow += bright(uv + radius * v * (0.002 + f32(i) * 0.0015));
  }
  let luma = dot(c, vec3f(0.2126,0.7152,0.0722));
  let lift = mix(vec3f(0.022,0.034,0.046), vec3f(0.06,0.025,-0.012), smoothstep(0.09,0.88,luma));
  let tone = (c - 0.42) * 1.11 + 0.42 + lift;
  let shaded = tone * (1.0 - 0.34 * dot(edge,edge));
  let light = glow * vec3f(0.018,0.012,0.008) * (1.0 - luma);
  return vec4f(saturate(shaded + light), 1.0);
}`;

export function attach({ canvas, query, fire }) {
  let started = false;
  function progress({ state }) {
    if (started || state === 'loading') return;
    started = true;
    fire('Launch');
  }
  return { progress, ...grade(canvas, query) };
}

function grade(canvas, query) {
  if (new URLSearchParams(query).has('raw')) return {};
  const context = canvas.getContext('webgpu');
  const config = context?.getConfiguration?.();
  if (!config) return {};
  const { device, format } = config;
  const module = device.createShaderModule({ code: shader, label: 'Starbase film' });
  const pipeline = device.createRenderPipeline({
    layout: 'auto',
    vertex: { module, entryPoint: 'vertex' },
    fragment: { module, entryPoint: 'film', targets: [{ format }] },
  });
  const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  let source,
    bindings,
    frames = 0;
  return {
    frame() {
      const state = context.getConfiguration();
      if (state && !(state.usage & GPUTextureUsage.COPY_SRC)) {
        context.configure({ ...state, usage: state.usage | GPUTextureUsage.COPY_SRC });
      }
    },
    read() {
      if (window.rookLoad.frames === frames) return;
      frames = window.rookLoad.frames;
      const target = context.getCurrentTexture();
      const { width, height } = target;
      if (!source || source.width !== width || source.height !== height) {
        source?.destroy();
        source = device.createTexture({
          size: [width, height],
          format,
          usage: GPUTextureUsage.COPY_DST | GPUTextureUsage.TEXTURE_BINDING,
        });
        bindings = device.createBindGroup({
          layout: pipeline.getBindGroupLayout(0),
          entries: [
            { binding: 0, resource: source.createView() },
            { binding: 1, resource: sampler },
          ],
        });
      }
      const encoder = device.createCommandEncoder();
      encoder.copyTextureToTexture({ texture: target }, { texture: source }, [width, height]);
      const pass = encoder.beginRenderPass({
        colorAttachments: [
          {
            view: target.createView(),
            loadOp: 'clear',
            clearValue: [0, 0, 0, 1],
            storeOp: 'store',
          },
        ],
      });
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, bindings);
      pass.draw(3);
      pass.end();
      device.queue.submit([encoder.finish()]);
    },
  };
}
