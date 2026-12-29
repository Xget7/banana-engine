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

fn yard(q:vec3f,age:f32,g:f32,returning:bool)->vec3f{
  let wind=vec3f(-0.46,0.0,-0.89);
  let t=max(0.0,age);
  let k=select(1.0,0.67,returning);
  let radius=max(4.0,99.0*g*k);
  let shift=wind*t*select(4.3,2.15,returning);
  let liftRatio=select(2.46-1.05*smoothstep(3.84,7.08,f.time),1.41,returning);
  let p=(q-shift)*vec3f(1.0,liftRatio,1.0)/radius;
  let a=dot(p,wind);
  let b=dot(p,vec3f(wind.z,0.0,-wind.x));
  let surge=select(smoothstep(2.5,4.16,f.time),smoothstep(32.62,34.45,f.time),returning);
  let thick=0.27+0.24*g+0.22*surge;
  let lobe=max(0.0,1.0-length(vec3f(b*1.27,(p.y-0.16)/thick,a*0.78)));
  let head=1.0-length(vec3f((b-0.23)*1.68,(p.y-0.51)/0.58,(a-0.59)*1.30));
  let tail=1.0-length(vec3f((b+0.19)*1.51,(p.y-0.28)/0.46,(a+0.82)*1.88));
  let side=1.0-length(vec3f((b-0.89)*1.81,(p.y-0.2)/0.37,(a+0.05)*1.95));
  let curl=1.0-length(vec3f((b+0.8)*1.42,(p.y-0.28)/0.47,(a-0.25)*1.64));
  let plume=1.0-length(vec3f(p.x,0.84*(p.y-0.33),p.z))*1.53;
  let body=max(max(head,tail),max(max(side,curl),max(lobe-0.025,plume-0.6)));
  let low=1.0-length(vec3f(q.x,q.y*1.16-1.2,q.z))/max(1.0,18.0*g);
  let push=select(smoothstep(2.59,5.67,f.time),smoothstep(33.0,37.16,f.time),returning);
  let fan=vec3f(abs(b)-0.44-push*0.32,p.y-0.07-push*0.48,a-0.32*push);
  let swell=0.99-length(fan*vec3f(1.60,2.10,1.39));
  let wave=0.93-length(vec3f(abs(p.x)-0.42-0.48*push,p.y-0.26-0.19*push,p.z+0.2)*vec3f(1.94,1.89,1.75));
  let lift=mix(0.58,1.0,surge);
  let ground=max(max(swell,wave)*surge,body*lift);
  let shape=max(ground,low*(1.0-smoothstep(1.5,5.1,t)))*smoothstep(0.,.36,t);
  if(shape < 0.018 || q.y < -0.6){return vec3f(0.0);}
  let drift=vec3f(-0.37,0.71,-0.73)*t;
  let liftFlow=vec3f(p.x,g*(p.y+0.6),p.z)*min(surge*t,2.5);
  let warp=(q-shift*0.65)/(3.6+12.35*g)-drift*0.2;
  let eddy=(field(warp).xyz-0.5)*1.95;
  let u=warp*2.1+eddy-drift*0.19-0.75*liftFlow;
  let fog=turbulence(u);
  let detail=field(u*17.4).r;
  let erosion=abs(0.56-fog)*0.4+0.125*detail;
  let density=max(0.0,shape*0.98+1.24*(fog-0.47)-erosion-0.078);
  if (density<0.001){return vec3f(0.0);}
  let shadow=field(u+f.sun.xyz*0.68).r*0.57+field(u*2.12+f.sun.xyz*0.67).g*0.43;
  let top=smoothstep(0.03,0.81,p.y);
  let facing=dot(normalize(p-vec3f(0.0,0.25,0.0)+0.01),f.sun.xyz);
  let soft=field(u*0.6+f.sun.xyz*1.66).z;
  let local=field(u+f.sun.xyz*0.19).r*0.51+field(u*2.12+f.sun.xyz*0.41).g*0.26+field(u*4.36+f.sun.xyz*0.52).b*0.23;
  let sunlight=0.38+0.37*top+0.23*facing;
  let twilight=clamp(sunlight+0.82*(fog-shadow)+1.8*(fog-local)+0.49*(fog-soft)-0.58*density+0.12*(detail-0.5),0.0,1.0);
  let ignition=mix(0.08,1.0,smoothstep(2.48,3.2,f.time));
  let flash=select(ignition*(1.0-smoothstep(3.4,6.45,t)),min(0.45,0.63*f.throttle),returning);
  let hot=flash*1.23*exp(-length(q-vec3f(0.0,3.5,0.0))*0.063)+0.021*(1.0-top);
  return vec3f(density*mix(0.52,0.096,smoothstep(5.5,12.0,t)),mix(twilight,.96,select(.12,.22,returning)),hot*select(1.,.26,returning));
}

