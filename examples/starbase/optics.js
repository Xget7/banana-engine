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
  ports: array<vec4f,39>
}
@group(0) @binding(0) var<uniform> f: Flight;
@group(0) @binding(1) var randomField: texture_3d<f32>;
@group(0) @binding(2) var repeatSampler: sampler;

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
fn vehicleDepth(dir:vec3f,uv:vec2f)->f32{
  let coord=vec2i(uv*vec2f(f.width,f.height));
  let inverse=textureLoad(silhouettes,coord,0);
  return 0.06/max(0.00000006,inverse*dot(f.forward,dir));
}
`;

export function readLens(lines, uniforms, width, height) {
  const prefix = 'client Output StarbaseLens ';
  for (let i = lines.length - 1; i >= 0; i--) {
    if (!lines[i].startsWith(prefix)) continue;
    const v = lines[i].slice(prefix.length).trim().split(/\s+/).map(Number);
    if (v.length !== 66 || !v.every(Number.isFinite)) continue;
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
    return true;
  }
  return false;
}
