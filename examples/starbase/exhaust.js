export const exhaust = `
struct Jet {
  @builtin(position) position:vec4f,
  @location(0) uv:vec2f,
  @location(1) @interpolate(flat) mouth:vec4f,
  @location(2) @interpolate(flat) plume:vec4f,
  @location(3) @interpolate(flat) state:vec4f,
  @location(4) @interpolate(flat) across:vec3f,
}

fn descent()->f32{
  if(f.time<=23.0){return 0.0;}
  if(f.events.y<0.0){return select(0.0,1.0,f.engines<=3.0);}
  return smoothstep(0.0,0.55,f.time-f.events.y);
}

fn shutdown()->f32{
  let age=f.time-f.events.w;
  return select(0.0,1.0-smoothstep(0.0,0.46,age),f.events.w>0.0 && age>=0.0);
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
  let residual=select(0.0,0.7*shutdown(),bank==0u);
  let strength=select(max(f.firing[bank],residual),select(f.control.z,f.control.w,i>=36u),ship);
  let late=f.time>15.36;
  let settled=descent();
  let failed=f.firing.w>0.5 && i<13u && i%3u==2u;
  let on=select(!failed && strength>0.03,f.second>0.0,ship);
  let idle=vec4f(-3,-3,0,1);
  if(!on || strength<0.001 || distance(f.eye,origin)>1300.0){
    return Jet(idle,vec2f(0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),lateral);
  }
  let start=f32(i)*1.763;
  let seed=fract(sin(start+0.1)*157.21);
  let surge=sin(f.time*17.3+start*2.7)*sin(f.time*41.9+start);
  let flicker=0.93+0.045*sin(f.time*53.7+start)+0.03*cos(f.time*74.6+start*4.0)+0.045*surge;
  let mixLevel=select(smoothstep(0.0,0.34,strength),smoothstep(0.0,0.52,strength),ship);
  let burst=max(0.0,1.0-smoothstep(0.04,0.51,f.time-f.events.x));
  let ignition=select(max(max(1.0-smoothstep(2.51,4.68,f.time),0.72*burst),shutdown()*smoothstep(0.0,0.12,f.time-f.events.w)),1.0-smoothstep(0.25,1.01,f.time-f.events.z),ship);
  let lift=mix(63.0,46.0,settled);
  let spread=0.007*vec2f(sin(start*23.0+f.time*6.1),cos(start*.87+f.time*9.2));
  let wander=spread.x*lateral+spread.y*cross(lateral,axis);
  let exit=-axis+crossSection*select(0.0025,0.012,ship)+wander;
  let direction=normalize(exit);
  let separation=distance(f.booster+34.2*f.axis,f.ship-25.94*f.nose);
  var reach=select(lift,clamp(separation*1.5,1.0,57.0),ship);
  if (!ship && f.time<8.96) {reach=min(reach,max(1.0,origin.y+0.3));}
  let len=reach*(0.79+0.24*seed)*flicker*sqrt(mixLevel)*mix(0.66,1.12,sqrt(strength))*select(1.0,mix(1.0,0.2,smoothstep(0.0,0.24,f.time-f.events.w)),residual>0.0);
  let pa=pixel(origin);
  let pb=pixel(origin+direction*len);
  let grow=select(select(0.062,mix(0.064,0.034,settled),late),select(0.115,0.16,spec.w>0.9),ship);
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

fn methalox(r:f32,s:f32,h:f32,size:f32,seed:f32,power:f32,flow:vec3f,solo:f32,section:vec2f)->vec3f{
  let cell=size*mix(2.48,3.68,power);
  let x=s/cell;
  let pull=1.0-exp(-.29*s);
  let fall=smoothstep(.055,.86,h);
  let z=s*.34-f.time*12.4;
  let skew=field(vec3f(section*.64+vec2f(.91*seed,-.117*seed),z*.42));
  let fold=field(vec3f(section*1.74+skew.zw*1.18+seed,z*.88+.86*skew.g));
  let eddy=field(vec3f(section*(3.54+1.74*fall)+fold.rg*1.36-3.5*seed,z*1.43));
  let strands=field(vec3f(section*11.8+1.29*eddy.zy+fold.zw,z*.71+seed*3.13));
  let fine=field(vec3f(section*17.4+2.56*strands.wz,z*3.71+fold.w));
  let plume=dot(vec4f(skew.r,fold.g,eddy.b,strands.w),vec4f(.24,.41,.21,.14));
  let pulse=.65*(skew.y-.5)+.32*(fold.r-.5)+.22*(eddy.a-.5);
  let edge=(1.0+.25*solo)*(.08+.85*pull+1.77*fall);
  let shear=r+((.5-plume)*1.57+.35*(.5-eddy.y)+.1*(.5-fine.x))*edge;
  let phase=x*(1.0+0.024*x)+.03*sin(f.time*28.+seed)+pulse*min(x*.69,1.2);
  let diamonds=exp(-.18*x)*mix(.72,1.,solo)*(1.-smoothstep(6.0,10.0,x));
  let beat=.5-.5*cos(6.28318*phase);
  let q=max(.0,shear/(1.-.28*beat*diamonds));
  let root=exp(-5.9*q*q)*exp(-s/(size*mix(1.6,4.6,power)));
  let shock=exp(-7.2*q*q)*pow(beat,3.8)*diamonds;
  let rim=(q-.72)/.17;
  let shell=exp(-rim*rim)*exp(-.27*x);
  let wind=clamp(.49+1.33*(plume-.5)+.57*(eddy.y-.5)+.51*(strands.g-.5)+.39*(fine.b-.5),.02,1.1);
  let noise=smoothstep(.14+.23*h,.84,wind);
  let bloom=(1.-smoothstep(.56,1.22,h))*exp(-1.5*h);
  let body=exp(-1.89*q*q)*bloom*mix(1.,.12+1.2*noise,pull);
  let near=vec3f(.065,.60,1.54);
  let blue=vec3f(.024,.235,1.22);
  let violet=vec3f(.139,.235,.768);
  let hot=mix(vec3f(.654,.484,.573),vec3f(.395,.628,1.071),smoothstep(.28,.69,flow.x));
  let pearls=mix(vec3f(.85,1.21,2.06),vec3f(.72,.66,1.36),smoothstep(.7,4.8,x));
  var c=root*vec3f(2.65,3.3,4.12)*(1.0+.19*pulse);
  c+=shock*pearls*(.62+1.82*wind);
  c+=shell*mix(near,blue,smoothstep(.1,1.8,x))*(.34+.94*wind);
  c+=body*mix(blue,violet,smoothstep(.035,.66,h))*(.49+.53*wind);
  let n=exp(-1.05*r*r)*smoothstep(.29,.74,plume+.48*(strands.r-.5)+.11*(fine.y-.5));
  c+=bloom*pull*hot*n*(.095+1.22*noise);
  c*=1.-smoothstep(.36,.98,h);
  return mix(c*.42+vec3f(.056,.046,.04)*body,c,solo);
}

fn curtain(place:vec2f,r:f32,s:f32,h:f32,seed:f32,n:f32)->vec3f{
  let flow=f.time*5.2;
  let bend=field(vec3f(place*0.55,s*0.09-flow*0.35));
  let lane=place+(bend.xy-0.5)*(0.35+0.075*s);
  let broad=field(vec3f(lane*1.15,s*0.055-flow*0.3));
  let streak=field(vec3f(lane*3.7+seed*0.13,s*0.12-flow*0.63));
  let hair=field(vec3f(lane*9.4,s*0.24-flow*1.25));
  let billow=field(vec3f(place*0.95+bend.zw,s*0.47-flow*1.7));
  let ribs=clamp(0.5+1.45*(streak.x-0.5)+0.8*(hair.y-0.5)+0.95*(broad.z-0.5),0.0,1.25);
  let rough=clamp(0.56+1.2*(billow.x-0.5)+0.8*(n-0.5),0.12,1.2);
  let away=smoothstep(0.15,2.8,s);
  let mingle=smoothstep(2.0,13.0,s);
  let gate=1.0-smoothstep(0.34,1.0,h);
  let edge=r+(0.5-billow.w)*0.62*mingle;
  let tongue=exp(-3.3*r*r)*exp(-0.115*s);
  let shell=exp(-15.0*(r-0.74)*(r-0.74))*exp(-0.21*s);
  let veil=exp(-1.55*edge*edge)*gate;
  let patches=smoothstep(0.36,0.7,broad.x+0.34*(streak.w-0.5));
  let mauve=mix(vec3f(0.33,0.25,0.68),vec3f(0.72,0.38,0.5),patches*mingle);
  var c=tongue*away*(0.18+1.05*ribs)*vec3f(0.36,0.34,0.88);
  c+=shell*gate*away*(0.35+0.8*ribs)*vec3f(0.1,0.19,0.7);
  c+=veil*mix(0.12,1.0,mingle)*(0.08+0.85*ribs*ribs+0.3*ribs)*rough*mauve*0.8;
  let ember=smoothstep(0.61,0.79,billow.y+0.22*(hair.w-0.5));
  c+=ember*veil*away*vec3f(0.34,0.16,0.09)*exp(-0.09*s);
  return c;
}

@fragment
fn gases(j:Jet)->@location(0) vec4f{
  let origin=j.mouth.xyz;
  let radius=j.mouth.w;
  let axis=j.plume.xyz;
  let seed=j.state.w;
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
  let wobble=sin(f.time*83.0+seed);
  let p=delta/width;
  let ship=seed>=32.5*1.763;
  let packed=!ship && f.engines>16.0;
  let brake=!ship && f.time>23.0;
  let scroll=distanceAlong*0.42-f.time*19.0;
  let coords=vec3f(p.x*1.64+scroll*0.1,p.z*1.67+0.4*seed,scroll+seed);
  let spin=field(vec3f(p.x*2.1+0.9*seed,p.z*1.3+seed+f.time*1.4,scroll*.273)).xyz-.5;
  let n=turbulence(coords+spin*(.22+.76*height));
  let broken=smoothstep(0.32,4.2,distanceAlong);
  let jetField=field(vec3f(delta.x*0.75+0.24*seed,delta.z,scroll*0.42));
  let whorl=length(p+broken*(jetField.xyz-0.5)*vec3f(.61,.32,.68));
  let inner=smoothstep(-radius*0.9,0.03,u);
  var c=vec3f(0.0);
  if(brake){
    let solo=descent();
    let strands=field(vec3f(p.x*1.9+seed,p.z*1.9,distanceAlong*0.19-f.time*8.7));
    let power=clamp(j.state.x,0.0,1.0);
    let fray=strands.x*0.64+strands.w*0.36;
    let ragged=mix(norm,whorl,0.3+0.59*height)+(0.5-fray)*(0.12+1.33*height);
    let section=vec2f(dot(delta,j.across),dot(delta,cross(axis,j.across)))/(radius+.021*distanceAlong);
    c=methalox(max(0.0,ragged),distanceAlong,height,radius,seed,power,vec3f(jetField.a,fray,strands.y),solo,section);
    let warm=mix(vec3f(1.9,0.72,0.16),vec3f(1.2,0.3,0.05),smoothstep(0.0,0.3,height));
    c=mix(c,warm*exp(-1.9*ragged*ragged)*gate*(0.6+1.1*n),0.8*j.state.y);
  }else if(!ship){
    let transverse=cross(j.across,f.axis);
    let point=origin+delta-f.booster;
    let place=vec2f(dot(point,j.across),dot(point,transverse));
    c=curtain(place,max(0.0,mix(norm,whorl,0.7)+(0.49-n)*(0.12+0.6*height)),distanceAlong,height,seed,n);
    c*=select(2.1,1.0,packed);
    let light=exp(-2.0*whorl*whorl)*gate*(0.25+1.2*n);
    c=mix(c,light*vec3f(1.05,0.43,0.12)*select(1.0,0.32,packed),0.85*j.state.y);
  }else{
    let split=max(0.0,0.5-n);
    let rr=whorl+(0.49-n)*(0.26+1.02*height);
    let edge=1.0-smoothstep(0.2,1.05+height*0.33,rr);
    let shimmer=0.65+0.35*cos(distanceAlong*3.06/(radius+0.05)+wobble*0.33);
    let core=exp(-5.2*rr*rr)*exp(-distanceAlong*0.335)*(0.4+shimmer*0.59);
    let rim=exp(-2.45*rr*rr)*gate;
    let flow=clamp(0.015+1.34*n-0.87*split+0.26*jetField.a,0.14,1.0);
    let concentration=select(0.326,0.91,f.engines<=3.0);
    var hue=mix(vec3f(0.4,0.42,1.0),vec3f(0.72,0.45,0.9),smoothstep(0.0,0.42,height));
    hue=mix(hue,vec3f(1.0,0.41,0.085),j.state.y);
    c=mix(vec3f(0.8,0.86,1.0),hue,broken)*core*0.88;
    c+=hue*(edge*0.37+rim*0.38)*flow*concentration*gate;
    c+=vec3f(0.5,0.52,0.65)*max(0.0,n-0.25)*edge*gate*height*0.41;
    let band=field(vec3f(p.x+spin.z*2.0,p.z*3.8+spin.x*.47,scroll*.43+2.11*seed));
    let veil=field(vec3f(p.z*5.4+band.y,p.x*5.9+band.z,scroll*.66+band.y));
    let thin=exp(-rr*rr*3.5)*gate;
    let tongue=smoothstep(.31,.83,n+.46*(band.z-.5)+.32*(veil.g-.5)-.1*rr);
    let col=mix(vec3f(.126,.313,.942),vec3f(1.0,.492,.151),smoothstep(.46,.8,band.x+spin.z*.31));
    c=mix(c*vec3f(.51,.65,.92),vec3f(.3,.48,.72)*c,.32);
    c+=mix(col,vec3f(.81,.89,1.13),.38)*thin*(.16+1.43*tongue)*exp(-distanceAlong*.112);
    c+=vec3f(.22,.33,.62)*edge*(.075+.54*tongue)*gate*exp(-distanceAlong*.081);
    if(parallel<0.){c*=(1.32+2.24*tongue);}
  }
  c*=visible*inner*mix(0.38,1.0,smoothstep(0.22,0.94,sqrt(v)));
  var radiant=0.0;
  if(parallel>0.0 && pitch< -0.001 && -parallel/pitch<depth+.085){
    let face=-parallel/pitch;
    let disk=(q+face*d)/radius;
    let radial=length(disk);
    let edgeSize=clamp(2.0*f.lens*face/(f.height*radius*max(-pitch,0.16)),0.018,0.23);
    let aperture=1.0-smoothstep(0.951-edgeSize,0.951+edgeSize,radial);
    let meridian=normalize(cross(j.across,axis));
    let theta=atan2(dot(disk,j.across)+0.00001,dot(disk,meridian));
    let flat=vec2f(dot(disk,j.across),dot(disk,meridian));
    let vent=fract(sin(seed*17.26+6.32)*294.7);
    let age=fract(sin(seed*9.71+2.13)*173.9);
    let leak=field(vec3f(flat*1.7+4.2*seed,1.9*f.time));
    let grain=field(vec3f(flat*7.3+5.72*seed,radial*2.1));
    let splash=field(vec3f(flat*3.1+leak.xy*1.6+6.7*seed,f.time*6.3));
    let rimDepth=select(0.49,0.84,radius>0.8)*(0.9+0.22*vent);
    let skew=0.075*vec2f(cos(seed*5.1),sin(seed*5.1))+0.09*(leak.zw-0.5);
    let bore=length(disk+(d/(-pitch)+axis)*rimDepth+j.across*skew.x+meridian*skew.y);
    let rootRadius=select(0.58,0.6,radius>0.8)+0.06*(age-0.5)+0.24*(splash.x-0.5);
    let fine=1.0-smoothstep(0.033,0.085,edgeSize);
    let tubes=cos(84.0*theta+1.4*grain.r)*smoothstep(0.5,0.8,bore)*fine;
    let scorch=smoothstep(0.52,0.78,leak.r+0.25*(grain.g-0.5)+0.1*(vent-0.5));
    let sun=mix(vec3f(3.25,2.5,1.42),vec3f(3.0,2.52,1.75),age);
    let ice=vec3f(2.35,2.85,3.6);
    let tint=mix(mix(sun,ice,select(0.0,0.72,brake)),vec3f(3.3,1.5,0.42),0.45*j.state.y*select(1.0,0.0,packed));
    let tone=1.035+.16*(vent-.5)+.11*tubes+.40*(grain.b-.5)-.15*scorch;
    let lip=1.0-0.3*smoothstep(0.8,0.95,radial);
    let hot=1.0-smoothstep(rootRadius-0.059-edgeSize,rootRadius+0.067+edgeSize,bore);
    let burst=smoothstep(0.6,0.8,splash.y+0.17*(vent-0.5)+0.1*(leak.b-0.5));
    let wall=mix(1.,.67 + .20*age,smoothstep(.31,.56,-pitch)*(1.-smoothstep(.68,.93,-pitch)));
    let interior=tint*tone*lip*wall+vec3f(2.4,2.5,2.7)*hot*(0.8+0.5*leak.g)+vec3f(1.5,1.35,1.05)*burst;
    radiant=aperture*smoothstep(0.025,0.58,j.state.x)*smoothstep(0.045,0.48,-pitch);
    c*=1.-.81*aperture;
    c+=aperture*interior;
    let halo=mix(vec3f(1.0,.66,.32),vec3f(.12,.5,1.2),select(0.0,1.0,brake));
    c+=halo*exp(-.83*radial*radial)*(.05+.2*burst);
  }
  return vec4f(max(vec3f(0),c)*j.state.x,radiant);
}
`;
