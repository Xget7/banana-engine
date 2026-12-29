import { chapters } from './chapters.js';
import { combustion, refraction } from './combustion.js';
import { depthPass } from './depth.js';
import { exhaust } from './exhaust.js';
import { lensSize, optics, readLens, streaming } from './optics.js';
import { atlas, globe, locate } from './planet.js';
import { ports } from './ports.js';
import { steam } from './steam.js';
import { weatherPass } from './steel.js';

const composite = `
@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var smoke: texture_2d<f32>;
@group(1) @binding(2) var fire: texture_2d<f32>;
@group(1) @binding(3) var bilinear: sampler;
@group(1) @binding(9) var weather: texture_2d<f32>;

fn hot(uv:vec2f)->vec3f {
  return textureSampleLevel(fire,bilinear,uv,0.0).rgb;
}

${refraction}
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
  let ramp=smoothstep(.54,8.06,down)*smoothstep(.37,.67,side);
  let amplitude=ramp*(1.-smoothstep(.96,1.2,pan));
  let base=source.rgb;
  if(t<=0. || amplitude<.001){return base;}
  let altitude=down/(1.+.032*down);
  let flow=vec3f(across,.61*altitude-flowClock()*8.83);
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
  return mix(base,g,amplitude*.54);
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

fn photograph(uv:vec2f,offset:vec2f,pixelSize:vec2f,intensity:f32,depth:f32)->vec3f{
  let center=textureSampleLevel(scene,bilinear,uv+offset,0.).rgb;
  let focus=distance(f.booster,f.eye);
  let nearField=1.-smoothstep(1250.,2300.,eyeHeight());
  let pupil=smoothstep(-3.,0.,f.time)*nearField;
  let coc=saturate(1.-(focus+20.)/max(.1,depth));
  let radius=coc*pupil*f.height*.0018;
  if(f.detail>.5 && f.sky.x>=0. && radius>.32){
    let lens=vec2f(1.,.91)*pixelSize*max(.6,radius);
    let disk=array<vec2f,6>(vec2f(.94,.22),vec2f(.31,.92),vec2f(-.63,.7),
      vec2f(-.94,-.22),vec2f(-.31,-.92),vec2f(.63,-.7));
    var color=center*1.45;
    var weight=1.45;
    for(var i=0;i<6;i++){
      let at=clamp(uv+offset+disk[i]*lens,.5*pixelSize,vec2f(1.)-.5*pixelSize);
      let inv=textureLoad(silhouettes,vec2i(at*vec2f(f.width,f.height)),0);
      let far=1.-smoothstep(.046,.055,inv*focus);
      color+=textureSampleLevel(scene,bilinear,at,0.).rgb*far;
      weight+=far;
    }
    return mix(center,color/weight,smoothstep(.32,1.15,radius));
  }
  let average=(textureSampleLevel(scene,bilinear,uv+pixelSize*vec2f(1.,0.),0.).rgb+
               textureSampleLevel(scene,bilinear,uv-pixelSize*vec2f(1.,0.),0.).rgb+
               textureSampleLevel(scene,bilinear,uv+pixelSize*vec2f(0.,1.),0.).rgb+
               textureSampleLevel(scene,bilinear,uv-pixelSize*vec2f(0.,1.),0.).rgb)*.25;
  let clarity=clamp((center-average)*.22,vec3f(-.015),vec3f(.015));
  return center+clarity*(1.-min(1.,intensity*6.));
}

fn compression(d:vec3f,depth:f32,px:vec2f)->vec4f{
  if(f.sky.x<0. || f.air.z<.026 || f.air.x<1.22 || f.wind.y<=0.){return vec4f(0.);}
  let wind=normalize(f.wind.xyz);
  let power=smoothstep(1.22,2.68,f.air.x)*smoothstep(.026,.455,f.air.z);
  let axis=f.axis;
  let origin=f.eye-f.booster+35.7*axis;
  let view=origin-10.*axis;
  let near=-dot(view,d);
  let closest=view+near*d;
  let chord=18.*18.-dot(closest,closest);
  if(chord<=0. || near<0. || depth<near-18.){return vec4f(0.);}
  let half=sqrt(chord);
  let end=min(half,depth-near);
  if(end<=-half){return vec4f(0.);}
  let side=wind-axis*dot(axis,wind);
  let dt=(half+end)/26.;
  let start=-half+dt*(.5+.39*(hash(floor(px))-.5));
  let t=flowClock();
  var red=0.;
  var amber=0.;
  for(var i=0;i<26;i++){
    let p=closest+10.*axis+d*(start+f32(i)*dt);
    let y=dot(p,axis);
    if(y< -3. || y>26.){continue;}
    let run=max(0.,y);
    let off=p-axis*y;
    let r=length(off-side*run*.72);
    if(r>7.+.34*run){continue;}
    let uvw=vec3f((off-side*.72*run).xz*.46,y*.255-6.9*t);
    let eddy=field(uvw);
    let thread=field(uvw*vec3f(2.8,2.8,1.82)+eddy.zyw*1.37+t*.7);
    let fine=field(uvw*vec3f(6.2,6.2,3.7)+thread.gba*1.64-eddy.gbr);
    let grain=eddy.x+.62*(thread.y-.5)+.43*(fine.w-.5);
    let flank=dot(side,off);
    let front=y+1.48-.06*r*r+flank*.87+.38*(grain-.5);
    let leading=exp(-3.*front*front)*smoothstep(3.,4.75,r)*(1.-smoothstep(5.07,6.,r));
    let life=12.+11.*power;
    let mixout=smoothstep(-1.,2.,front)*(1.-smoothstep(3.,life+6.*(grain-.5),run));
    let radius=4.76+.13*run+(.65+.16*run)*(grain-.5);
    let ring=(r-radius)/(.53+run*.081);
    let rim=exp(-ring*ring)*mixout;
    let core=leading*(.36+.65*grain)+rim*exp(-.165*run)*(.17+.88*thread.z);
    let tail=rim*smoothstep(.25,.88,grain+.33*(thread.y-.5));
    let facing=clamp(.86-.47*flank,.36,1.21);
    red+=dt*(.46*core+.34*tail)*facing;
    amber+=dt*(.28*core+.084*tail*fine.b)*facing;
  }
  let color=vec3f(1.18*red,.94*amber,.142*amber)*power;
  return vec4f(color,1.-exp(-.78*red*power));
}

fn slipstream(d:vec3f,depth:f32)->vec3f{
  if(f.sky.x<0. || f.air.y<1000. || f.air.x<.8){return vec3f(0.);}
  let climb=rising();
  let transonic=smoothstep(.81,.975,f.air.x)*(1.-smoothstep(1.06,1.31,f.air.x));
  let pressure=smoothstep(18000.,32000.,f.air.y);
  let fog=transonic*pressure*select(.28,1.,climb);
  let heating=smoothstep(.042,.42,f.air.z);
  if(fog+heating<.001){return vec3f(0.);}
  let along=select(f.axis,-f.nose,climb);
  let origin=f.eye-select(f.booster,f.ship,climb)+along*select(35.7,26.,climb);
  let across=d-along*dot(along,d);
  let lateral=dot(across,across);
  if(lateral<.09){return vec3f(0.);}
  let t=-dot(origin,across)/lateral;
  if(t<0. || t>depth+23.){return vec3f(0.);}
  let q=origin+t*d;
  let y=dot(q,along);
  let r=length(q-along*y);
  if(y< -5. || y>64. || r>24.){return vec3f(0.);}
  let run=y-select(2.,11.8,climb);
  let thread=vec3f(r*.59,run*.28-21.*flowClock(),t*.16);
  let fine=field(thread*2.1);
  let gust=field(thread*.56+fine.yzx*.51);
  let boundary=4.75+.46*run+1.6*(gust.r-.5);
  let thickness=1.4+.23*max(0.,run);
  let rim=(r-boundary)/thickness;
  let radial=exp(-rim*rim)+.24*(1.-smoothstep(.7,1.05,r/max(4.8,boundary)));
  let wall=smoothstep(-1.,6.,run)*(1.-smoothstep(9.,34.,run));
  let front=smoothstep(-1.3,2.,depth-t+.84*boundary);
  let vapor=fog*wall*radial*front*(.119+.224*gust.r+.095*fine.a);
  let nose=select(4.68,4.62*smoothstep(-4.,13.,y),climb);
  let band=exp(-.64*abs(r-nose-.33))*smoothstep(-2.,0.,y)*(1.-smoothstep(3.,26.,y));
  let distortion=heating*band*vec2f(6./f.width,6./f.height)*(fine.zy+gust.xw-1.);
  return vec3f(distortion,vapor);
}

@fragment
fn finish(in:Screen)->@location(0) vec4f{
  let uv=in.uv;
  let pixelSize=1.0/vec2f(f.width,f.height);
  let emission=textureSampleLevel(fire,bilinear,uv,0.0);
  let haze=heatHaze(uv,emission);
  let d=ray(uv);
  let depth=vehicleDepth(d,uv);
  let air=slipstream(d,depth);
  let offset=haze.offset+air.xy;
  let aura=haze.glow;
  var gas=hot(uv+haze.bend);
  if(!scoped() && f.engines>16. && f.time>4.2 && !rising() && gas.b>.005){
    gas=wash(uv,emission)*(1.-.092*min(1.,emission.a));
  }
  let vapor=textureSampleLevel(smoke,bilinear,uv+.72*offset,0.0)*(1.0-0.87*min(1.0,emission.a));
  let intensity=dot(gas+aura,vec3f(0.42,0.44,0.14));
  var color=photograph(uv,offset,pixelSize,intensity,depth);
  if(f.time<0.){
    let view=ray(uv);
    let existing=color;
    let elevation=max(0.,-view.y);
    let distance=min(25000.,f.eye.y/max(.001,elevation));
    let shore=smoothstep(.0,.083,elevation);
    let sky=vec3f(.628,.766,.885)+vec3f(.154,.078,-.025)*(.6+.4*dot(view,normalize(f.sun.xyz)));
    let luma=dot(color,vec3f(.2126,.7152,.0722));
    let exposure=1.+.274*(1.-smoothstep(.17,.79,luma));
    let land=saturate((color*vec3f(1.05,1.075,1.05)-.031)*exposure+vec3f(.034,.033,.027));
    let air=1.-exp(-max(0.,distance-400.)*.000049);
    let haze=pow(max(0.,1.-abs(view.y)*7.4),2.);
    let moist=field(vec3f(view.xz*16.,view.y*10.)).x;
    let horizon=(1.-smoothstep(-.05,.22,view.y))*(.235+.065*moist+.357*haze);
    let bank=smoothstep(.085,.24,elevation)*(1.-smoothstep(.32,.72,elevation));
    let bounce=vec3f(1.,.879,.74)*(.012*bank+.023*haze);
    let finish=mix(mix(color,sky,horizon),mix(land,sky,air),shore)+bounce;
    let approach=smoothstep(.0,4.6,-f.time);
    let weight=select(approach,1.,f.sky.x<0.);
    color=mix(existing,finish,weight);
  }
  if(f.time>32. && abs(f.eye.z)<28. && abs(f.booster.y+27.-f.railTop)<1.){
    color*=seatShade(ray(uv));
  }
  if(f.sky.x>=0.){
    let h=eyeHeight()*.001;
    if(h>1.6 && depth>82000.){
      color=aloft(ray(uv+offset),h,color);
    }
    color=shorelineMist(d,h,depth,color);
    if(h<14.){color=sunlight(uv,d,color);}
  }
  if(f.sky.x<0. && f.time>=12.35 && f.time<24.37){
    if(depth>550.){
      let air=select(.32,.69,f.time<17.4);
      let cloud=smoothstep(.44,.92,dot(color,vec3f(.3,.48,.22)));
      let lift=smoothstep(.055,.235,color.b);
      let scatter=color*vec3f(.62,.84,1.085)+vec3f(.016,.107,.265)*lift;
      color=mix(color,scatter,(1.-cloud*.46)*air);
    }
  }
  let background=textureSampleLevel(weather,bilinear,uv+offset,0.);
  color=background.rgb+color*(1.-background.a);
  let shock=compression(d,depth,in.position.xy);
  color=1.-(1.-color*mix(vec3f(1.),vec3f(.98,.51,.34),shock.a))*exp(-shock.rgb);
  color=mix(color,vec3f(.909,.943,.995),air.z);
  if(f.time>23.){
    let opacity=1.-exp(-.98*max(0.,gas.b-.3*gas.r));
    color*=mix(vec3f(1.),vec3f(.28,.556,.893),opacity*(1.-min(1.,emission.a)));
  }
  if(f.sky.x>=0. && f.sky.z>360.){
    let fuel=1.-exp(-1.15*max(0.,gas.r-1.45*gas.b));
    color*=mix(vec3f(1.),vec3f(.95,.5,.1),fuel*(1.-min(1.,emission.a)));
  }
  var foreground=vapor;
  if(rising()){
    if(f.sky.x>20. && f.sky.x<450. && vapor.a>.001){
      let d=ray(uv);
      let along=dot(f.booster.xz-f.eye.xz,d.xz)/max(.0001,dot(d.xz,d.xz));
      let high=f.eye.y+max(along,0.)*d.y;
      let reveal=smoothstep(29.,98.,high)*smoothstep(24.,78.,f.sky.x);
      let share=clamp(reveal*vapor.a,0.,.988);
      let back=share/max(.0001,1.-vapor.a+share);
      color=mix(color,vapor.rgb/vapor.a,back);
      foreground*=1.-reveal;
    }
    let glow=max(gas.r,max(gas.g,gas.b));
    let warmth=saturate((gas.r-.8*gas.b)/max(.04,glow));
    let veil=(1.-exp(-1.35*max(0.,glow-.04)))*(1.-min(1.,emission.a));
    color*=mix(vec3f(1.),mix(vec3f(.58,.54,.78),vec3f(.93,.58,.34),warmth),veil);
  }
  let flare=gas+aura*vec3f(0.45,0.416,0.4);
  if(scoped() && rising()){
    let hood=smoothstep(.15,.77,emission.a)*smoothstep(.02,.46,f.wake[13].x);
    let transmission=mix(vec3f(1.),vec3f(.7,.68,.567),hood);
    let discharge=mix(vec3f(1.),vec3f(.982,.901,.777),hood);
    color=vec3f(1.)-(1.-color*transmission)*exp(-flare*discharge);
  }else{
    color=vec3f(1.0)-(1.0-color)*exp(-flare);
  }
  color=color*(1.0-foreground.a)+foreground.rgb;
  let luma=dot(color,vec3f(0.2126,0.7152,0.0722));
  let shade=smoothstep(0.05,0.85,luma);
  let lift=mix(vec3f(0.012,0.022,0.039),vec3f(0.026,0.016,-0.003),shade);
  let edge=uv-vec2f(0.5);
  let grain=(hash(in.position.xy+floor(flowClock()*48.0))-0.5)*0.0065;
  let graded=(color-0.36)*1.065+0.36+lift;
  let outColor=graded*(1.0-0.19*dot(edge,edge))+grain;
  return vec4f(saturate(outColor),1.0);
}
`;

