export const globe = `
@group(1) @binding(4) var gulf: texture_2d<f32>;
@group(1) @binding(5) var cirrus: texture_2d<f32>;
@group(1) @binding(6) var gaia: texture_2d<f32>;
@group(1) @binding(7) var coast: texture_2d<f32>;
@group(1) @binding(8) var lagoon: texture_2d<f32>;

fn nightSky(d:vec3f)->vec3f{
  let pole=vec2f(sin(f.chart.z),cos(f.chart.z));
  let declination=asin(clamp(dot(d.yz,pole*vec2f(1.,-1.)),-1.,1.));
  let ascension=f.chart.w+atan2(d.x,dot(d.yz,pole.yx));
  let uv=vec2f(.5-ascension/6.2831853,.5-declination/3.14159265);
  let star=textureSampleLevel(gaia,repeatSampler,uv,0.).rgb;
  return (star*.031+star*star*.209)*vec3f(.899,.96,1.05);
}

fn fadeMap(p:vec2f)->f32{
  return 1.-smoothstep(.398,.498,max(abs(p.x),abs(p.y)));
}

fn detailMap(p:vec2f)->vec2f{
  let a=abs(p);
  let u=select(.25+(a-3.)*.020226537,a/12.,a<vec2f(3.));
  return .5+sign(p)*u;
}

fn viewColor(at:vec2f,stepKm:f32)->vec3f{
  let uv=vec2f(.4697748,.5743096)+at/vec2f(1351.4,1496.7);
  let wide=textureSampleLevel(gulf,bilinear,uv,max(.0,log2(stepKm/.462))).rgb;
  let btm=vec3f(.034,.085,.15);
  let far=mix(btm,wide,fadeMap(uv-.5));
  let datum=at+vec2f(.145,.061);
  let mid=datum/152.;
  let near=datum/30.72;
  var albedo=far;
  let show=fadeMap(mid);
  if(show>0.){
    let regional=textureSampleLevel(coast,bilinear,mid+.5,max(0.,log2(stepKm/.0371))).rgb;
    albedo=mix(albedo,regional,show);
  }
  let regionalBlend=fadeMap(near);
  if(regionalBlend>0.){
    let texel=mix(.00293,.01207,smoothstep(2.4,3.1,max(abs(datum.x),abs(datum.y))));
    let local=textureSampleLevel(lagoon,bilinear,detailMap(datum),max(0.,log2(stepKm/texel))).rgb;
    albedo=mix(albedo,local,regionalBlend);
  }
  return albedo;
}

fn cloudField(at:vec2f,foot:f32)->vec2f{
  let p=at+f.sky.z*vec2f(-.0095,.0034);
  let warp=field(vec3f(p*.029,2.86));
  let base=textureSampleLevel(cirrus,bilinear,vec2f(.48,.51)+(p+4.*(warp.yz-.5))/1620.,0.);
  let a=vec3f(p*.238+warp.xy*1.47,5.2);
  let row=field(a);
  let clump=field(a*3.22+row.yzw*1.39);
  let fringe=field(a*7.31+clump.xyw*1.73);
  let mask=base.a*(.4+.6*base.r);
  let bank=smoothstep(.03,.7,mask);
  let puff=.255*warp.z+.47*row.y+.27*clump.a+.12*(fringe.z-.5);
  let lumps=smoothstep(.61,.89,puff+bank*.185);
  let billow=smoothstep(.33,.85,mask+.45*(puff-.5)+.31*(row.b-.5));
  let wisps=smoothstep(.65,.84,.67*clump.g+.33*fringe.y);
  let near=1.-smoothstep(.21,1.9,foot);
  let body=mix(bank*.67,.69*billow+.67*lumps+.18*wisps*bank,near);
  let light=.71+.32*row.b+.15*(clump.a-.5)+.1*(fringe.w-.5);
  return vec2f(saturate(body),light);
}

fn shellDistance(h:f32,dy:f32,r:f32)->f32{
  let a=(r+h)*dy;
  let q=h*(2.*r+h);
  return q/max(.01,sqrt(max(.0,a*a-q))-a);
}

fn grounded(c:vec3f)->vec3f{
  let luma=dot(c,vec3f(.2126,.7152,.0722));
  return saturate(luma+(c-luma)*1.14)*(.62+.24*luma);
}

fn water(c:vec3f)->f32{
  let hue=max(c.g,c.b)-c.r;
  let blue=c.b-.86*c.g;
  return smoothstep(.055,.16,hue)*smoothstep(-.12,.02,blue);
}

fn seaGlint(at:vec2f,d:vec3f,normal:vec3f,sun:vec3f,foot:f32)->vec3f{
  let swell=field(vec3f(at*2.3+f.sky.z*vec2f(-.011,.006),4.7));
  let chop=field(vec3f(at*11.7+f.sky.z*vec2f(.034,.021),7.9));
  let resolved=vec2f(1.-smoothstep(.06,.4,foot),1.-smoothstep(.012,.08,foot));
  let tilt=(swell.xy-.5)*.11*resolved.x+(chop.zw-.5)*.08*resolved.y;
  let n=normalize(normal+vec3f(tilt.x,0.,tilt.y));
  let halfway=normalize(sun-d);
  let spread=saturate(dot(halfway,normal));
  let cosine=saturate(dot(halfway,n));
  let view=saturate(-dot(d,normal));
  let fresnel=.022+.978*pow(1.-view,5.);
  let patches=.72+.56*field(vec3f(at*.115,8.6)).y;
  let sheen=pow(spread,38.)*.13+pow(spread,210.)*.17;
  let sparks=pow(cosine,620.)*.55*resolved.x;
  let sky=vec3f(.35,.52,.69)*fresnel*.32;
  return vec3f(1.,.93,.8)*(sheen*patches+sparks)+sky;
}

fn groundHeight(h:f32)->f32{
  return mix(min(h,f.eye.y*.001),h,smoothstep(1.6,6.5,h));
}

fn aloft(d:vec3f,h:f32,low:vec3f)->vec3f{
  let sun=normalize(f.sun.xyz);
  let cosine=max(0.,dot(d,sun));
  let facing=cosine*cosine*cosine*cosine;
  let r=6371.;
  let elevation=groundHeight(h);
  let eye=r+elevation;
  let horizon=d.y+sqrt(elevation*(2.*r+elevation))/eye;
  let width=2.*f.lens/f.height;
  let edge=1.-smoothstep(-1.25*width,1.25*width,horizon);
  let air=exp(-h*.075);
  let light=mix(vec3f(.366,.573,.86),vec3f(.873,.91,.98),facing*.62);
  let sky=mix(vec3f(.105,.28,.56),light,exp(-max(0.,horizon)*mix(2.6,8.,smoothstep(0.,24.,h))))*sqrt(air);
  let z=max(0.,eye*sqrt(max(0.,1.-min(0.,d.y)*min(0.,d.y)))-r);
  let limb=exp(-max(0.,z-2.)/14.)*exp(-max(0.,horizon)*4.);
  let scatter=mix(vec3f(.023,.25,.768),vec3f(.682,.843,.998),limb*limb);
  var space=vec3f(.003,.003,.005);
  if(h>27. && horizon>0.){
    space+=nightSky(d)*smoothstep(27.,61.,h)*(1.-smoothstep(.01,.72,limb))*(1.-.935*facing);
  }
  var result=mix(sky,space+scatter*limb,smoothstep(7.,45.,h));
  if(edge>0.){
    let reach=shellDistance(elevation,d.y,r);
    let normal=normalize(vec3f(0.,eye,0.)+d*reach);
    let nearNadir=max(.057,-dot(normal,d));
    let footprint=width*reach*inverseSqrt(nearNadir);
    let observerKm=mapOrigin();
    let at=observerKm+reach*d.xz;
    let pigment=viewColor(at,footprint);
    let sampled=mix(grounded(pigment),pigment,smoothstep(2.5,15.,h));
    let wet=water(pigment);
    let near=1.-smoothstep(.03,.24,footprint);
    let regional=1.-smoothstep(.3,2.6,footprint);
    let current=field(vec3f(at*.47,1.23));
    let grain=field(vec3f(at*5.+current.xy,3.18));
    let daylit=sampled*vec3f(1.1,1.055,.94)+vec3f(.004,.027,.078);
    let deep=mix(daylit,sampled*vec3f(.9,.97,.99)+vec3f(.012,.052,.1),smoothstep(.12,.42,.42-sampled.g));
    var ground=mix(daylit,deep,wet);
    let mottling=(current.z-.5)*.05*regional+(grain.x-.5)*.045*near;
    ground*=1.+mottling;
    if(wet>.01){ground+=wet*seaGlint(at,d,normal,sun,footprint);}
    let weather=smoothstep(7.2,22.,h)*(1.-smoothstep(390.,960.,reach));
    if(weather>.001){
      let height=4.4;
      let above=shellDistance(h-height,d.y,r+height);
      let cover=cloudField(observerKm+above*d.xz,footprint);
      let shadeField=cloudField(at+sun.xz*(height/max(.25,sun.y)),footprint);
      let rim=max(.0,cover.x-shadeField.x);
      let white=vec3f(.95,.977,1.)*(cover.y+.19*rim);
      ground*=1.-.4*shadeField.x*weather;
      ground=mix(ground,white,min(.968,cover.x)*weather);
    }
    let column=1.-exp(-h/8.5);
    let slant=reach*column/max(1.,h/8.5);
    let depth=vec3f(.0021,.0034,.0062)*slant+vec3f(.02,.043,.092)*column;
    let rayleigh=mix(vec3f(.17,.36,.63),vec3f(.43,.6,.79),facing);
    ground=mix(rayleigh,ground,exp(-depth*2.1));
    let marine=1.-smoothstep(2.3,9.,h);
    ground=mix(vec3f(.45,.6,.82),ground,exp(-reach*.017*marine));
    let aloftness=smoothstep(2.3,13.,h);
    let skyLine=mix(vec3f(.47,.62,.81),vec3f(.655,.812,.976),aloftness);
    let falloff=mix(27.,mix(11.,25.,smoothstep(9.,62.,h)),aloftness);
    let path=exp(min(0.,horizon)*falloff);
    ground=mix(ground,skyLine,path*mix(.82,.94,aloftness));
    result=mix(result,ground,edge);
  }
  let inner=length(d-sun);
  let disk=1.-smoothstep(.00465-width*.66,.00465+width*.66,inner);
  let beam=.074*exp(-inner*4.)+.132*exp(-inner*37.);
  result+=vec3f(1.,.945,.837)*(beam+disk)*(1.-edge);
  let terrain=smoothstep(1.6,2.5,h);
  let heavens=smoothstep(1.6,7.25,h);
  let weight=mix(terrain,heavens,smoothstep(0.,.16,d.y));
  return mix(low,result,weight);
}

fn shorelineMist(d:vec3f,h:f32,range:f32,base:vec3f)->vec3f{
  if(h<.15 || h>8. || range<450. || abs(d.y)>.39){return base;}
  let limb=sqrt(2.*h/6371.);
  let band=d.y+.51*limb;
  let forward=max(0.,dot(d,normalize(f.sun.xyz)));
  let bright=forward*forward*forward;
  let sun=mix(vec3f(.656,.775,.905),vec3f(.966,.893,.768),bright);
  let moist=field(vec3f(d.xz*11.,band*13.)).b;
  let irradiance=smoothstep(.023,.279,dot(base,vec3f(.2126,.7152,.0722)));
  let column=.38*smoothstep(.15,.86,h)*(1.-smoothstep(3.,8.,h))*irradiance;
  let travel=smoothstep(450.,4200.,range);
  let scale=select(.116,.084,d.y<0.)+.024*moist;
  let mist=1.-smoothstep(.023,scale,abs(band));
  let warm=exp(-26.*abs(band))*.083;
  return mix(base,sun+warm*vec3f(1.,.75,.47),mist*column*travel);
}

fn sunlight(uv:vec2f,d:vec3f,base:vec3f)->vec3f{
  let solar=pixel(f.eye+f.sun.xyz*1000.);
  let offset=vec2f(f.aspect,1.);
  let relative=length(d-f.sun.xyz);
  let bound=min(solar.x* f.aspect,min((1.-solar.x)*f.aspect,min(solar.y,1.-solar.y)));
  let visible=smoothstep(-.005,.039,bound)*step(.06,solar.z);
  if(visible<=0.){return base;}
  let toward=normalize(f.sun.xyz);
  let shade=smoothstep(450.,1400.,vehicleDepth(toward,solar.xy));
  let near=1.-smoothstep(.0034,.0057,relative);
  let corona=.327*exp(-relative*85.)+.076*exp(-relative*9.);
  let center=(solar.xy-.5)*offset;
  let film=(uv-.5)*offset;
  let ghost=length(film+center*.43);
  let lens=vec3f(.65,.93,1.)*.013*exp(-ghost*ghost*420.);
  let halo=dot(base,vec3f(.2126,.7152,.0722))*near;
  let ray=vec3f(1.,.872,.62)*(corona+halo*.36)+lens;
  return 1.-(1.-base)*exp(-ray*visible*shade);
}
`;

