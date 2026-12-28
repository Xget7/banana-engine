export const exhaust = `
struct Jet {
  @builtin(position) position:vec4f,
  @location(0) uv:vec2f,
  @location(1) @interpolate(flat) mouth:vec4f,
  @location(2) @interpolate(flat) plume:vec4f,
  @location(3) @interpolate(flat) state:vec4f,
  @location(4) @interpolate(flat) across:vec3f,
}

@vertex
fn nozzle(@builtin(instance_index) i:u32, @builtin(vertex_index) vertex:u32)->Jet{
  let ship=i>=33u;
  let spec=f.ports[i];
  let axis=select(f.axis,f.nose,ship);
  let lateral=select(f.lateral,f.transverse,ship);
  let stage=select(f.booster,f.ship,ship);
  let crossSection=lateral*spec.x+cross(lateral,axis)*spec.z;
  let origin=stage+crossSection+spec.y*axis;
  let bank=select(select(0u,1u,i>=3u),2u,i>=13u);
  let strength=select(f.firing[bank],f.second,ship);
  let late=f.time>12.01;
  let small=f.engines<=3.0;
  let failed=f.firing.w>0.5 && i<13u && i%3u==2u;
  let on=select(!failed && strength>0.03,f.second>0.0,ship);
  let idle=vec4f(-3,-3,0,1);
  if(!on || strength<0.001 || distance(f.eye,origin)>1300.0){
    return Jet(idle,vec2f(0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),lateral);
  }
  let start=f32(i)*1.763;
  let seed=fract(sin(start+0.1)*157.21);
  let flicker=0.9+0.09*sin(f.time*53.7+start)+0.04*cos(f.time*74.6+start*4.0);
  let mixLevel=select(smoothstep(0.0,0.34,strength),smoothstep(0.0,0.52,strength),ship);
  let burst=max(0.0,1.0-smoothstep(0.04,0.51,f.time-f.events.x));
  let ignition=select(max(1.0-smoothstep(1.96,3.65,f.time),0.48*burst),1.0-smoothstep(0.25,1.01,f.time-f.events.z),ship);
  let lift=select(63.0,47.0,late && small);
  let exit=-axis+crossSection*select(0.0035,0.018,ship);
  let direction=normalize(exit);
  let separation=distance(f.booster+34.2*f.axis,f.ship-25.94*f.nose);
  var reach=select(lift,clamp(separation*1.5,1.0,57.0),ship);
  if (!ship && f.time<7.0) {reach=min(reach,max(1.0,origin.y+0.3));}
  let len=reach*(0.79+0.24*seed)*flicker*sqrt(mixLevel)*mix(0.66,1.12,sqrt(strength));
  let pa=pixel(origin);
  let pb=pixel(origin+direction*len);
  let grow=select(select(0.044,select(0.071,0.047,small),late),0.095,ship);
  let ra=2.35*spec.w/(pa.z*f.lens);
  let rb=(spec.w+grow*len)*2.5/(pb.z*f.lens);
  let aspect=vec2f(1.0/f.aspect,1.0);
  let minimum=min(pa.xy-ra*aspect,pb.xy-rb*aspect);
  let maximum=max(pa.xy+ra*aspect,pb.xy+rb*aspect);
  let index=array<vec2f,6>(vec2f(0,0),vec2f(1,0),vec2f(1,1),vec2f(0,0),vec2f(1,1),vec2f(0,1));
  let uv=mix(minimum,maximum,index[vertex]);
  let pos=vec4f((uv-0.5)*vec2f(2,-2),0.0,1.0);
  let energy=mixLevel*flicker*(0.69+0.39*sqrt(strength));
  return Jet(pos,uv,vec4f(origin,spec.w),vec4f(direction,len),vec4f(energy,ignition,grow,start),lateral);
}

@fragment
fn gases(j:Jet)->@location(0) vec4f{
  let origin=j.mouth.xyz;
  let radius=j.mouth.w;
  let axis=j.plume.xyz;
  let d=ray(j.uv);
  let q=f.eye-origin;
  let pitch=dot(axis,d);
  let parallel=dot(q,axis);
  let travel=dot(q,d);
  let v=max(0.004,1.0-pitch*pitch);
  let u=(parallel-pitch*travel)/v;
  let l=max(0.1,j.plume.w);
  let depth=vehicleDepth(d,j.uv);
  let distanceAlong=clamp(u,0.0,l);
  let near=distanceAlong*pitch-travel;
  if(near<0.0 || near>depth+radius){discard;}
  let delta=q+near*d-distanceAlong*axis;
  let width=radius+j.state.z*distanceAlong;
  let norm=length(delta)/width;
  if(norm>2.6){discard;}
  let height=distanceAlong/l;
  let gate=1.0-smoothstep(0.21,1.0,height);
  let wobble=sin(f.time*83.0+j.state.w);
  let p=delta/width;
  let scroll=distanceAlong*0.42-f.time*19.0;
  let coords=vec3f(p.x*1.64+scroll*0.1,p.z*1.67+0.4*j.state.w,scroll+j.state.w);
  let n=turbulence(coords);
  let split=max(0.0,0.5-n);
  let broken=smoothstep(0.32,4.2,distanceAlong);
  let jetField=field(vec3f(delta.x*0.75+0.24*j.state.w,delta.z,scroll*0.42));
  let whorl=length(p+broken*(jetField.xyz-0.5)*vec3f(0.47,0.1,0.49));
  let rr=whorl+(0.49-n)*(0.26+1.02*height);
  let edge=1.0-smoothstep(0.2,1.05+height*0.33,rr);
  let shimmer=0.65+0.35*cos(distanceAlong*3.06/(radius+0.05)+wobble*0.33);
  let core=exp(-5.2*rr*rr)*exp(-distanceAlong*0.335)*(0.4+shimmer*0.59);
  let rim=exp(-2.45*rr*rr)*gate;
  let flow=clamp(0.015+1.34*n-0.87*split+0.26*jetField.a,0.14,1.0);
  let inner=smoothstep(-radius*0.9,0.03,u);
  let brake=f.time>18.0;
  let touchdown=brake && f.engines<=3.0;
  let concentration=select(select(0.39,0.96,f.engines<=3.0 || j.state.z>0.05),0.60,brake);
  var hue=mix(vec3f(0.55,0.36,1.0),vec3f(1.0,0.48,0.73),smoothstep(0.0,0.42,height));
  hue=mix(hue,vec3f(1.0,0.41,0.085),j.state.y);
  if(brake){
    hue=mix(hue,vec3f(1.0,0.885,0.755),0.63+0.25*j.state.y);
  }
  let packed=f.engines>16.0;
  var c=mix(vec3f(1.0,0.72,0.4),hue,broken)*core*select(0.88,0.16,packed);
  c+=hue*(edge*0.37+rim*0.38)*flow*concentration*gate;
  c+=vec3f(0.65,0.54,0.55)*max(0.0,n-0.25)*edge*gate*height*0.41;
  c+=vec3f(1.0,0.64,0.32)*exp(-rr*rr*0.69)*exp(-distanceAlong*0.52)*0.055;
  if(packed && distanceAlong>0.0){
    let seed=j.state.w;
    let undulation=field(vec3f(seed+4.2*p.x,3.76*p.z,scroll*.49));
    let turbulenceBand=field(vec3f(11.5*whorl+.32*jetField.y+seed,3.16*undulation.x,scroll*.34));
    let eddy=field(vec3f(p.z*26.21,seed+23.7*p.x,scroll*.44+undulation.z*2.15));
    let ridge=clamp(.84*(turbulenceBand.w-.43)+.33*(eddy.x-.5)+.27*(undulation.g-.48),-.43,.78);
    let shaft=gate*exp(-1.84*rr*rr)*(.28+.72*flow);
    c*=max(.3,1.+broken*ridge);
    c+=shaft*broken*vec3f(.163,.084,.091)*max(.0,.64+ridge+(.5-jetField.z));
    let basal=pow(max(0.,cos(distanceAlong*1.95+1.9*n+f.time*6.4)),4.);
    c+=shaft*vec3f(.53,.381,.187)*(.08+.42*basal)*exp(-distanceAlong*.27);
  }
  if(brake){
    let diamond=pow(max(0.0,cos(5.95*log(1.0+distanceAlong*0.22)*6.4+0.08*wobble)),2.5);
    let line=exp(-5.9*rr*rr)*gate*(0.31+0.73*diamond)*flow;
    c+=line*vec3f(1.0,0.69,0.42)*select(0.16,0.61,touchdown);
    c+=j.state.y*vec3f(1.0,0.76,0.49)*edge*gate;
  }
  c*=inner*mix(0.38,1.0,smoothstep(0.22,0.94,sqrt(v)));
  var radiant=0.0;
  if(parallel>0.0 && pitch< -0.001){
    let face=-parallel/pitch;
    let radial=length(q+face*d)/radius;
    let edgeSize=clamp(2.0*f.lens*face/(f.height*radius*max(-pitch,0.16)),0.018,0.23);
    let aperture=1.0-smoothstep(0.951-edgeSize,0.951+edgeSize,radial);
    let innerFace=length(q+(face-0.51*radius/pitch)*d+0.51*radius*axis)/radius;
    let throat=(q+face*d)/radius;
    let local=j.across;
    let meridian=cross(local,axis);
    let theta=atan2(dot(throat,local)+.00001,dot(throat,meridian));
    let taper=clamp((innerFace-.63)*1.88,0.,1.);
    let wear=field(vec3f(7.84*theta,j.state.w,taper*2.18));
    let lining=innerFace*39.8+wear.g*.8;
    let tubes=cos(62.*theta+.34*wear.x)*smoothstep(.0,.31,taper)*(1.-smoothstep(.031,.085,edgeSize));
    let glow=clamp(.55+.34*wear.r+.29*wear.w-.22*taper-.15*radial+.034*tubes+.068*cos(lining),.29,1.1);
    let incandescent=(1.0-smoothstep(0.625-edgeSize,0.67+edgeSize,innerFace))*aperture;
    let copper=vec3f(2.15,1.42,.69)*glow+vec3f(.185,.113,.041)*smoothstep(.76,.925,radial);
    let incandescentFalloff=.96+.04*wear.g;
    radiant=aperture*smoothstep(0.05,0.64,j.state.x)*smoothstep(0.045,0.48,-pitch);
    c*=1.0-0.62*aperture;
    c+=aperture*copper+incandescent*vec3f(3.93,3.58,3.01)*incandescentFalloff;
    c+=vec3f(1.0,0.53,0.2)*exp(-radial*radial*0.62)*0.145;
  }
  return vec4f(max(vec3f(0),c)*j.state.x,radiant);
}
`;
