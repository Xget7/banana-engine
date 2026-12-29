const albedo = {
  ShipTiles: [0.072, 0.077, 0.09],
  ShipDark: [0.12, 0.13, 0.15],
  HeavyDark: [0.13, 0.15, 0.17],
  GantryPad: [0.69, 0.65, 0.59],
  FarmTanks: [0.85, 0.86, 0.87],
  Mount: [0.22, 0.24, 0.28],
};

function hierarchy(world) {
  const faces = world.reduce((n, m) => n + m.indices.length / 3, 0);
  const bounds = new Float32Array(8 + 16 * faces);
  const links = new Uint32Array(bounds.buffer);
  const triangles = new Float32Array(12 * faces);
  const order = new Uint32Array(faces);
  const owner = new Uint32Array(faces);
  const centers = new Float32Array(3 * faces);
  const boxes = new Float32Array(6 * faces);
  const materials = world.map(
    ({ name, body }) => albedo[name] ?? (body > 1 ? [0.36, 0.385, 0.42] : [0.62, 0.66, 0.7]),
  );
  const offsets = [];
  const bins = new Float32Array(8 * 6);
  const frequency = new Uint32Array(8);
  const score = new Float32Array(8);
  const empty = new Float32Array([Infinity, Infinity, Infinity, -Infinity, -Infinity, -Infinity]);
  const extent = new Float32Array(6);
  let node = 0;

  function expand(target, t, input, j) {
    for (let k = 0; k < 3; k++) {
      target[t + k] = Math.min(target[t + k], input[j + k]);
      target[t + k + 3] = Math.max(target[t + k + 3], input[j + k + 3]);
    }
  }
  function costs(begin, step) {
    let count = 0;
    extent.set(empty);
    for (let i = begin; i !== begin + 7 * step; i += step) {
      expand(extent, 0, bins, 6 * i);
      count += frequency[i];
      const x = extent[3] - extent[0],
        y = extent[4] - extent[1],
        z = extent[5] - extent[2];
      const area = count ? count * (x * y + y * z + z * x) : Infinity;
      if (step === 1) score[i] = area;
      else score[i - 1] += area;
    }
  }
  function plane(begin, end, axis, min, width) {
    if (end - begin < 22 || !width) return min + width * 0.5;
    for (let i = 0; i < 8; i++) bins.set(empty, 6 * i);
    frequency.fill(0);
    for (let i = begin; i < end; i++) {
      const id = order[i];
      const bin = Math.min(7, Math.floor((8 * (centers[3 * id + axis] - min)) / width));
      expand(bins, 6 * bin, boxes, 6 * id);
      frequency[bin]++;
    }
    costs(0, 1);
    costs(7, -1);
    let best = 3;
    for (let i = 0; i < 7; i++) if (score[i] < score[best]) best = i;
    return min + (width * (best + 1)) / 8;
  }
  function leaf(begin, end) {
    extent.set(empty);
    for (let i = begin; i < end; i++) {
      const id = order[i];
      const m = owner[id];
      const { vertices, indices } = world[m];
      const first = 3 * (id - offsets[m]);
      expand(extent, 0, boxes, 6 * id);
      for (let k = 0; k < 3; k++) {
        const at = vertices[7 * indices[first] + k];
        triangles[12 * i + k] = at;
        triangles[12 * i + 4 + k] = vertices[7 * indices[first + 1] + k] - at;
        triangles[12 * i + 8 + k] = vertices[7 * indices[first + 2] + k] - at;
        triangles[12 * i + 3 + 4 * k] = materials[m][k];
      }
    }
  }

  function divide(begin, end, depth) {
    const slot = 8 + 8 * node++;
    if (end - begin <= 4) {
      links[slot + 7] = begin * 8 + end - begin;
      leaf(begin, end);
      for (let k = 0; k < 3; k++) {
        bounds[slot + k] = extent[k];
        bounds[slot + 4 + k] = extent[k + 3];
      }
    } else {
      extent.set(empty);
      for (let i = begin; i < end; i++) {
        for (let k = 0; k < 3; k++) {
          const coord = centers[3 * order[i] + k];
          extent[k] = Math.min(coord, extent[k]);
          extent[3 + k] = Math.max(coord, extent[3 + k]);
        }
      }
      const x = extent[3] - extent[0],
        y = extent[4] - extent[1],
        z = extent[5] - extent[2];
      const width = Math.max(x, y, z);
      const axis = x === width ? 0 : y === width ? 1 : 2;
      const split = plane(begin, end, axis, extent[axis], width);
      let mid = begin;
      for (let i = begin; i < end; i++) {
        const id = order[i];
        if (centers[3 * id + axis] < split) {
          order[i] = order[mid];
          order[mid++] = id;
        }
      }
      if (mid === begin || mid === end || depth > 32) mid = (begin + end) >>> 1;
      const left = divide(begin, mid, depth + 1);
      const right = divide(mid, end, depth + 1);
      for (let j = 0; j < 3; j++) {
        bounds[slot + j] = Math.min(bounds[left + j], bounds[right + j]);
        bounds[slot + 4 + j] = Math.max(bounds[left + 4 + j], bounds[right + 4 + j]);
      }
    }
    links[slot + 3] = node;
    return slot;
  }

  let count = 0;
  for (let body = 0; body < 8; body++) {
    const begin = count;
    for (const [m, model] of world.entries()) {
      if (model.body !== body) continue;
      offsets[m] = count;
      const { vertices, indices } = model;
      for (let i = 0; i < indices.length; i += 3) {
        for (let k = 0; k < 3; k++) {
          const a = vertices[indices[i] * 7 + k],
            b = vertices[indices[i + 1] * 7 + k],
            c = vertices[indices[i + 2] * 7 + k];
          centers[3 * count + k] = (a + b + c) / 3;
          boxes[6 * count + k] = Math.min(a, b, c);
          boxes[6 * count + 3 + k] = Math.max(a, b, c);
        }
        order[count] = count;
        owner[count++] = m;
      }
    }
    if (begin === count) continue;
    links[body] = node + 1;
    divide(begin, count, 0);
  }
  return { tree: bounds.subarray(0, 8 + 8 * node), triangles };
}