async function load(file) {
  const response = await fetch(`/packages/textures/${file}`);
  if (!response.ok) throw Error(`Missing sky map ${file}`);
  return createImageBitmap(await response.blob(), {
    colorSpaceConversion: 'none',
    premultiplyAlpha: 'none',
  });
}

const textures = await Promise.all(
  ['GulfWide.jpg', 'FlightClouds.png', 'Gaia.jpg', 'GulfCoast.jpg', 'LagunaMadre.jpg'].map(load),
);

export function atlas(device) {
  const format = 'rgba8unorm';
  const module = device.createShaderModule({
    label: 'Starbase terrain pyramid',
    code: `
    @group(0) @binding(0) var src: texture_2d<f32>;
    @group(0) @binding(1) var bilinear: sampler;
    @vertex fn canvas(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
      let v=vec2f(f32((i<<1u)&2u),f32(i&2u));
      return vec4f(v*2.-1.,0.,1.);
    }
    @fragment fn reduce(@builtin(position) p:vec4f)->@location(0) vec4f{
      return textureSampleLevel(src,bilinear,2.*p.xy/vec2f(textureDimensions(src)),0.);
    }
  `,
  });
  const pipeline = device.createRenderPipeline({
    layout: 'auto',
    vertex: { module, entryPoint: 'canvas' },
    fragment: { module, entryPoint: 'reduce', targets: [{ format }] },
  });
  const sample = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  const layout = pipeline.getBindGroupLayout(0);
  const encoder = device.createCommandEncoder();
  const views = textures.map((texture, index) => {
    const size = [texture.width, texture.height];
    const mipLevelCount = index === 1 || index === 2 ? 1 : 7;
    const image = device.createTexture({
      size,
      format,
      mipLevelCount,
      usage:
        GPUTextureUsage.COPY_DST |
        GPUTextureUsage.TEXTURE_BINDING |
        GPUTextureUsage.RENDER_ATTACHMENT,
    });
    device.queue.copyExternalImageToTexture({ source: texture }, { texture: image }, size);
    let current = image.createView({ baseMipLevel: 0, mipLevelCount: 1 });
    for (let level = 1; level < mipLevelCount; level++) {
      const group = device.createBindGroup({
        layout,
        entries: [
          { binding: 0, resource: current },
          { binding: 1, resource: sample },
        ],
      });
      current = image.createView({ baseMipLevel: level, mipLevelCount: 1 });
      const pass = encoder.beginRenderPass({
        colorAttachments: [{ view: current, loadOp: 'clear', storeOp: 'store' }],
      });
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, group);
      pass.draw(3);
      pass.end();
    }
    return image.createView();
  });
  device.queue.submit([encoder.finish()]);
  return views;
}

export function locate(frame) {
  const t = frame[238];
  const east = frame[240];
  const lat = ((25.99682 - (east * 0.358) / 110.8) * Math.PI) / 180;
  const hour = 1.67 + t * 0.00007292115 + east / 5730;
  frame.set([east, east * 0.358, lat, hour], 240);
}