export function attach(api) {
  const { canvas, query } = api;
  const options = new URLSearchParams(query);
  const controls = chapters(api, options);
  const { key, progress } = controls;
  const context = canvas.getContext('webgpu');
  const config = context?.getConfiguration?.();
  if (!config || options.has('raw')) return { key, progress };
  const { device, format } = config;
  const full = options.has('cinema');
  const values = new Float32Array(lensSize);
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
  const sampler = device.createSampler({
    magFilter: 'linear',
    minFilter: 'linear',
    mipmapFilter: 'linear',
  });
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
  const maps = atlas(device);
  const tracing = options.has('raytrace') ? options.get('raytrace') !== '0' : full;
  const patina = weatherPass(device, format, uniform, noise, repeat, full, tracing);
  const cover = depthPass(device, uniform);
  let shared, depth, mask;
  const layers = device.createBindGroupLayout({
    entries: [
      ...[0, 1, 2].map((binding) => ({ binding, visibility: fs, texture: {} })),
      { binding: 3, visibility: fs, sampler: {} },
      ...[4, 5, 6, 7, 8, 9].map((binding) => ({ binding, visibility: fs, texture: {} })),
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
      fragment: {
        module,
        entryPoint: fragment,
        targets: Array.isArray(target) ? target : [target],
      },
    });
  }
  const mist = pipeline(steam, 'vapor', [{ format: 'rgba16float' }, { format: 'rgba16float' }]);
  const jets = pipeline(
    exhaust + combustion,
    'gases',
    { format: 'rgba16float', blend: { color: add, alpha: add } },
    'nozzle',
  );
  const grade = pipeline(globe + composite, 'finish', { format });
  let source,
    cloud,
    weather,
    glow,
    images,
    frames = 0,
    valid = false;
  function resize(width, height) {
    for (const image of [source, cloud, weather, glow, depth]) image?.destroy();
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
    weather = layer(full ? 2 : 3);
    glow = layer(1);
    images = group(layers, [
      source.createView(),
      cloud.createView(),
      glow.createView(),
      sampler,
      ...maps,
      weather.createView(),
    ]);
  }
  return {
    key,
    progress,
    frame() {
      const state = context.getConfiguration();
      const access = GPUTextureUsage.COPY_SRC | GPUTextureUsage.TEXTURE_BINDING;
      if (state && (state.usage & access) !== access) {
        context.configure({ ...state, usage: state.usage | access });
      }
    },
    read(lines) {
      valid = readLens(lines, values, canvas.width, canvas.height) ?? valid;
      if (window.rookLoad.frames === frames || !valid) return;
      if (window.rookLoad.state === 'loading' && window.rookLoad.pending) return;
      frames = window.rookLoad.frames;
      const target = context.getCurrentTexture();
      const { width, height } = target;
      if (!source || source.width !== width || source.height !== height) resize(width, height);
      locate(values);
      device.queue.writeBuffer(uniform, 0, values);
      const encoder = device.createCommandEncoder();
      encoder.copyTextureToTexture({ texture: target }, { texture: source }, [width, height]);
      function draw(outputs, program, count, instances = 1, material = null) {
        const pass = encoder.beginRenderPass({
          colorAttachments: outputs.map((output) => ({
            view: output.createView(),
            loadOp: 'clear',
            clearValue: [0, 0, 0, 0],
            storeOp: 'store',
          })),
        });
        if (instances) {
          pass.setPipeline(program);
          pass.setBindGroup(0, shared);
          if (material) pass.setBindGroup(1, material);
          pass.draw(count, instances);
        }
        pass.end();
      }
      patina(encoder, target, source, mask, values);
      if (values[236] < 0) cover(encoder, mask);
      draw([cloud, weather], mist, 3);
      draw([glow], jets, 6, values[15] > 0 || values[19] > 0 || streaming(values) ? 40 : 0);
      draw([target], grade, 3, 1, images);
      device.queue.submit([encoder.finish()]);
    },
  };
}