export const intersection = `
struct Branch {
  low:vec3f, after:u32,
  high:vec3f, span:u32
}
struct Tree {
  roots:array<u32,8>,
  branches:array<Branch>
}
struct Facet {
  a:vec3f, red:f32,
  edge:vec3f, green:f32,
  side:vec3f, blue:f32
}
struct Hit { distance:f32, facet:u32 }
@group(0) @binding(8) var<storage,read> sceneTree:Tree;
@group(0) @binding(9) var<storage,read> faces:array<Facet>;

fn intersectRay(body:u32,origin:vec3f,direction:vec3f,maximum:f32,shadowOnly:bool)->Hit{
  var hit=Hit(maximum,0u);
  let root=sceneTree.roots[body];
  if(root==0u){return hit;}
  var i=root-1u;
  let end=sceneTree.branches[i].after;
  let reciprocal=select(vec3f(-1.),vec3f(1.),direction>=vec3f(0.))/max(abs(direction),vec3f(1.e-9));
  while(i<end){
    let branch=sceneTree.branches[i];
    let r0=(branch.low-origin)*reciprocal;
    let r1=(branch.high-origin)*reciprocal;
    let near=min(r0,r1);
    let far=max(r0,r1);
    if(max(max(near.x,near.y),max(near.z,.001))>min(min(far.x,far.y),min(far.z,hit.distance))){
      i=branch.after;
      continue;
    }
    i++;
    if(branch.span==0u){continue;}
    let first=branch.span>>3u;
    let last=first+(branch.span&7u);
    for(var j=first;j<last;j++){
      let tri=faces[j];
      let p=cross(direction,tri.side);
      let det=dot(tri.edge,p);
      if(abs(det)<1.e-9){continue;}
      let displacement=origin-tri.a;
      let u=dot(displacement,p)/det;
      if(u<0. || u>1.){continue;}
      let q=cross(displacement,tri.edge);
      let v=dot(direction,q)/det;
      if(v<0. || u+v>1.){continue;}
      let distance=dot(tri.side,q)/det;
      if(distance>.001 && distance<hit.distance){
        hit=Hit(distance,j+1u);
        if(shadowOnly){return hit;}
      }
    }
  }
  return hit;
}

fn campusOcclusion(origin:vec3f,n:vec3f,phase:f32)->f32{
  let axis=select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(n.y)>.92);
  let tangent=normalize(cross(axis,n));
  let bitangent=cross(n,tangent);
  var blocked=0.;
  for(var i=0;i<10;i++){
    let r=(f32(i)+.5)*.1;
    let a=phase+f32(i)*2.399963;
    let dir=n*sqrt(1.-r)+(cos(a)*tangent+sin(a)*bitangent)*sqrt(r);
    var d=intersectRay(5u,origin,dir,24.,false).distance;
    if(dir.y<0.){
      d=intersectRay(4u,origin,dir,d,false).distance;
    }
    blocked+=1.-smoothstep(0.,24.,d);
  }
  return blocked*.1;
}
`;

