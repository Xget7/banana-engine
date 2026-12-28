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
  let strength=select(f.firing[bank],select(f.control.z,f.control.w,i>=36u),ship);
  let late=f.time>15.36;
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
  let ignition=select(max(1.0-smoothstep(2.51,4.68,f.time),0.48*burst),1.0-smoothstep(0.25,1.01,f.time-f.events.z),ship);
  let lift=select(63.0,47.0,late && small);
  let spread=0.007*vec2f(sin(start*23.0+f.time*6.1),cos(start*.87+f.time*9.2));
  let wander=spread.x*lateral+spread.y*cross(lateral,axis);
  let exit=-axis+crossSection*select(0.0025,0.012,ship)+wander;
  let direction=normalize(exit);
  let separation=distance(f.booster+34.2*f.axis,f.ship-25.94*f.nose);
  var reach=select(lift,clamp(separation*1.5,1.0,57.0),ship);
  if (!ship && f.time<8.96) {reach=min(reach,max(1.0,origin.y+0.3));}
  let len=reach*(0.79+0.24*seed)*flicker*sqrt(mixLevel)*mix(0.66,1.12,sqrt(strength));
  let pa=pixel(origin);
  let pb=pixel(origin+direction*len);
  let grow=select(select(0.062,select(0.071,0.047,small),late),select(0.115,0.16,spec.w>0.9),ship);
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
  if(near<0.0 || near>depth+radius*1.5){discard;}
  let cover=select(1.,smoothstep(-.02,.15,parallel+depth*pitch),parallel<0. && pitch>0.);
  let visible=cover*(1.-smoothstep(-.22,1.47,(near-depth)/radius));
  if(visible<.001){discard;}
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
  let spin=field(vec3f(p.x*2.1+0.9*j.state.w,p.z*1.3+j.state.w+f.time*1.4,scroll*.273)).xyz-.5;
  let n=turbulence(coords+spin*(.22+.76*height));
  let split=max(0.0,0.5-n);
  let broken=smoothstep(0.32,4.2,distanceAlong);
  let jetField=field(vec3f(delta.x*0.75+0.24*j.state.w,delta.z,scroll*0.42));
  let whorl=length(p+broken*(jetField.xyz-0.5)*vec3f(.61,.32,.68));
  let rr=whorl+(0.49-n)*(0.26+1.02*height);
  let edge=1.0-smoothstep(0.2,1.05+height*0.33,rr);
  let shimmer=0.65+0.35*cos(distanceAlong*3.06/(radius+0.05)+wobble*0.33);
  let core=exp(-5.2*rr*rr)*exp(-distanceAlong*0.335)*(0.4+shimmer*0.59);
  let rim=exp(-2.45*rr*rr)*gate;
  let flow=clamp(0.015+1.34*n-0.87*split+0.26*jetField.a,0.14,1.0);
  let inner=smoothstep(-radius*0.9,0.03,u);
  let brake=f.time>23.0;
  let touchdown=brake && f.engines<=3.0;
  let concentration=select(select(0.326,0.91,f.engines<=3.0 && j.state.z>0.05),0.60,brake);
  var hue=mix(vec3f(0.55,0.36,1.0),vec3f(1.0,0.48,0.73),smoothstep(0.0,0.42,height));
  hue=mix(hue,vec3f(1.0,0.41,0.085),j.state.y);
  if(brake){
    hue=mix(hue,vec3f(1.0,0.885,0.755),0.63+0.25*j.state.y);
  }
  let ship=j.state.w>=32.5*1.763;
  let packed=!ship && f.engines>16.0;
  var c=mix(vec3f(1.0,0.72,0.4),hue,broken)*core*select(0.88,0.16,packed);
  c+=hue*(edge*0.37+rim*0.38)*flow*concentration*gate;
  c+=vec3f(0.65,0.54,0.55)*max(0.0,n-0.25)*edge*gate*height*0.41;
  c+=vec3f(1.0,0.64,0.32)*exp(-rr*rr*0.69)*exp(-distanceAlong*0.52)*0.055;
  if(packed && distanceAlong>0.0){
    let seed=j.state.w;
    let weave=j.across*p.x+cross(axis,j.across)*p.z;
    let undulation=field(vec3f(seed+4.2*p.x,3.76*p.z,scroll*.49)+weave);
    let stream=field(vec3f(7.6*p.x+seed+.27*jetField.g,p.z*5.33,scroll*1.32)+spin*2.13);
    let turbulenceBand=field(vec3f(11.5*whorl+.32*jetField.y+seed,3.16*undulation.x,scroll*.34));
    let eddy=field(vec3f(p.z*26.21,seed+23.7*p.x,scroll*.44+undulation.z*2.15));
    let ridge=clamp(.84*(turbulenceBand.w-.43)+.33*(eddy.x-.5)+.27*(undulation.g-.48),-.43,.78);
    let shaft=gate*exp(-1.84*rr*rr)*(.28+.72*flow);
    let filament=field(vec3f(p.z*18.1+seed,p.x*11.6+2.9*eddy.w,scroll*.48+undulation.z*.48));
    let wake=field(vec3f(origin.xz*.39+spin.xy*1.9,scroll*.41));
    let knot=clamp(2.6*(wake.x-.475)+.84*(filament.r-.54)+1.1*ridge,-.79,1.45);
    let flare=exp(-2.45*rr*rr)*exp(-distanceAlong*.28)*flow;
    let drift=field(vec3f((origin.xz+delta.xz)*.45,scroll*.82));
    let haze=field(vec3f(drift.xy*1.74+delta.xz*.68+origin.xz*.82,scroll*.62));
    let tongue=smoothstep(.3,.88,haze.w+.19*stream.g+.24*(undulation.g-.5)+.19*ridge);
    let strand=cos(distanceAlong*(1.82+.17*spin.x)+3.72*undulation.g+seed+.48*wobble);
    c*=max(.18,1.+broken*(.67*ridge+.87*knot));
    c*=mix(vec3f(.81,.77,.88),vec3f(.97,.44,.45),tongue*.47);
    c+=edge*gate*(.019+.115*tongue)*vec3f(.87,.35,.32)*(.4+drift.z);
    c+=vec3f(.069,.085,.229)*gate*edge*(.33+.68*filament.y)*max(.04,.41+.57*strand+.33*knot);
    c+=vec3f(.18,.062,.029)*flare*(.23+1.43*wake.r);
    c+=shaft*broken*vec3f(.163,.084,.091)*max(.0,.64+ridge+(.5-jetField.z));
    let basal=pow(max(0.,cos(distanceAlong*1.95+1.9*n+f.time*6.4)),4.);
    c+=shaft*vec3f(.53,.381,.187)*(.08+.42*basal)*exp(-distanceAlong*.27);
  }
  if(ship){
    let band=field(vec3f(p.x+spin.z*2.0,p.z*3.8+spin.x*.47,scroll*.43+2.11*j.state.w));
    let veil=field(vec3f(p.z*5.4+band.y,p.x*5.9+band.z,scroll*.66+band.y));
    let thin=exp(-rr*rr*3.5)*gate;
    let tongue=smoothstep(.31,.83,n+.46*(band.z-.5)+.32*(veil.g-.5)-.1*rr);
    let col=mix(vec3f(.126,.313,.942),vec3f(1.0,.492,.151),smoothstep(.4,.75,band.x+spin.z*.31));
    let inside=parallel<0.;
    c=mix(c*vec3f(.51,.65,.92),vec3f(.3,.48,.72)*c,.32);
    c+=mix(col,vec3f(.81,.89,1.13),.38)*thin*(.16+1.43*tongue)*exp(-distanceAlong*.112);
    c+=vec3f(.22,.33,.62)*edge*(.075+.54*tongue)*gate*exp(-distanceAlong*.081);
    if(inside){ c*=(1.32+2.24*tongue); }
  }
  if(brake && !ship){
    let diamond=pow(max(0.0,cos(5.95*log(1.0+distanceAlong*0.22)*6.4+0.08*wobble)),2.5);
    let line=exp(-5.9*rr*rr)*gate*(0.31+0.73*diamond)*flow;
    c+=line*vec3f(1.0,0.69,0.42)*select(0.16,0.61,touchdown);
    c+=j.state.y*vec3f(1.0,0.76,0.49)*edge*gate;
  }
  c*=visible*inner*mix(0.38,1.0,smoothstep(0.22,0.94,sqrt(v)));
  var radiant=0.0;
  if(parallel>0.0 && pitch< -0.001 && -parallel/pitch<depth+.085){
    let face=-parallel/pitch;
    let radial=length(q+face*d)/radius;
    let edgeSize=clamp(2.0*f.lens*face/(f.height*radius*max(-pitch,0.16)),0.018,0.23);
    let aperture=1.0-smoothstep(0.951-edgeSize,0.951+edgeSize,radial);
    let disk=(q+face*d)/radius;
    let meridian=normalize(cross(j.across,axis));
    let theta=atan2(dot(disk,j.across)+0.00001,dot(disk,meridian));
    let index=j.state.w;
    let leak=field(vec3f(1.4*theta,4.2*index,0.9*f.time));
    let grain=field(vec3f(theta*19.7,5.72*index,radial*4.7));
    let streak=field(vec3f(disk.xy*15.0+disk.z,6.7*index+f.time*6.3));
    let vent=fract(sin(index*17.26+6.32)*294.7);
    let rimDepth=select(0.49,0.84,radius>0.8);
    let rootRadius=select(0.68,0.615,radius>0.8);
    let bore=length(disk+(d/(-pitch)+axis)*rimDepth);
    let taper=clamp((bore-0.58)*1.68,0.,1.);
    let tubes=cos(84.*theta+.73*grain.r)*smoothstep(.08,.44,taper)*(1.-smoothstep(.033,.085,edgeSize));
    let turn=cos(49.4*bore+.6*grain.x);
    let wear=.39*leak.g+.24*grain.x+.22*grain.b+.15*streak.g;
    let arc=sin(2.8*theta+index+streak.w*.6+0.21*wobble);
    let flare=smoothstep(.54,.80,wear+.10*arc-.11*vent);
    let wall=clamp(.62+.78*wear-.31*taper-.205*radial+.069*tubes+.043*turn+.107*arc,.23,1.3);
    let blue=vec3f(.90,1.24,1.64);
    let sun=vec3f(2.35,1.54,.82);
    let edgeLight=smoothstep(.78,.926,radial);
    let scuff=mix(sun,blue,.28*vent);
    let scorch=.35*smoothstep(.47,.9,leak.r+.17*vent);
    let steel=scuff*wall*(1.-scorch)+vec3f(.36,.22,.094)*edgeLight;
    let occlusion=smoothstep(0.0,0.43,vent+0.19*wobble+0.19*leak.r);
    let lit=1.-smoothstep(rootRadius-edgeSize,rootRadius+edgeSize+.04,bore+0.035*(grain.x-.5));
    let direct=smoothstep(.66,.91,-pitch);
    let blaze=vec3f(3.73,3.21,2.64)*(0.054+.86*max(occlusion,direct)+.104*streak.x);
    let oxide=mix(1.0,.55+.52*vent+.33*flare,select(0.,1.-direct,packed));
    let interior=steel*oxide+blaze*lit+vec3f(1.16,.94,.43)*flare;
    radiant=aperture*smoothstep(0.025,0.58,j.state.x)*smoothstep(0.045,0.48,-pitch);
    c*=1.-.81*aperture;
    c+=aperture*interior;
    c+=vec3f(1.0,.63,.24)*exp(-.83*radial*radial)*(.075+.26*flare);
  }
  return vec4f(max(vec3f(0),c)*j.state.x,radiant);
}
`;