fn pad(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  if(f.time>=12.35 && f.time<24.37){return vec4f(0.0);}
  let landing=f.time>=28.16;
  let t=select(f.time-2.67,f.time-32.55,landing);
  if(t<=0.0 || t>16.0 || (landing && abs(f.booster.x)>13.0)){return vec4f(0.0);}
  let g=select(1.-exp(-t*.54),1.0-exp(-t*0.57),landing);
  let scale=select(1.0,0.79,landing);
  let drift=vec3f(-0.46,0.0,-0.89)*t*select(4.3,2.15,landing);
  let size=vec3f(181.0,94.0,181.0)*g*scale+vec3f(5.0);
  let interval=span(f.eye-drift-vec3f(0.0,18.0*g,0.0),dir,size);
  let first=interval.x;
  let end=min(interval.y,dist);
  if(end<=first){return vec4f(0.0);}
  let n=select(34,105,f.detail>0.5);
  let ds=(end-first)/f32(n);
  var color=vec4f(0.0);
  let fade=select(1.0-smoothstep(8.2,15.2,t),1.0-smoothstep(11.6,18.3,t),landing);
  for(var i=0;i<n;i++){
    let q=f.eye+dir*(first+(f32(i)+jitter)*ds);
    let fog=yard(q,t,g,landing);
    if(fog.x>0.0001){
      color+=(1.0-color.a)*scatter(q,fog.x*fade,fog.y,fog.z,ds);
      if(color.a>0.992){break;}
    }
  }
  return color;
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
    let spout=field(vec3f(1.76*q.xz,.39*h-3.45*f.time));
    let flow=vec3f(q.xz,h*.56-f.time*8.55);
    let eddy=field(flow*.70+spout.gra);
    let swirl=flow*(.82+1.05/(1.+.45*h))+1.8*(eddy.brg-.5);
    let whorl=turbulence(swirl);
    let ripple=field(swirl*3.76);
    let strip=1.-smoothstep(.02,wide*(1.2+.49*whorl),abs(shell-.42+.18*streak+.73*(.5-eddy.g)*wide));
    let fall=smoothstep(.015,.52,h)*(1.-smoothstep(3.,19.,h));
    let source=mix(smoothstep(.0,.79,streak+.13),1.,smoothstep(.06,2.45,h));
    let density=strip*fall*source*max(0.,3.1*(whorl-.435)+.45*(ripple.x-.52)+.39*(spout.x-.51));
    let alpha=density*(.12+.41*opening)*sqrt(throttle);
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

fn transients(dir:vec3f,dist:f32,jitter:f32)->vec4f{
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
    let r=length(q.xz);
    let radial=q.xz/max(0.01,r);
    let tongues=field(vec3f(radial*5.5,3.0*age)).g;
    let streak=field(vec3f(radial*1.93,age*1.36+0.7)).b;
    let port=mix(0.69,1.54,tongues);
    let reach=mix(port,0.30+0.54*port+0.69*streak,select(0.0,1.0,stepDown))*ring;
    let arc=rise+(tongues-0.5)*ring*0.9+select(0.0,ring*(streak*1.66-1.24),stepDown);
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
  let fade=1.-smoothstep(duration,duration+.19,age);
  let local=f.eye-origin;
  let normal=cross(tangent,axis);
  let eye=vec3f(dot(local,axis),dot(local,tangent),dot(local,normal));
  let rayDir=vec3f(dot(dir,axis),dot(dir,tangent),dot(dir,normal));
  let spanLength=front-tail;
  let width=.32+select(.25,.38,duration>.5)*front;
  let section=span(eye-vec3f(.5*(front+tail),0,0),rayDir,vec3f(.72*spanLength+.5,width,width));
  let end=min(dist,section.y);
  if(end<=section.x || fade<=.0){return vec4f(0);}
  let n=select(12,28,f.detail>.5);
  let ds=(end-section.x)/f32(n);
  var color=vec4f(0.);
  for(var i=0;i<n;i++){
    let q=eye+rayDir*(section.x+(f32(i)+jitter)*ds);
    if(q.x<=0.){continue;}
    let expansion=select(.092+q.x*.142,.14+q.x*.263,duration>.5);
    let p=vec3f(q.x-front,q.yz)/(.19+.24*expansion);
    let band=field(p*.41+origin*.024);
    let stream=turbulence(p+(band.yzx-.5)*1.3);
    let bend=vec2f(.06,-.051)*q.x+(.58*band.rg-.29)*expansion;
    let level=length(q.yz+bend)/expansion;
    let billow=1.-smoothstep(.21,1.27,level+.63*(.5-stream));
    let force=smoothstep(tail-.55,tail+.09,q.x)*(1.-smoothstep(front-.15*width,front+.51*width,q.x));
    let alpha=force*fade*billow*(.75+2.36*stream)*exp(-select(.27,.242,duration>.5)*q.x);
    let light=vec3f(.81,.895,.986)*(.78+.57*stream+.27*exp(-q.x));
    let a=1.-exp(-ds*alpha*1.42);
    color+=(1.-color.a)*vec4f(light*a,a);
  }
  return color;
}

fn attitude(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let elapsed=f.time-f.control.x;
  var gas=vec4f(0.);
  if(elapsed>=0. && elapsed<.43 && abs(f.control.y)>.5){
    for(var k=0;k<2;k++){
      let side=select(1.,-1.,k==1);
      let axis=f.lateral*(side*f.control.y);
      let port=f.booster+f.axis*(27.*side)+axis*4.61;
      gas+=(1.-gas.a)*bleed(port,axis,f.axis,elapsed,.24,30.,dir,dist,jitter);
    }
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

@fragment
fn vapor(in:Screen)->@location(0) vec4f {
  let dir=ray(in.uv);
  let d=vehicleDepth(dir,in.uv);
  let jitter=0.18+0.64*hash(in.position.xy);
  let land=pad(dir,d,jitter);
  let exhaust=tailFlow(dir,d,jitter);
  let jets=attitude(dir,d,jitter);
  let vaporCloud=interstage(dir,d,jitter)+exhaust+transients(dir,d,jitter);
  let cloud=cloudLayer(dir,d,jitter);
  let ice=cloud+(1.-cloud.a)*(jets+(1.-jets.a)*vaporCloud);
  if(f.eye.y>f.booster.y || f.time>12.8){return ice+(1.0-ice.a)*land;}
  return land+(1.0-land.a)*ice;
}
`;
