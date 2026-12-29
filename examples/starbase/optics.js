import { ports } from './ports.js';

const couplings = ports.map(([x, y, z], i) => {
  const beams = [];
  for (const [j, [ax, ay, az, radius]] of ports.entries()) {
    if (i === j || i < 33 !== j < 33) continue;
    const dx = ax - x,
      dy = ay - y - 0.51,
      dz = az - z;
    const d = Math.hypot(dx, dy, dz);
    if (d >= 4.6) continue;
    const energy = ((radius * radius) / (d * d)) * (1 - (d / 4.6) ** 2) ** 2;
    beams.push([j, dx / d, dy / d, dz / d, energy]);
  }
  return beams;
});

function sensor(i, failure) {
  if (failure && i < 13) return (i < 3 ? 0 : 2) + (i % 3 === 2 ? 0 : 1);
  if (i < 3) return i === 0 ? 0 : 1;
  if (i < 13) return i === 3 || i === 7 || i === 10 ? 2 : 3;
  if (i < 33) return 4;
  return i < 36 ? 5 : 6;
}

const thermal = 92 + ports.length * 4;
const reflections = thermal + ports.length * 4;
const wake = reflections + ports.length * 4;
const airflow = wake + ports.length * 4;
const wind = airflow + 4;
const vent = wind + 4;
export const lensSize = vent + 8;

export function streaming(values) {
  if (values[wake] < 0) return values[47] > 0 && values[3] - values[47] < 0.46;
  for (let k = wake; k < airflow; k++) if (values[k] > 0.001) return true;
  return false;
}

function irradiance(values, sample) {
  if (sample.length < 93) {
    values.fill(0, thermal);
    values[wake] = -1;
    return;
  }
  const t = sample[66] >= 0 ? (sample[118] ?? sample[67]) : sample[0];
  for (let i = 0; i < ports.length; i++) {
    const k = thermal + 4 * i;
    const offset = 72 + 3 * sensor(i, sample[35]);
    const slot = wake + 4 * i;
    values[slot] = sample[offset];
    for (let j = 1; j < 4; j++) values[slot + j] = sample[offset + 20 + j] ?? values[slot];
    const feed = sample[offset];
    const variation =
      0.084 * Math.sin(t * 31.1 + 1.92 * i) + 0.068 * Math.sin(t * (46.3 + 0.27 * i) + 8.3 * i);
    values[k] = feed;
    values[k + 1] = sample[offset + 1];
    values[k + 2] = sample[offset + 2];
    values[k + 3] = feed * (1 + variation);
  }
  for (let i = 0; i < ports.length; i++) {
    let x = 0,
      y = 0,
      z = 0,
      power = 0;
    for (const [j, dx, dy, dz, energy] of couplings[i]) {
      const q = energy * values[thermal + 4 * j + 3];
      x += dx * q;
      y += dy * q;
      z += dz * q;
      power += q;
    }
    const k = reflections + 4 * i;
    values[k] = x;
    values[k + 1] = y;
    values[k + 2] = z;
    values[k + 3] = power;
  }
}

