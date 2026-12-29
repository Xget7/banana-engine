export const steam = `

fn span(origin:vec3f, direction:vec3f, radii:vec3f)->vec2f{
  let p=origin/radii;
  let d=direction/radii;
  let inv=1.0/dot(d,d);
  let B=dot(p,d)*inv;
  let h=B*B-(dot(p,p)-1.0)*inv;
  if(h<=0.0){return vec2f(1e6,-1.0);}
  return max(vec2f(0.0),-B+vec2f(-1.0,1.0)*sqrt(h));
}
fn scatter(s:vec3f, sig:f32, shade:f32, warm:f32, ds:f32)->vec4f{
  let day=mix(vec3f(0.165,0.196,0.246),vec3f(1.02,0.99,0.94),clamp(shade,0.0,1.0));
  let signal=day+warm*vec3f(1.13,0.468,0.109);
  let shoulder=0.25*(1.0-exp(-4.0*max(vec3f(0),signal-0.747)));
  let light=min(signal,vec3f(0.747))+shoulder;
  let alpha=1.0-exp(-sig*ds);
  return vec4f(light*alpha,alpha);
}

const trench=vec2f(-.62,-.7846);
const whirl=mat3x3f(vec3f(.36,.48,-.8),vec3f(-.8,.6,0.),vec3f(.48,.64,.6));

struct Surge{near:f32,far:f32,loft:f32,grain:f32,swell:f32,boil:f32,clock:f32,haze:f32,worn:f32,landed:bool,drift:vec3f}

fn liftoff()->Surge{
  let y=select(f.time+.95,f.sky.y,f.sky.x>=0.);
  let water=max(0.,y+2.4);
  let age=max(0.,y-3.5);
  let late=max(0.,y-3.95);
  let spray=9.+51.*(1.-exp(-.5*water));
  let near=spray+104.*(1.-exp(-.74*age))+5.6*age;
  let far=spray+92.*(1.-exp(-.66*late))+5.1*late;
  let loft=mix(.84,1.02,smoothstep(.2,2.9,age))*(1.-.19*smoothstep(2.9,9.,age));
  let grain=3.7+.071*near;
  let sprayScale=select(smoothstep(2.67,3.44,f.time),smoothstep(-2.4,-1.2,y),f.sky.x>=0.);
  let haze=sprayScale*(1.-smoothstep(23.,35.,y));
  let worn=smoothstep(14.,34.,y);
  return Surge(near,far,loft,grain,1.02*grain,smoothstep(0.,.95,age),y,haze,worn,false,vec3f(-.7,.0,-.72)*max(0.,y-6.)*1.5);
}

fn arrival()->Surge{
  let contact=select(f.time-37.12,f.sky.z-390.2,f.sky.x>=0.);
  let age=max(0.,contact+7.2);
  let rest=max(0.,contact);
  let nozzle=f.booster-35.6*f.axis;
  let height=nozzle.y-1.86;
  let strike=nozzle.xz-f.axis.xz*height/max(.5,f.axis.y);
  let aimed=1.-smoothstep(17.,31.,length(strike));
  let lit=(1.-smoothstep(88.,116.,height))*aimed;
  let held=smoothstep(28.,46.,height)*(1.-smoothstep(9.,17.,abs(f.booster.x)));
  let haze=select(lit,held,f.events.w>0.)*smoothstep(0.,.5,age)*(1.-smoothstep(9.,19.,rest));
  let near=6.+58.*(1.-exp(-.24*age))+2.6*age;
  let grain=3.4+.118*near;
  let loft=mix(.32,.54,smoothstep(.6,8.5,age))*(1.-.23*smoothstep(2.,14.,rest));
  let hub=clamp(strike,vec2f(-7.),vec2f(7.))*(1.-smoothstep(0.,3.,age));
  let wind=vec2f(-.7,-.72)*(.53*age+1.17*rest+.044*rest*rest);
  return Surge(near,near,loft,grain,1.02*grain,smoothstep(.1,1.5,age),age,haze,smoothstep(.6,16.,rest),true,vec3f(hub.x+wind.x,0.,hub.y+wind.y));
}

fn grade(p:vec2f)->f32{
  if(dot(p,p)<1267.){return 1.86;}
  let slab=abs(p-vec2f(-67.,0.))-vec2f(118.,98.);
  return mix(.8,-.9,smoothstep(0.,14.,max(slab.x,slab.y)));
}

fn landfall(eye:vec3f,dir:vec3f)->f32{
  if(dir.y>=-.0001){return 1e6;}
  let disc=(1.86-eye.y)/dir.y;
  let top=eye.xz+dir.xz*disc;
  if(disc>0. && dot(top,top)<1267.){return disc;}
  let slab=(.8-eye.y)/dir.y;
  let level=grade(eye.xz+dir.xz*slab);
  return max(0.,(min(level,.8)-eye.y)/dir.y);
}

fn smoothField(q:vec3f)->vec4f{
  let c=q-.5;
  let cell=floor(c);
  let u=c-cell;
  return textureSampleLevel(randomField,repeatSampler,(cell+u*u*(3.-2.*u)+.5)/64.,0.);
}

fn bulge(n:vec4f)->f32{
  return max(abs(2.*n.r-1.),abs(2.*n.g-1.));
}

fn puff(p:vec3f,c:vec3f,radius:f32)->f32{
  let d=p-c;
  return radius-length(vec3f(d.x,d.y*select(1.,.46,d.y<0.),d.z));
}

fn mound(q:vec3f,s:Surge)->f32{
  let a=dot(q.xz,trench);
  let b=dot(q.xz,vec2f(.7846,-.62));
  let side=smoothstep(-.12,.12,a/s.near);
  let r=mix(s.far,s.near,side);
  let p=vec3f(abs(a),q.y*mix(1.3,1.,side)/s.loft,b)/r;
  let head=max(puff(p,vec3f(.77,.43,.04),.25),puff(p,vec3f(.53,.29,-.13),.2));
  let foot=max(puff(p,vec3f(.86,.15,-.2),.2),puff(p,vec3f(.62,.13,.25),.21));
  let neck=max(puff(p,vec3f(.33,.12,.07),.17),puff(p,vec3f(.42,.24,.13),.13));
  let radial=length(p.xz);
  let spill=smoothstep(5.,13.,s.clock);
  let skirt=min(.1+.05*side+.05*spill-p.y,.4+.2*spill-radial);
  let fan=puff(p,vec3f(.46,.3,0.),.42)-.5*s.boil;
  return max(max(max(head,foot),max(neck,skirt)),fan)*r*(.42+.44*s.loft);
}

fn bloom(q:vec3f,s:Surge)->f32{
  let p=vec3f(q.x,q.y/s.loft,q.z)/s.near;
  let radial=length(p.xz);
  let c=p.xz/max(.001,radial);
  let two=vec2f(c.x*c.x-c.y*c.y,2.*c.x*c.y);
  let three=vec2f(c.x*two.x-c.y*two.y,c.x*two.y+c.y*two.x);
  let five=vec2f(two.x*three.x-two.y*three.y,two.x*three.y+two.y*three.x);
  let tall=.5*dot(three,vec2f(.62,.78))+.32*dot(five,vec2f(-.36,.93))+.3*dot(two,vec2f(-.8,.6));
  let wide=.55*dot(two,vec2f(.42,-.91))+.45*dot(five,vec2f(.88,.47));
  let ring=vec2f(radial-.59-.15*wide,p.y-.19-.16*tall);
  let roll=.255+.1*tall-length(vec2f(ring.x,ring.y*select(1.,.55,ring.y<0.)));
  let toe=.14+.05*wide-length(vec2f(radial-.85-.16*wide,p.y-.03));
  let apron=min(.17+.05*tall-p.y,.66-radial);
  let core=.31-length(vec2f(radial-.16,p.y-.15));
  return max(max(roll,toe),max(apron,core))*s.near*.88;
}

fn mass(q:vec3f,s:Surge)->f32{
  if(s.landed){return bloom(q,s);}
  return mound(q,s);
}

fn blast(q:vec3f)->f32{
  let d=q-f.booster;
  let along=-dot(d,f.axis);
  return length(d+f.axis*along)-3.2-.055*max(0.,along-35.6);
}

fn column(q:vec3f)->f32{
  return max(length(q.xz-f.booster.xz)-8.,f.booster.y-37.5-q.y);
}

fn billow(s:Surge,dir:vec3f,dist:f32,jitter:f32)->vec4f{
  if(s.haze<=.001){return vec4f(0.);}
  let reach=1.16*s.near+s.swell;
  let eye=f.eye-s.drift;
  let bounds=span(eye,dir,vec3f(reach,.9*reach,reach));
  let plane=landfall(f.eye,dir);
  let last=min(min(dist,plane),bounds.y);
  let sun=f.sun.xyz;
  let facing=saturate(dot(dir,sun));
  let halo=.26*pow(facing,3.)+.6*pow(facing,20.);
  let clock=s.clock;
  let ember=vec3f(f.booster.x,clamp(f.booster.y-43.,5.,select(19.,7.,s.landed)),f.booster.z)-s.drift;
  let power=max(f.throttle,f.firing.z)*select(1.,.09,s.landed);
  let sweep=select(0.,smoothstep(.02,.4,f.throttle),s.landed);
  let decay=s.grain*1.15*s.worn;
  let pace=select(2.1,1.,f.detail>.5);
  let count=select(48,116,f.detail>.5);
  var at=bounds.x+3.*pace*jitter;
  var color=vec4f(0.);
  for(var i=0;i<count;i++){
    if(at>=last || color.a>.985){break;}
    let q=eye+dir*at;
    let body=mass(q,s)-decay;
    let least=pace*(.4+.0026*at)*(.7+.6*jitter);
    if(body<-s.swell){
      at+=max(least,-body-.9*s.swell);
      continue;
    }
    let u=q/s.grain-vec3f(0.,.2*clock,0.);
    let bend=smoothField(u*.43+vec3f(.11,-.07,.09)*clock).xyz-.5;
    let v=u+.85*bend;
    let one=bulge(smoothField(v));
    var d=body+s.grain*(.82*(one-.47)+.72*bend.x);
    if(d<-.42*s.grain){
      at+=max(least,-(.45+.2*jitter)*d);
      continue;
    }
    let w=whirl*v*2.23+.3*bend.zxy;
    let second=smoothField(w);
    let two=bulge(second);
    d+=s.grain*.36*(two-.47);
    let x=whirl*w*2.31+.5*(second.zwx-.5);
    let three=smoothField(x);
    let fine=bulge(three);
    d+=s.grain*.18*(fine-.47);
    let tiny=bulge(smoothField(whirl*x*2.37+.6*(three.zwx-.5)));
    d=min(d+s.grain*.085*(tiny-.47),body+.5*s.grain);
    if(d<=0.){
      at+=max(least,-(.45+.2*jitter)*d);
      continue;
    }
    let stride=least+.3*d;
    let radial=length(q.xz);
    let fan=smoothField(vec3f(q.xz/max(1.,radial)*8.,.045*radial-1.5*clock+.02*q.y)).r;
    let mist=.115*smoothstep(0.,8.,d)*(.25+1.5*fan)*(.6+.8*three.b);
    let steam=.42*smoothstep(0.,.7+.13*s.grain*three.a*three.a,d);
    let world=q+s.drift;
    let above=world.y-grade(world.xz);
    let seat=smoothstep(0.,1.2+.16*s.grain*(.4+1.2*three.a),above);
    let clear=smoothstep(0.,5.,column(world))*seat*mix(1.,smoothstep(-1.5,4.,blast(world)),sweep);
    let taper=select(1.,mix(.42,.135,smoothstep(.15,.53,q.y/s.near))*(.54+.75*fan),s.landed);
    let sigma=mix(mist,steam*(1.-.86*s.worn),s.boil)*s.haze*clear*taper;
    if(sigma>.0004){
      let e=.16*s.grain;
      let near=q+sun*e;
      let front=mass(near,s)-decay+s.grain*(.82*(bulge(smoothField(v+sun*.16))-.47)+.72*bend.x+.36*(bulge(smoothField(w+whirl*sun*.357))-.47));
      let mid=mass(q+sun*1.5*s.grain,s)-decay+s.grain*(.5*(bulge(smoothField(v+sun*1.5))-.47)+.72*bend.x);
      let deep=mass(q+sun*6.*s.grain,s)-decay;
      let slope=clamp((body+s.grain*(.82*(one-.47)+.72*bend.x+.36*(two-.47))-front)/e,-1.,1.);
      let open=(1.-.4*smoothstep(-.1,.8,front/s.grain))*(1.-.46*smoothstep(-.2,1.2,mid/s.grain))*(1.-.44*smoothstep(-.4,2.2,deep/s.grain));
      let crease=smoothstep(.14,.7,.34*one+.33*two+.22*fine+.11*tiny);
      let height=saturate(q.y/(.62*s.near));
      let broad=clamp((body-deep)/(4.5*s.grain),-1.,1.);
      let ambient=.46+.12*height+.15*crease;
      let edge=pow(1.-saturate(d/(.55*s.grain)),2.);
      let direct=open*(.13+.21*slope+.13*broad+.5*halo+.13*edge*saturate(.4+slope));
      let tone=mix(ambient+.1+.2*open,ambient*(.66+.34*crease)+direct,s.boil);
      let tint=mix(vec3f(.9,.965,1.075),vec3f(1.035,1.,.955),saturate(1.8*tone-.78));
      let core=length((q-ember)*vec3f(1.,.86,1.));
      let fire=saturate(power*(1.25*exp(-core*.075)+.2*exp(-core*.03)*(1.-crease)*(1.-smoothstep(4.,28.,q.y))));
      let glare=tint*tone*(1.-.6*fire)+fire*vec3f(1.06,.44,.13);
      let light=min(glare,vec3f(.82))+.19*(1.-exp(-5.2*max(vec3f(0.),glare-.82)));
      let alpha=1.-exp(-sigma*stride);
      color+=(1.-color.a)*alpha*vec4f(light,1.);
    }
    at+=stride;
  }
  if(color.a<.985 && plane<dist){
    let q=eye+dir*plane;
    if(length(q.xz)<2.6*s.near){
      let cover=smoothstep(-4.,9.,mass(q+sun*14.,s))+smoothstep(-6.,14.,mass(q+sun*45.,s))+smoothstep(-8.,18.,mass(q+sun*100.,s));
      color+=(1.-color.a)*vec4f(.004,.007,.013,.44)*min(1.,cover)*s.haze*mix(.3,1.,s.boil)*(1.-.8*s.worn);
    }
  }
  return color;
}

fn pad(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let live=f.sky.x>=0.;
  if(select(f.time<12.35,f.sky.y<60.,live)){
    if(!live && f.time<2.67){return vec4f(0.);}
    return billow(liftoff(),dir,dist,jitter);
  }
  if(f.time<28.16){return vec4f(0.);}
  return billow(arrival(),dir,dist,jitter);
}

fn tailFlow(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let throttle=max(f.firing.z,max(f.firing.x,f.firing.y));
  if(f.time>=13.45 || throttle<.02 || f.engines<1.){return vec4f(0);}
  let up=f.axis;
  let side=f.lateral;
  let front=cross(side,up);
  let offset=f.eye-f.booster;
  let o=vec3f(dot(side,offset),-dot(up,offset)+f.ports[13].y,dot(front,offset));
  let v=vec3f(dot(side,dir),-dot(up,dir),dot(front,dir));
  let full=smoothstep(.0,.64,f.firing.z);
  let opening=1.-smoothstep(3.67,6.6,f.time);
  let mouth=mix(mix(.79,2.27,smoothstep(.04,.19,f.firing.y)),4.23,smoothstep(.012,.18,f.firing.z));
  let bounds=span(o-vec3f(0,10.,0),v,vec3f(10.5,15.,10.5));
  var first=bounds.x;
  var last=min(bounds.y,dist);
  if(v.y>.00001){first=max(first,-o.y/v.y);}
  else if(v.y<-.00001){last=min(last,-o.y/v.y);}
  else if(o.y<0.){return vec4f(0);}
  if(last<=first){return vec4f(0);}
  let samples=select(14,44,f.detail>.5);
  let ds=(last-first)/f32(samples);
  var color=vec4f(0.);
  for(var i=0;i<samples;i++){
    let q=o+v*(first+(f32(i)+jitter)*ds);
    let h=q.y;
    if(h<=0. || h>=21.){continue;}
    let radial=length(q.xz);
    let shell=radial-mouth-.096*h;
    if(abs(shell)>1.23+.23*h){continue;}
    let wide=.31+.098*h;
    let theta=atan2(q.x,q.z+.0001);
    let streak=cos(theta*select(10.,20.,full>.2)+3.14159);
    let spout=field(vec3f(1.76*q.xz,.39*h-3.45*flowClock()));
    let flow=vec3f(q.xz,h*.56-flowClock()*8.55);
    let eddy=field(flow*.70+spout.gra);
    let swirl=flow*(.82+1.05/(1.+.45*h))+1.8*(eddy.brg-.5);
    let whorl=turbulence(swirl);
    let ripple=field(swirl*3.76);
    let strip=1.-smoothstep(.02,wide*(1.2+.49*whorl),abs(shell-.42+.18*streak+.73*(.5-eddy.g)*wide));
    let fall=smoothstep(.015,.52,h)*(1.-smoothstep(3.,19.,h));
    let source=mix(smoothstep(.0,.79,streak+.13),1.,smoothstep(.06,2.45,h));
    let density=strip*fall*source*max(0.,3.1*(whorl-.435)+.45*(ripple.x-.52)+.39*(spout.x-.51));
    let columnPower=select(throttle, mix(f.wake[1].y,f.wake[13].y,full),scoped());
    let alpha=density*(.12+.41*opening)*sqrt(max(0.,columnPower));
    let shade=.58+.21*(spout.y-.5)+.79*(whorl-field(swirl+f.sun.xyz*.39).r);
    let warm=(.09+.44*opening)*exp(-h*.28);
    color+=(1.-color.a)*scatter(q,alpha,shade,warm,ds);
  }
  return color;
}

fn interstage(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let t=f.time;
  let stageAge=t-f.events.z-.12;
  if(f.events.z<0. || f.second<=0. || stageAge>.86){return vec4f(0.);}
  let up=f.nose;
  let side=normalize(cross(up,vec3f(0,0,1)));
  let p=f.eye-(f.booster+f.axis*34.5);
  let radius=11.65+max(0.0,stageAge)*40.45;
  let h=12.8+max(0.0,stageAge)*12.0;
  let test=span(vec3f(dot(p,side),dot(p,up),p.z),vec3f(dot(dir,side),dot(dir,up),dir.z),vec3f(radius,h,radius));
  let limit=min(dist,test.y);
  if(test.x>=limit){return vec4f(0.0);}
  let samples=select(22,55,f.detail>0.5);
  let ds=(limit-test.x)/f32(samples);
  var color=vec4f(0);
  for(var i=0;i<samples;i++){
    let q=p+dir*(test.x+(f32(i)+jitter)*ds);
    let z=dot(q,up);
    let rr=q-up*z;
    let d=length(rr);
    if(d<4.24){continue;}
    let age=max(0.0,stageAge);
    let radial=rr/max(1.0,d);
    let plume=field(vec3f(radial.x*7.41,radial.z*7.41,age*1.94));
    let pulse=field(vec3f(radial.x*2.7,radial.z*2.7,age*2.23+6.2));
    let spout=field(vec3f(radial.x*13.2,radial.z*13.2,.57*age)).x;
    let speed=1.0+.81*(pulse.x-.5)+.39*(plume.x-.5)+.13*(spout-.5);
    let distance=4.5+age*39.7*speed;
    let skew=age*(6.84*(pulse.z-.5)+2.67*(plume.w-.5));
    let cloud=vec2f((d-distance)/(.57+age*3.7),(z+1.12*age+skew)/(1.03+age*1.63));
    let wake=1.-smoothstep(.11,1.01,length(cloud));
    let aperture=atan2(dot(rr,cross(side,up)),dot(rr,side))*8.5;
    let channels=pow(.5-.5*cos(2.*aperture),1.32);
    let sweep=clamp(1.-abs(z+skew+1.33*age)/(1.36+age*5.78),0.,1.);
    let spokes=sweep*(1.-smoothstep(3.5,distance+1.35,d))*(.035+1.03*channels)*(.09+1.05*spout);
    let burst=smoothstep(-.089,.094,stageAge)*(1.-smoothstep(.18,.86,age));
    let tongues=clamp(.31+2.31*(plume.x-.41)+1.25*(pulse.w-.57)+.68*(spout-.5),0.0,1.48);
    let vent=smoothstep(.0,.28,f.second)*(1.-smoothstep(.18,.66,age));
    let skirt=1.-smoothstep(0.1,1.0,length(vec2f((d-5.26)/2.58,(z+1.01)/2.2)));
    let bolt=length(vec2f((d-4.61)/(.96+1.09*plume.y),(z+.09+.68*spout)/(1.16+.62*plume.w)));
    let tongue=field(vec3f(radial.x*5.88,radial.z*5.88,z*.71+2.84*t)).z;
    let roots=.09+.41*channels+.62*pulse.z+.76*tongue;
    let core=(1.-smoothstep(.18,1.25,bolt))*roots*sqrt(f.second)*(1.-smoothstep(.5,.84,age));
    let charge=1.-smoothstep(.12,1.01,length(vec2f((d-5.22-14.7*age)/(.64+3.2*age),(z+skew)/1.03)));
    let filament=charge*burst*smoothstep(.22,.67,plume.g);
    let breakup=smoothstep(.17,.84,age);
    let a=((wake*.21*tongues+spokes*.33)*burst+skirt*vent*(.41+.93*plume.b)+core*2.04+filament*.49);
    var coord=vec3f(rr.x,z,rr.z)/(.87+age*1.73)-radial*age*3.8+vec3f(0,1.79*t,0);
    coord+=(field(coord*.55).wxy-.5)*(1.48+.91*breakup);
    let light=.34+.21*burst+.45*core;
    let tint=3.82*core+(.29+2.14*tongues+spokes)*burst*exp(-1.42*age);
    if(a<.006){continue;}
    let fog=turbulence(coord);
    let density=max(0.0,a*(2.12*fog-.662)-.041);
    let depression=field(coord+f.sun.xyz*.5).r-fog;
    let shade=.24+light+.34*dot(f.sun.xyz,normalize(rr))-1.42*depression-.12*density;
    var lit=scatter(q,density*1.08,shade,tint,ds);
    if(tint>.01){
      let incandescence=smoothstep(.16,.89,density)*clamp(tint,0.,1.);
      let rich=mix(vec3f(1.07,.497,.208),vec3f(1.35,1.11,.917),incandescence);
      lit=vec4f(mix(lit.rgb,rich*lit.a,.87*smoothstep(.022,.75,tint)),lit.a);
    }
    color+=(1.-color.a)*lit;
    if(color.a>.993){break;}
  }
  return color;
}

fn releaseSite(index:u32,scale:f32)->vec2f{
  return (f.ports[index].xz+bell(vec3f(0.),index).xz)*scale;
}

fn shutdownVapor(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let stop=f.events.w>0.;
  let nominal=f.sky.w==4.;
  let age=select(f.sky.z-387.14,(f.time-f.events.w)*1.42,stop);
  if((nominal && !stop) || age<0. || age>2.14){return vec4f(0.);}
  let base=select(3u,1u,stop);
  let heat=f.thermal[base];
  let release=(1.-smoothstep(.18,.61,heat.x))*smoothstep(0.,.047,age)*(1.-smoothstep(.31,2.14,age));
  let source=release*smoothstep(.055,.488,heat.z);
  if(source<.001){return vec4f(0.);}
  let axis=f.axis;
  let basis=mat3x3f(f.lateral,axis,cross(f.lateral,axis));
  let wind=vec3f(-1.22,0.,-2.18)*age*age;
  let inv=transpose(basis);
  let pos=inv*(f.eye-f.booster-wind)-vec3f(0.,f.ports[base].y,0.);
  let d=inv*dir;
  let reach=1.-exp(-2.1*age);
  let size=1.4+4.25*reach+1.36*age;
  let rise=.49*age*age;
  let along=9.5*reach-rise;
  let origin=vec3f(0.,-along,0.);
  let volume=vec3f(size+3.,size*1.46+1.,size+3.);
  let bound=span(pos-origin,d,volume);
  var start=bound.x;
  var end=min(dist,bound.y);
  if(d.y>.00001){end=min(end,(-.025-pos.y)/d.y);}
  if(d.y< -.00001){start=max(start,(-.025-pos.y)/d.y);}
  if(end<=start){return vec4f(0.);}
  let len=select(14,27,f.detail>.5);
  let ds=(end-start)/f32(len);
  let jetScale=1.+reach*select(1.36,1.82,stop);
  let one=releaseSite(select(3u,1u,stop),jetScale);
  let two=releaseSite(select(7u,2u,stop),jetScale);
  let three=releaseSite(select(10u,0u,stop),jetScale);
  let centerX=vec3f(one.x,two.x,three.x);
  let centerZ=vec3f(one.y,two.y,three.y);
  let centerY=along*vec3f(.72,.94,1.16);
  let sizeInv=1./(.45+reach*vec3f(2.64,3.25,1.67)+.98*age);
  let enabled=vec3f(1.,1.,select(1.,0.,stop && !nominal));
  let scale=1./(.59+1.32*age);
  let cooling=1.-smoothstep(.07,.55,age);
  let sun=inv*f.sun.xyz;
  var color=vec4f(0.);
  for(var i=0;i<len;i++){
    let q=pos+d*(start+(f32(i)+jitter)*ds);
    if(q.y>-.025){continue;}
    let flow=whirl*((q-origin)*scale)+vec3f(0.,age*1.26,1.8);
    let curl=smoothField(flow*.81);
    let skew=flow*1.38+2.16*(curl.zxy-.5);
    let eddy=field(skew);
    let twist=(curl.yw-.5)*(.31+size*.48)+(eddy.xz-.5)*(.11+size*.19);
    let x=q.x+twist.x-centerX;
    let y=(q.y+.3*twist.x+centerY)/1.89;
    let z=q.z+twist.y-centerZ;
    let mass=1.-smoothstep(vec3f(0.),vec3f(1.34),(x*x+y*y+z*z)*sizeInv*sizeInv);
    let weight=enabled*mass*(.61+.82*curl.xyz);
    let cloud=max(weight.x,max(weight.y,weight.z));
    if(cloud<.001){continue;}
    let fray=field(2.77*skew+1.73*eddy.yzw);
    let lace=field(5.6*skew+1.3*fray.rgb);
    let density=max(.0,cloud*(1.7*curl.z+1.29*eddy.w+.92*fray.y+.38*lace.x-1.67));
    let gray=.77+.24*eddy.y+.49*(curl.x-smoothField(flow*.81+.53*sun).x);
    let warm=.26*cooling*heat.y;
    let edge=(1.-smoothstep(.66,1.,length((q-origin)/volume)))*smoothstep(.02,.48,-q.y);
    let sigma=source*density*edge*.61/(1.+age*3.7);
    color+=(1.-color.a)*scatter(q,sigma,gray,warm,ds);
    if(color.a>.99){break;}
  }
  return color;
}

fn restart(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let age=f.sky.z-367.6;
  let on=max(f.wake[1].x,f.wake[3].x);
  if(age<=0. || age>=2.07 || on<=.001){return vec4f(0.);}
  let power=smoothstep(.01,.38,on)*smoothstep(0.,.19,age)*(1.-smoothstep(.25,2.07,age));
  let down=-f.axis;
  let basis=mat3x3f(f.lateral,cross(f.lateral,down),down);
  let o=(f.eye-f.booster)*basis-vec3f(.0,.0,35.69);
  let d=dir*basis;
  let plunge=1.-exp(-1.35*age);
  let spread=1.31+2.54*plunge+1.22*age;
  let depth=1.8+10.5*plunge+4.4*age;
  let width=spread+3.9*plunge+2.2;
  let site=vec3f(-1.28,.57,depth*.91)*vec3f(age*age,age*age,1.);
  let bound=span(o-site,d,vec3f(width,width,depth*1.29));
  let far=min(dist,bound.y);
  if(far<=bound.x){return vec4f(0.);}
  let n=select(9,19,f.detail>.5);
  let ds=(far-bound.x)/f32(n);
  var sum=vec4f(0.);
  for(var i=0;i<n;i++){
    let q=o+(bound.x+(f32(i)+jitter)*ds)*d;
    if(q.z<=0.){continue;}
    let p=(q.xy-site.xy)*.93;
    let along=q.z/depth;
    let branch=p/max(.05,length(p));
    let eddy=field(vec3f(branch*3.2,along*1.7-age*2.21));
    let fold=vec3f(p/spread,along*2.76-age*3.7);
    let swirl=smoothField(fold*1.41+.81*eddy.yzw);
    let noise=field(fold*3.87+1.72*swirl.zxy);
    let widthZ=spread*(.45+.63*swirl.x);
    let front=.22+.66*eddy.g+.28*(swirl.y-.5);
    let jacket=2.17+plunge*2.14+3.61*along*(eddy.z-.28);
    let r=(length(p+.94*swirl.yz-.47)-jacket)/widthZ;
    let bay=vec2f(r,(along-front)/(.17+.34*eddy.z));
    let ragged=.69*swirl.w+.52*noise.y-.47+.16*eddy.w;
    let shape=1.-smoothstep(.08,1.48,dot(bay,bay)-ragged);
    let opening=smoothstep(.11,2.56,q.z)*smoothstep(1.53,3.1,length(p));
    let mass=shape*opening*smoothstep(.06,.53,ragged)*power*ds*.151;
    let temperature=smoothstep(.15,.87,swirl.r+.3*noise.w)*(1.-smoothstep(.2,1.4,along));
    let hue=mix(vec3f(.46,.405,.415),vec3f(1.03,.642,.405),temperature)+noise.r*.14;
    sum+=(1.-sum.a)*vec4f(hue,1.)*(1.-exp(-mass));
  }
  return sum;
}

fn transients(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  if(scoped() && f.sky.z>385.){return shutdownVapor(dir,dist,jitter);}
  if(scoped() && f.sky.z>360. && f.events.y<=0.){return restart(dir,dist,jitter);}
  let stepDown=f.events.y>0.0;
  let stop=f.events.w>0.0 && f.events.w>f.events.y;
  let start=select(select(f.events.x,f.events.y,stepDown),f.events.w,stop);
  let age=f.time-start;
  if(start<0.0 || age<0.0 || age>1.32 || (stop && !stepDown)){return vec4f(0);}
  let tail=select(1.04,0.47,stop);
  let daylight=select(0.26,0.0,stepDown && !stop);
  let lifetime=select(1.13,0.73,stepDown);
  let speed=select(10.37,13.9,stepDown);
  let ring=select(2.0,2.5,stepDown)+speed*age;
  let spread=select(1.72+age*4.6,1.32+age*4.28,stepDown);
  let rise=select(3.1,4.1,stepDown)*age-2.47;
  let size=vec3f(ring+spread*1.4,spread*2.2,ring+spread*1.4);
  let p=f.eye-(f.booster+f.ports[0].y*f.axis);
  let east=f.lateral;
  let south=cross(east,f.axis);
  let a=vec3f(dot(p,east),dot(p,f.axis),dot(p,south));
  let b=vec3f(dot(dir,east),dot(dir,f.axis),dot(dir,south));
  let segment=span(a-vec3f(0,rise,0),b,size);
  let last=min(segment.y,dist);
  if(segment.x>=last || age>=lifetime){return vec4f(0);}
  let steps=select(14,49,f.detail>0.5);
  let ds=(last-segment.x)/f32(steps);
  let fade=(1.0-smoothstep(lifetime*0.26,lifetime,age))*tail;
  var color=vec4f(0);
  for(var i=0;i<steps;i++){
    let q=a+b*(segment.x+(f32(i)+jitter)*ds);
    if(q.y>=-.03){continue;}
    let r=length(q.xz);
    let radial=q.xz/max(0.01,r);
    let tongues=field(vec3f(radial*5.5,3.0*age)).g;
    let streak=field(vec3f(radial*1.93,age*1.36+0.7)).b;
    let port=mix(0.69,1.54,tongues);
    let reach=mix(port,0.30+0.54*port+0.69*streak,select(0.0,1.0,stepDown))*ring;
    let arc=min(-.72,rise+(tongues-0.5)*ring*0.9+select(0.0,ring*(streak*1.66-1.24),stepDown));
    let curl=vec2f((r-reach)/spread,(q.y-arc)/(spread*1.36));
    let cover=1.0-smoothstep(0.12,1.19,length(curl));
    if(cover<0.003){continue;}
    let flow=q/(0.54+age*1.77)-vec3f(radial.x,1.2,radial.y)*age*6.0;
    let value=turbulence(flow+field(flow*0.48).xyz*2.3);
    let structure=clamp(3.1*(value-0.37),0.0,1.0);
    let patches=select(.26+1.24*smoothstep(.23,.68,streak),0.04+1.54*smoothstep(0.30,0.72,tongues),stepDown);
    let density=fade*max(0.0,cover*structure*patches-select(0.047,0.145,stepDown));
    let hot=smoothstep(0.21,0.82,structure)*fade;
    let amber=mix(vec3f(0.85,0.315,0.054),vec3f(1.29,1.015,0.69),hot);
    let vapor=vec3f(0.54,0.567,0.61)+vec3f(daylight+0.32*value);
    let glow=select(0.24,0.39,stepDown)*smoothstep(0.12,0.72,structure);
    let absorption=1.0-exp(-density*ds*select(0.57,0.96,stepDown));
    color+=(1.0-color.a)*absorption*vec4f(mix(vapor,amber,glow),1.0);
  }
  return color;
}

fn bleed(origin:vec3f,axis:vec3f,tangent:vec3f,age:f32,duration:f32,speed:f32,
         dir:vec3f,dist:f32,jitter:f32)->vec4f {
  let front=age*speed;
  let tail=max(0.,age-duration)*speed;
  let brisk=duration<.5;
  let fade=1.-smoothstep(duration*select(1.,.55,brisk),duration+select(.19,.12,brisk),age);
  let local=f.eye-origin;
  let normal=cross(tangent,axis);
  let eye=vec3f(dot(local,axis),dot(local,tangent),dot(local,normal));
  let rayDir=vec3f(dot(dir,axis),dot(dir,tangent),dot(dir,normal));
  let spanLength=front-tail;
  let width=.32+select(.3,.38,duration>.5)*front;
  let section=span(eye-vec3f(.5*(front+tail),0,0),rayDir,vec3f(.72*spanLength+.5,width,width));
  let end=min(dist,section.y);
  if(end<=section.x || fade<=.0){return vec4f(0);}
  let n=select(12,28,f.detail>.5);
  let ds=(end-section.x)/f32(n);
  var color=vec4f(0.);
  for(var i=0;i<n;i++){
    let q=eye+rayDir*(section.x+(f32(i)+jitter)*ds);
    if(q.x<=0.){continue;}
    let expansion=select(.1+q.x*.19,.14+q.x*.263,duration>.5);
    let p=vec3f(q.x-front,q.yz)/(.19+.24*expansion);
    let band=field(p*.41+origin*.024);
    let stream=turbulence(p+(band.yzx-.5)*1.3);
    let bend=vec2f(.06,-.051)*q.x+(.58*band.rg-.29)*expansion;
    let level=length(q.yz+bend)/expansion;
    let billow=1.-smoothstep(.21,1.27,level+.63*(.5-stream));
    let force=smoothstep(tail-.55,tail+.09,q.x)*(1.-smoothstep(front-.15*width,front+.51*width,q.x));
    let alpha=force*fade*billow*(.75+2.36*stream)*exp(-select(.23,.242,duration>.5)*q.x);
    let light=vec3f(.81,.895,.986)*(.78+.57*stream+.27*exp(-q.x));
    let a=1.-exp(-ds*alpha*select(1.42,.74,brisk));
    color+=(1.-color.a)*vec4f(light*a,a);
  }
  return color;
}

fn attitude(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let elapsed=flowClock()-f.control.x;
  var gas=vec4f(0.);
  let duration=f.outlet.w;
  if(elapsed>=0. && elapsed<duration+.12 && abs(f.control.y)>.5){
    let basis=mat3x3f(f.lateral,f.axis,cross(f.lateral,f.axis));
    let axis=basis*f.discharge.xyz;
    let tangent=normalize(f.axis-axis*dot(axis,f.axis));
    let port=f.booster+basis*f.outlet.xyz;
    let speed=mix(77.,104.,smoothstep(.065,.14,duration));
    gas=bleed(port,axis,tangent,elapsed,duration,speed,dir,dist,jitter);
  }
  let trim=f.time-13.55;
  if(trim>0. && trim<1.0 && f.second==0.){
    let rear=cross(f.lateral,f.axis);
    let axis=f.lateral*.83-rear*.558;
    let vent=f.booster+f.axis*30.41+axis*4.51;
    gas+=(1.-gas.a)*bleed(vent,axis,f.axis,trim,.81,12.,dir,dist,jitter);
  }
  return gas;
}

fn plumeDepth(d:vec3f)->f32{
  let center=f.booster-35.6*f.axis-f.eye;
  let pitch=dot(f.axis,d);
  let along=clamp((dot(f.axis,center)-pitch*dot(d,center))/max(.002,1.-pitch*pitch),0.,123.);
  return max(0.,dot(center,d)-along*pitch);
}

fn cloudBed(rayDir:vec3f, limit:f32, jitter:f32, foreground:ptr<function,vec4f>)->vec4f{
  let height=eyeHeight();
  let range=distance(f.booster,f.eye);
  let distant=smoothstep(1400.,2700.,range);
  let tele=distant*(1.-smoothstep(.056,.103,f.lens))*smoothstep(.13,.47,rayDir.y);
  let coast=height<300. && f.sky.y>=86.5;
  let scattered=select(0.,distant*smoothstep(.074,.235,rayDir.y),coast);
  if((height<300. && max(tele,scattered)<=0.) || height>29400.){return vec4f(0.);}
  let boundary=plumeDepth(rayDir);
  let layerBlend=max(smoothstep(300.,1650.,height),.71*scattered);
  var highFront=vec4f(0.);
  let sun=normalize(f.sun.xyz);
  let uy=select(rayDir.y,select(-.0001,.0001,rayDir.y>=0.),abs(rayDir.y)<.0001);
  let wind=f.sky.z*vec2f(6.45,-2.11);
  let horizontal=mapOrigin()*1000.-wind;
  let toward=saturate(dot(rayDir,sun));
  let shine=.48*pow(toward,10.)+.31*pow(toward,92.);
  let haze=smoothstep(-.014,.138,abs(rayDir.y));
  var veil=vec4f(0.);
  let thin=mix(vec3f(.768,.845,.94),vec3f(1.,.947,.85),shine);
  let through=max(tele,layerBlend)*(1.-smoothstep(15300.,28800.,height));
  let shift=max(tele,scattered)*max(0.,f.sky.x+48.-f.booster.y)/uy;
  let reach=limit+shift*smoothstep(range-62.,range-44.,limit);
  for(var i=0;i<3;i++){
    let k=f32(i);
    let ice=(8790.+1230.*k-height)/uy;
    if(ice<0. || ice>=min(51200.,reach+150.)){continue;}
    let q=(horizontal+rayDir.xz*ice-wind*(.84+k*.15))*.00034;
    let uv=vec3f(.53*q.x+.22*q.y,1.1*q.y-.32*q.x,1.58+k*.38);
    let warp=smoothField(uv*.32);
    if(warp.x<.281){continue;}
    let shear=smoothField(uv+warp.xyz*1.93);
    let fiber=field(uv*vec3f(2.15,4.54,1.)-2.73*shear.yzw);
    let film=smoothstep(.497,.783,.37*warp.x+.39*shear.g+.24*fiber.b);
    let scatter=smoothstep(90.,760.,ice)*(1.-smoothstep(19000.,51200.,ice));
    let soft=smoothstep(-150.,150.,reach-ice);
    let alpha=through*film*scatter*(.063+.049*fiber.g+.057*tele)*smoothstep(.28,.48,warp.x)*soft;
    let wisps=(1.-veil.a)*vec4f(thin,1.)*alpha;
    highFront+=wisps*smoothstep(-115.,115.,boundary+shift-ice);
    veil+=wisps;
  }
  let base=select(1310.,1860.,coast);
  let thickness=select(2800.,144.,coast);
  let bounds=(vec2f(base,base+thickness)-height)/uy;
  let entry=max(0.,min(bounds.x,bounds.y));
  let exit=min(min(24000.,reach),max(bounds.x,bounds.y));
  *foreground=highFront;
  if(entry>=exit || height>19600. || layerBlend<=0.){return veil;}
  var lowFront=vec4f(0.);
  let portion=1.-smoothstep(7900.,19600.,height);
  let fine=select(13,24,height>900. && height<6700.);
  let steps=select(10,select(fine,16,coast),f.detail>.5);
  let ds=min(24000.,thickness/abs(uy))/f32(steps);
  let frequency=select(vec3f(.00106,.00142,.00106),vec3f(.0092),coast);
  let dirLight=sun*frequency*select(1.,.16,coast);
  let density=select(.00104,.029*uy,coast);
  let threshold=select(.455,.535,coast);
  let bottom=vec3f(.351,.422,.544);
  let rim=vec3f(1.,.948,.869);
  var sum=vec4f(0.);
  for(var i=0;i<steps;i++){
    let d=entry+(f32(i)+mix(.5,jitter,.20))*ds;
    if(d>=exit){break;}
    let y=height+d*rayDir.y;
    let uv=horizontal+d*rayDir.xz;
    let q=vec3f(uv.x,y,uv.y)*frequency+vec3f(18.78,6.4,13.67);
    let strat=smoothField(q*vec3f(.31,.09,.31));
    let z=(y-base)/thickness;
    let profile=smoothstep(0.,.13,z)*(1.-smoothstep(.43+.28*strat.y,1.,z));
    let coverage=.60*strat.z+.4*strat.x;
    if(profile*.68+coverage*.45<.48){continue;}
    let swell=smoothField(q);
    let loc=q*2.24+1.52*swell.xyz;
    let lumps=smoothField(loc);
    let mass=.52*swell.y+.25*lumps.r+.40*coverage-.18;
    if(mass*profile<.359){continue;}
    let curl=field(whirl*(loc*2.24)+lumps.yzw);
    let shred=field(loc*6.17+2.03*curl.bag);
    let foam=mass+select(1.,1.38,coast)*(.134*(curl.r-.54)+.083*(shred.z-.57));
    let body=smoothstep(threshold,.701,foam*profile);
    let far=1.-smoothstep(9400.,23990.,d);
    let alpha=1.-exp(-density*ds*body*far*portion);
    let along=smoothField(q+440.*dirLight).y;
    let high=field(loc+240.*dirLight).r;
    let shade=saturate(.53+.69*z+.58*(swell.y-along)+.31*(lumps.r-high)-.13*body-.135*along);
    let color=mix(bottom,rim,shade)+rim*shine*(.68-.5*body);
    let light=mix(color,vec3f(.78,.825,.909),.53*smoothstep(5100.,21000.,d));
    let scatter=(1.-sum.a)*vec4f(light,1.)*alpha;
    let band=min(54.,ds*.48);
    lowFront+=scatter*(1.-smoothstep(boundary-band,boundary+band,d-shift));
    sum+=scatter;
    if(sum.a>.99){break;}
  }
  let scale=layerBlend*(.35+.65*haze+.26*(1.-haze)*smoothstep(410.,1310.,height));
  let layer=sum*scale;
  lowFront*=scale;
  *foreground=select(lowFront+(1.-layer.a)*highFront,highFront+(1.-veil.a)*lowFront,height>8790.);
  return select(layer+(1.-layer.a)*veil,veil+(1.-veil.a)*layer,height>8790.);
}

fn cloudLayer(dir:vec3f, depth:f32, jitter:f32)->vec4f{
  if(f.time<22.76 || f.time>25.06 || abs(dir.y)<.002){return vec4f(0);}
  let plane=(vec2f(395.,465.)-f.eye.y)/dir.y;
  let start=max(.01,min(plane.x,plane.y));
  let stop=min(depth,min(730.,max(plane.x,plane.y)));
  if(stop<=start){return vec4f(0);}
  let n=select(16,42,f.detail>.5);
  let ds=(stop-start)/f32(n);
  let t=f.time-22.76;
  let cover=smoothstep(.0,.74,t)*(1.-smoothstep(1.61,2.29,t));
  let wind=vec3f(4.3*t,0.,1.08*t);
  let sun=f.sun.xyz;
  let rim=pow(saturate(dot(dir,sun)),6.);
  var fog=vec4f(0.);
  let base=vec3f(0,425,0);
  for(var k=0;k<n;k++){
    let pos=f.eye+(start+(f32(k)+jitter)*ds)*dir-base-wind;
    let q=pos*vec3f(.024,.041,.031);
    let warp=field(q*.74);
    let flow=q+1.85*warp.gba;
    let cell=field(flow);
    let depthFall=abs(pos.y-8.*(warp.g-.5))/31.;
    let puff=.51*warp.r+.49*cell.g;
    let root=puff-.13*depthFall-.22*depthFall*depthFall;
    if(root<.23){continue;}
    let drift=field(flow*2.82+cell.yzw);
    let oct=field(flow*6.7+drift.yzw);
    let density=smoothstep(.322,.63,root+.22*(drift.b-.5)+.1*(oct.r-.5));
    let front=field(flow+sun*.26).g;
    let shade=field(flow*2.82+cell.yzw+sun*.47).b;
    let light=saturate(.63+.008*pos.y+.73*(cell.g-front)+.39*(drift.b-shade)-.15*density);
    let color=mix(vec3f(.25,.354,.50),vec3f(1.,.965,.894),light)+vec3f(1.,.813,.705)*.24*rim;
    let opacity=1.-exp(-density*cover*.114*ds);
    fog+=(1.-fog.a)*opacity*vec4f(color,1.);
    if(fog.a>.985){break;}
  }
  return fog;
}

struct Vapor {
  @location(0) foreground:vec4f,
  @location(1) background:vec4f,
}
@fragment
fn vapor(in:Screen)->Vapor {
  let dir=ray(in.uv);
  let d=vehicleDepth(dir,in.uv);
  let jitter=0.18+0.64*hash(in.position.xy);
  let land=pad(dir,d,jitter);
  let exhaust=tailFlow(dir,d,jitter);
  let jets=attitude(dir,d,jitter);
  let vaporCloud=interstage(dir,d,jitter)+exhaust+transients(dir,d,jitter);
  var cloud=vec4f(0.);
  var background=vec4f(0.);
  if(f.sky.x>=0.){
    let all=cloudBed(dir,d,jitter,&cloud);
    background=max(vec4f(0.),all-cloud)/max(.0001,1.-cloud.a);
  }else{
    cloud=cloudLayer(dir,d,jitter);
  }
  let ice=cloud+(1.-cloud.a)*(jets+(1.-jets.a)*vaporCloud);
  let smoke=select(land+(1.-land.a)*ice,ice+(1.-ice.a)*land,f.eye.y>f.booster.y || f.time>12.8);
  return Vapor(smoke,background);
}
`;