export function bindGeometry(device, models) {
  const { tree, triangles } = hierarchy(models);
  return [tree, triangles].map(({ buffer, byteOffset, byteLength }, index) => {
    const target = device.createBuffer({
      label: index ? 'Starbase triangles' : 'Starbase ray acceleration',
      size: byteLength,
      usage: GPUBufferUsage.STORAGE,
      mappedAtCreation: true,
    });
    new Uint8Array(target.getMappedRange()).set(new Uint8Array(buffer, byteOffset, byteLength));
    target.unmap();
    return { binding: 8 + index, resource: { buffer: target } };
  });
}

export const lighting =
  intersection +
  `
fn incidentSky(outgoing:vec3f,sun:vec3f)->vec3f{
  let height=max(f.sky.x,0.)*.001;
  let horizon=outgoing.y+sqrt(height*(12742.+height))/(6371.+height);
  let air=exp(-height*.094);
  let sky=mix(vec3f(.19,.37,.635),vec3f(.745,.845,.955),exp(-3.75*abs(horizon)));
  let earth=mix(vec3f(.068,.202,.38),vec3f(.29,.3,.27),air);
  let limb=mix(vec3f(.07,.26,.52),vec3f(.18,.174,.136),air)*exp(-abs(horizon)*29.);
  let haze=pow(max(0.,dot(outgoing,sun)),14.)*air;
  let upper=sky*sqrt(air)+vec3f(.36,.262,.13)*haze;
  return mix(earth,upper,smoothstep(-.045,.045,horizon))+limb;
}

@group(0) @binding(10) var secondary: texture_2d<f32>;
@group(0) @binding(11) var ranges: texture_depth_2d;

fn visibleNormal(p:vec4f,normal:vec3f,view:vec3f)->vec3f{
  let hull=p.w<2.;
  var n=normal;
  if(hull){
    n=hullBasis(p.w>=1.)*normal;
  }else if(p.w<3.5){
    let arm=f.arms[u32(p.w)-2u];
    n=frame(arm.right.xyz,arm.up.xyz)*normal;
  }
  if(dot(n,view)>0.){n=-n;}
  return n;
}

fn castBell(input:Finish,view:vec3f,n:vec3f,sun:vec3f)->vec4f{
  let p=vec4f(input.local,input.body);
  let ship=p.w>=1.;
  let basis=hullBasis(ship);
  let d=reflect(view,n)*basis;
  let origin=p.xyz+.004*(n*basis);
  let sunlight=sun*basis;
  let overhead=dot(n,sun)>.025 && f.sky.x<2700.;
  var shadow=false;
  var nearest=5.5;
  var bounce=incidentSky(basis*d,sun);
  let first=select(0u,33u,ship);
  let last=select(33u,36u,ship);
  for(var i=first;i<last;i++){
    let base=origin-f.ports[i].xyz-bell(vec3f(0.),i);
    let offset=base-vec3f(0.,1.38,0.);
    let sphere=dot(offset,offset)-2.52;
    let proj=max(0.,-dot(d,offset));
    let test=proj*proj>=sphere && proj<nearest+1.59;
    let sunProjection=max(0.,-dot(sunlight,offset));
    let lit=overhead && !shadow && sphere<=sunProjection*sunProjection;
    if(!test && !lit){continue;}
    var right=install(vec3f(1.,0.,0.),i);
    var up=vec3f(0.,1.,0.);
    if(directs(i)){
      right=swivel(right);
      up=swivel(up);
    }
    let orientation=frame(right,up);
    let start=base*orientation;
    if(lit){
      shadow=intersectRay(7u,start,sunlight*orientation,10.,true).facet>0u;
    }
    if(!test){continue;}
    let hit=intersectRay(7u,start,d*orientation,nearest,false);
    if(hit.facet==0u){continue;}
    nearest=hit.distance;
    let tri=faces[hit.facet-1u];
    let other=orientation*normalize(cross(tri.edge,tri.side));
    let strike=base+nearest*d;
    let along=dot(strike,up);
    let inner=dot(strike-up*along,other)<0.;
    let heat=f.thermal[i];
    let mouth=(1.-smoothstep(.85,1.3,along))*select(.055,1.,inner);
    let glow=heat.w*vec3f(1.,.828,.55)+heat.y*heat.y*vec3f(.69,.17,.019);
    let cold=(.21+.57*max(0.,dot(other,sunlight)))*vec3f(.197,.22,.252);
    bounce=cold+glow*mouth;
  }
  return vec4f(bounce,select(0.,1.,shadow));
}

@fragment
fn illuminate(input:Finish)->@location(0) vec4f{
  let p=vec4f(input.local,input.body);
  let hull=p.w<2.;
  let shield=p.w==1.125;
  let view=normalize(relative(p,f.eye));
  let n=visibleNormal(p,input.normal*inverseSqrt(max(.000001,dot(input.normal,input.normal))),view);
  let sunlight=normalize(f.sun.xyz);
  if(p.w>3.5 && p.w<5.5){
    let origin=p.xyz+.036*n;
    let phase=6.283185*fract(52.982*fract(dot(input.position.xy,vec2f(.06711056,.00583715))));
    let occlusion=campusOcclusion(origin,n,phase);
    let shadow=dot(n,sunlight)>.025 && intersectRay(5u,origin,sunlight,320.,true).facet>0u;
    return vec4f(occlusion,0.,0.,select(0.,1.,shadow));
  }
  if(input.nozzle<36u){return castBell(input,view,n,sunlight);}
  let ndotl=dot(n,sunlight);
  let glossy=hull && !shield;
  let outside=f.booster.y>380.;
  let shadowing=ndotl>.025 && (!outside || !hull);
  if(!glossy && !shadowing){return vec4f(0.);}
  let point=relative(p,vec3f(0.))+n*.012;
  let rough=field(p.xyz*vec3f(1.46,8.4,1.46)).xyz-.5;
  let reflected=reflect(view,normalize(n+rough*.021));
  var bounce=incidentSky(reflected,sunlight);
  var nearest=240.;
  var blocked=false;
  for(var i=0u;i<5u;i++){
    if(i==1u && f.time>20.95){continue;}
    if(i>=2u && outside && hull){break;}
    let body=select(i,6u,i==4u);
    var origin=point;
    var basis=mat3x3f(vec3f(1.,0.,0.),vec3f(0.,1.,0.),vec3f(0.,0.,1.));
    if(body<2u){
      origin-=select(f.booster,f.ship,body==1u);
      basis=hullBasis(body==1u);
    }else if(body<=3u){
      let arm=f.arms[body-2u];
      origin-=arm.origin.xyz;
      basis=frame(arm.right.xyz,arm.up.xyz);
    }
    let local=origin*basis;
    if(shadowing && !blocked){
      let shadow=intersectRay(body,local,sunlight*basis,400.,true);
      blocked=shadow.facet>0u;
    }
    if(!glossy){
      if(blocked){break;}
      continue;
    }
    let surface=intersectRay(body,local,reflected*basis,nearest,false);
    if(surface.facet==0u){continue;}
    let tri=faces[surface.facet-1u];
    nearest=surface.distance;
    var side=normalize(basis*cross(tri.edge,tri.side));
    if(dot(side,reflected)>0.){side=-side;}
    let skylight=.41+.21*side.y+.42*max(0.,dot(side,sunlight));
    let pigment=vec3f(tri.red,tri.green,tri.blue);
    bounce=pigment*skylight*(.61+.39*smoothstep(0.,1.65,nearest));
  }
  return vec4f(select(vec3f(0.),bounce,glossy),select(0.,1.,blocked));
}

fn traceLighting(base:vec3f,p:vec4f,normal:vec3f,view:vec3f,screenPos:vec4f,nozzle:u32)->vec3f{
  let campus=p.w>3.5 && p.w<5.5;
  if(f.sky.x<0. || (!campus && f.time< -4.9)){return base;}
  let glossy=p.w<2. && p.w!=1.125;
  let sunlight=normalize(f.sun.xyz);
  let n=visibleNormal(p,normal,view);
  let light=smoothstep(.025,.19,dot(n,sunlight));
  if(!campus && !glossy && light<=0.){return base;}
  let dims=textureDimensions(secondary);
  let at=screenPos.xy*vec2f(dims)/vec2f(f.width,f.height)-.5;
  let near=vec2i(floor(at));
  let fov=fract(at);
  var color=vec4f(0.);
  var weight=0.;
  let reference=screenPos.z;
  let tolerance=.002+2.8*f.lens/(max(.2,abs(dot(view,n)))*f32(dims.y));
  for(var i=0;i<4;i++){
    let shift=vec2i(i&1,i>>1);
    let texel=clamp(near+shift,vec2i(0),vec2i(dims)-1);
    let d=textureLoad(ranges,texel,0);
    let delta=abs(d-reference)/max(.00000001,reference*tolerance);
    let w=select(1.-fov,fov,shift==vec2i(1));
    let factor=w.x*w.y*(1.-smoothstep(.3,1.,delta));
    color+=textureLoad(secondary,texel,0)*factor;
    weight+=factor;
  }
  color/=max(.0001,weight);
  if(campus){
    let direct=light*color.a;
    let shade=vec3f(.34,.30,.245)*direct;
    let ambient=color.r*(.69-.32*light*(1.-direct));
    return base*(1.-smoothstep(.015,.25,weight)*(shade+(1.-shade)*ambient));
  }
  let contribution=smoothstep(-4.9,-2.4,f.time);
  let shade=color.a*light*smoothstep(.03,.28,weight)*contribution;
  let ambient=base*(1.-shade*vec3f(.352,.303,.241));
  if(!glossy){return ambient;}
  let reflected=reflect(view,n);
  let falloff=1.-saturate(dot(-view,n));
  let metal=select(.17,.122,nozzle<39u);
  let fresnel=metal+.44*falloff*falloff*falloff;
  let shine=pow(max(.0,dot(reflected,sunlight)),224.)*(1.-shade)*light;
  let lit=mix(ambient,mix(incidentSky(reflected,sunlight),color.rgb,smoothstep(.015,.31,weight)),fresnel);
  return mix(base,lit+(1.-lit)*shine*vec3f(.62,.526,.402),contribution);
}
`;