export const optics = `
struct Arm {origin:vec4f,up:vec4f,right:vec4f}
struct Flight {
  eye: vec3f, time: f32,
  right: vec3f, lens: f32,
  up: vec3f, aspect: f32,
  forward: vec3f, throttle: f32,
  booster: vec3f, second: f32,
  axis: vec3f, engines: f32,
  lateral: vec3f, detail: f32,
  ship: vec3f, width: f32,
  nose: vec3f, height: f32,
  transverse: vec3f, railTop: f32,
  firing: vec4f,
  events: vec4f,
  control: vec4f,
  sun: vec4f,
  arms: array<Arm,2>,
  ports: array<vec4f,39>,
  sky: vec4f,
  chart: vec4f,
  hinge: vec4f,
  thermal: array<vec4f,39>,
  reflections: array<vec4f,39>,
  wake: array<vec4f,39>,
  air: vec4f,
  wind: vec4f,
  outlet: vec4f,
  discharge: vec4f
}
@group(0) @binding(0) var<uniform> f: Flight;
@group(0) @binding(1) var randomField: texture_3d<f32>;
@group(0) @binding(2) var repeatSampler: sampler;

fn scoped()->bool{
  return f.wake[0].x>=0.;
}

fn flowClock()->f32{
  return select(f.time,f.air.w,f.sky.x>=0.);
}

fn rising()->bool{
  return f.sky.x>=0. && f.sky.z<134.;
}

fn directs(i:u32)->bool{
  return i<3u && !(i==0u && f.sky.w>=1. && f.sky.w<=3.) && !(i==2u && f.firing.w>.5);
}

fn swivel(v:vec3f)->vec3f{
  let x=f.hinge.w*v.x-f.hinge.z*v.y;
  let y=f.hinge.z*v.x+f.hinge.w*v.y;
  return vec3f(x,f.hinge.y*y-f.hinge.x*v.z,f.hinge.x*y+f.hinge.y*v.z);
}

fn bell(p:vec3f,i:u32)->vec3f{
  if(!directs(i)){return p;}
  let pivot=vec3f(0.,2.69,0.);
  return pivot+swivel(p-pivot);
}

fn field(q:vec3f)->vec4f{
  return textureSampleLevel(randomField,repeatSampler,q/64.0,0.0);
}

fn turbulence(q:vec3f)->f32{
  let p = q + (field(q*0.66).yzw - 0.5)*0.9;
  return dot(vec4f(field(p).r,field(p*2.12).g,field(p*4.36).b,field(p*9.09).a),vec4f(0.5,0.27,0.155,0.075));
}

fn hash(p:vec2f)->f32{
  var q=fract(vec3f(p.xyx)*0.1031);
  q+=dot(q,q.yzx+33.33);
  return fract((q.x+q.y)*q.z);
}

struct Screen {
  @builtin(position) position:vec4f,
  @location(0) uv:vec2f,
}
@vertex
fn screen(@builtin(vertex_index) i:u32)->Screen{
  let v=vec2f(f32((i<<1u)&2u),f32(i&2u));
  return Screen(vec4f(v*2.0-1.0,0.0,1.0),vec2f(v.x,1.0-v.y));
}
fn ray(uv:vec2f)->vec3f{
  let xy=(uv-0.5)*vec2f(2.0*f.aspect,-2.0)*f.lens;
  return normalize(f.forward+f.right*xy.x+f.up*xy.y);
}
fn pixel(p:vec3f)->vec3f{
  let d=p-f.eye;
  let k=max(dot(d,f.forward),0.05);
  return vec3f(0.5+0.5*vec2f(dot(d,f.right)/f.aspect,-dot(d,f.up))/(f.lens*k),k);
}
@group(0) @binding(3) var silhouettes: texture_depth_2d;
fn eyeHeight()->f32{
  let y=max(0.,f.eye.y);
  let delta=f.booster.y-f.eye.y;
  let local=max(0.,f.sky.x+48.-delta);
  if(f.sky.x>=0. && f.sky.y>=86.5){
    let t=clamp((y-1142.4)/1125.,0.,4.55);
    let altitude=y+1125.*(exp(t)-1.-t);
    return mix(local,altitude,smoothstep(180.,700.,delta));
  }
  return select(local,y,f.eye.y<155. && distance(f.booster,f.eye)>665.);
}
fn mapOrigin()->vec2f{
  return f.eye.xz*.001+(f.chart.xy-f.booster.xz*.001)*smoothstep(1600.,6500.,eyeHeight());
}
fn vehicleDepth(dir:vec3f,uv:vec2f)->f32{
  let coord=vec2i(uv*vec2f(f.width,f.height));
  let inverse=textureLoad(silhouettes,coord,0);
  return 0.06/max(0.00000006,inverse*dot(f.forward,dir));
}
`;

export function readLens(lines, uniforms, width, height) {
  const prefix = 'client Output StarbaseLens ';
  for (let i = lines.length - 1; i >= 0; i--) {
    if (lines[i] === 'client Output StarbaseInterior') return false;
    if (!lines[i].startsWith(prefix)) continue;
    const v = lines[i].slice(prefix.length).trim().split(/\s+/).map(Number);
    if (!v.every(Number.isFinite)) continue;
    const port = v.length === 130 || v.length === 121 ? v.splice(-7) : null;
    if (![66, 70, 72, 93, 114, 119, 123].includes(v.length)) continue;
    const [time, boost, thrust, count, fov, x, y, z, ux, uy, uz, rx, ry, rz] = v;
    uniforms.set([
      x,
      y,
      z,
      time,
      rx,
      ry,
      rz,
      Math.tan((fov * Math.PI) / 360),
      ux,
      uy,
      uz,
      width / height,
      uy * rz - uz * ry,
      uz * rx - ux * rz,
      ux * ry - uy * rx,
      boost,
    ]);
    for (let j = 0; j < 6; j++) {
      const i = 14 + j * 3;
      uniforms.set(v.slice(i, i + 3), 16 + j * 4);
    }
    uniforms[19] = thrust;
    uniforms[23] = count;
    uniforms[31] = width;
    uniforms[35] = height;
    uniforms[39] = v[44];
    uniforms.set(v.slice(32, 44), 40);
    uniforms.set(v.slice(45, 48), 52);
    for (let j = 0; j < 6; j++) {
      const i = 48 + j * 3;
      uniforms.set(v.slice(i, i + 3), 56 + j * 4);
    }
    uniforms.set(v.length >= 70 ? v.slice(66, 70) : [-1, 0, 0, 0], 236);
    const xTurn = v[70] ?? 0;
    const zTurn = v[71] ?? 0;
    uniforms.set([Math.sin(xTurn), Math.cos(xTurn), Math.sin(zTurn), Math.cos(zTurn)], 244);
    irradiance(uniforms, v);
    uniforms[240] = (v[117] ?? 0) * 0.001;
    uniforms.set([v[114] ?? 0, v[115] ?? 0, v[116] ?? 0, v[118] ?? v[67] ?? 0], airflow);
    uniforms.set([v[119] ?? 0, v[120] ?? 0, v[121] ?? 0, v[122] ?? 0], wind);
    uniforms.set(port ?? [4.606 * v[41], 27, 0, 0.2, v[41], 0, 0], vent);
    return true;
  }
}
