export const steam = `
const sun = vec3f(-0.751,0.312,0.5827);

fn span(origin:vec3f, direction:vec3f, radii:vec3f)->vec2f{
  let p=origin/radii;
  let d=direction/radii;
  let inv=1.0/dot(d,d);
  let B=dot(p,d)*inv;
  let h=B*B-(dot(p,p)-1.0)*inv;
  if(h<=0.0){return vec2f(1e6,-1.0);}
  return max(vec2f(0.0),-B+vec2f(-1.0,1.0)*sqrt(h));
}
fn clear(q:vec3f, x:f32)->f32{
  return 1.0-smoothstep(0.0,x,length(q));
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
  let low=1.0-length(vec3f(q.x,q.y*1.15-6.5,q.z))/max(3.0,20.0*g);
  let push=select(smoothstep(2.59,5.67,f.time),smoothstep(33.0,37.16,f.time),returning);
  let fan=vec3f(abs(b)-0.44-push*0.32,p.y-0.07-push*0.48,a-0.32*push);
  let swell=0.99-length(fan*vec3f(1.60,2.10,1.39));
  let wave=0.93-length(vec3f(abs(p.x)-0.42-0.48*push,p.y-0.26-0.19*push,p.z+0.2)*vec3f(1.94,1.89,1.75));
  let lift=mix(0.58,1.0,surge);
  let ground=max(max(swell,wave)*surge,body*lift);
  let shape=max(ground,low*(1.0-smoothstep(1.5,5.1,t)));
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
  let shadow=field(u+sun*0.68).r*0.57+field(u*2.12+sun*0.67).g*0.43;
  let top=smoothstep(0.03,0.81,p.y);
  let facing=dot(normalize(p-vec3f(0.0,0.25,0.0)+0.01),sun);
  let soft=field(u*0.6+sun*1.66).z;
  let local=field(u+sun*0.19).r*0.51+field(u*2.12+sun*0.41).g*0.26+field(u*4.36+sun*0.52).b*0.23;
  let sunlight=0.38+0.37*top+0.23*facing;
  let twilight=clamp(sunlight+0.82*(fog-shadow)+1.8*(fog-local)+0.49*(fog-soft)-0.58*density+0.12*(detail-0.5),0.0,1.0);
  let ignition=mix(0.08,1.0,smoothstep(2.48,3.2,f.time));
  let flash=select(ignition*(1.0-smoothstep(3.4,6.45,t)),min(0.45,0.63*f.throttle),returning);
  let hot=flash*1.73*exp(-length(q-vec3f(0.0,7.0,0.0))*0.049)+0.091*(1.0-top);
  return vec3f(density*mix(0.52,0.096,smoothstep(5.5,12.0,t)),twilight,hot);
}

fn pad(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  if(f.time>=12.35 && f.time<23.35){return vec4f(0.0);}
  let landing=f.time>=28.16;
  let t=select(f.time+0.88,f.time-32.55,landing);
  if(t<=0.0 || t>16.0 || (landing && abs(f.booster.x)>13.0)){return vec4f(0.0);}
  let g=select(0.142+0.129*smoothstep(0.0,2.39,f.time)+0.729*(1.0-exp(-max(0.0,f.time-2.43)*.53)),1.0-exp(-t*0.57),landing);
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

fn shell(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let t=f.time;
  let staging=t>=13.45 && t<18.75;
  let purging=t<13.45;
  if(!staging && !purging){return vec4f(0.0);}
  let jet=select(f.throttle,sqrt(f.second),staging);
  let up=select(f.axis,f.nose,staging);
  let stageAge=select(-0.18,t-f.events.z-0.12,f.events.z>0.0);
  let side=normalize(cross(up,vec3f(0,0,1)));
  let center=select(f.booster+up*1.2,f.booster+f.axis*34.5,staging);
  let p=f.eye-center;
  let radius=select(16.0,11.65+max(0.0,stageAge)*40.45,staging);
  let h=select(49.0,12.8+max(0.0,stageAge)*12.0,staging);
  let test=span(vec3f(dot(p,side),dot(p,up),p.z),vec3f(dot(dir,side),dot(dir,up),dir.z),vec3f(radius,h,radius));
  let limit=min(dist,test.y);
  if(test.x>=limit){return vec4f(0.0);}
  let close=purging && dot(p,up)< -31.0 && length(p)<68.0;
  let samples=select(22,select(55,92,close),f.detail>0.5);
  let ds=(limit-test.x)/f32(samples);
  let roll=vec3f(-0.48*t,t*1.85,0.3*t);
  let heat=smoothstep(2.48,3.19,t)*(1.0-smoothstep(11.3,12.87,t));
  let raking=smoothstep(6.02,9.27,t)*(1.0-smoothstep(12.7,13.73,t));
  let chill=1.0-smoothstep(0.26,11.14,t);
  var color=vec4f(0);
  for(var i=0;i<samples;i++){
    let q=p+dir*(test.x+(f32(i)+jitter)*ds);
    let z=dot(q,up);
    let rr=q-up*z;
    let d=length(rr);
    var a=0.0;
    var light=0.0;
    var tint=0.0;
    var coord=q*0.47+roll;
    var rind=0.0;
    var gaps=0.0;
    if(staging){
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
      let vent=smoothstep(13.48,14.49,t)*(1.-smoothstep(14.72,15.23,t));
      let skirt=1.-smoothstep(0.1,1.0,length(vec2f((d-5.26)/3.72,(z+2.88)/7.66)));
      let bolt=length(vec2f((d-4.61)/(.96+1.09*plume.y),(z+.09+.68*spout)/(1.16+.62*plume.w)));
      let tongue=field(vec3f(radial.x*5.88,radial.z*5.88,z*.71+2.84*t)).z;
      let roots=.09+.41*channels+.62*pulse.z+.76*tongue;
      let core=(1.-smoothstep(.18,1.25,bolt))*roots*jet*(1.-smoothstep(.5,.84,age));
      let charge=1.-smoothstep(.12,1.01,length(vec2f((d-5.22-14.7*age)/(.64+3.2*age),(z+skew)/1.03)));
      let filament=charge*burst*smoothstep(.22,.67,plume.g);
      let breakup=smoothstep(.17,.84,age);
      a=((wake*.21*tongues+spokes*.33)*burst+skirt*vent*(.41+.93*plume.b)+core*2.04+filament*.49);
      coord=vec3f(rr.x,z,rr.z)/(.87+age*1.73)-radial*age*3.8+vec3f(0,1.79*t,0);
      coord+=(field(coord*.55).wxy-.5)*(1.48+.91*breakup);
      light=.34+.21*burst+.45*core;
      tint=3.82*core+(.29+2.14*tongues+spokes)*burst*exp(-1.42*age);
    }else{
      let dry=1.0-smoothstep(11.65,13.45,t);
      let foot=1.0-smoothstep(0.0,29.0,z+32.0);
      let r=4.35+min(1.0,max(0.0,32.0-z)/50.0)*1.05;
      let broad=1.0-smoothstep(0.6,3.1+foot*2.3,abs(d-r));
      let ribbons=field(vec3f(rr.x*0.38,t*0.69+z*0.078,rr.z*0.38)).g;
      let ice=(0.43+0.88*chill)*broad*(0.25+1.6*ribbons);
      let flare=1.0-smoothstep(0.05,5.2,abs(d-5.3));
      let steam=1.72*foot*heat*flare;
      let frost=smoothstep(-38.7,-33.0,z)*(1.0-smoothstep(29.0,36.0,z));
      let plume=clear(q-vec3f(-1.3-0.12*(35.0-z),28.2,-5.2),7.5);
      a=max((ice+steam)*frost*dry,plume*1.2*chill);
      let recirc=raking*smoothstep(-37.96,-36.51,z)*(1.-smoothstep(-34.5,-32.4,z));
      if((a<.006 || d<4.24) && recirc<.002){continue;}
      let rising=max(0.0,t-2.56);
      coord.y+=rising*2.21;
      coord+=(field(coord*0.6).xyz-0.5)*1.6;
      light=0.42+0.20*clamp(z/40.0,0.0,1.0);
      tint=heat*0.82*exp(-max(0.0,z+34.0)*0.104);
      if(raking>.0){
        let radial=rr/max(.06,d);
        let wake=field(vec3f(radial.x*4.47,radial.z*4.47,.94*t+z*.042));
        let trace=field(vec3f(radial.z*11.8,.66*t+z*.099,radial.x*11.8));
        let column=clamp(.8*wake.g+.46*trace.z+.13*trace.y-.16,0.0,1.0);
        let footHeat=(1.-smoothstep(-36.6,-27.9,z))*heat;
        let roar=raking*foot;
        let stream=vec3f(rr.x,.72*z+6.73*rising,rr.z);
        let wav=field(stream*.54+vec3f(1.2,-2.35,1.86)*wake.g).xyz-.5;
        let swirl=stream*1.18+wav*1.94;
        let curl=field(swirl*1.54).zxy-.5;
        coord=mix(coord,swirl+.97*curl,raking);
        let spread=1.01+2.21*column+1.22*foot;
        let coat=1.-smoothstep(.04,spread,abs(d-4.77-.81*wake.x-wav.x));
        let drift=1.-smoothstep(.05,spread*.65,abs(d-5.27-.68*trace.x+wav.z));
        let blanket=1.-smoothstep(-34.21,-30.1,z);
        let confined=(.11+.41*raking+2.26*foot*heat+blanket*.13)*frost*dry;
        rind=(.69+1.53*column)*clamp(1.3*coat+.55*drift,0.,1.);
        let veil=recirc*(1.-smoothstep(3.8,5.28,d));
        rind+=veil*(.71+.63*column);
        a=mix(a,confined*rind+1.79*veil,raking);
        gaps=raking*max(.0,.79-.62*column-.36*wake.w);
        light-=.34*raking+.095*roar;
        tint=mix(tint,footHeat*(.34+1.1*column+.42*trace.x)+.17*roar,raking);
      }
    }
    if(a<0.006 || (d<4.24 && rind==0.)){continue;}
    let fog=turbulence(coord);
    var density=max(0.0,a*(2.12*fog-0.662)-select(.032,.041,staging));
    let depression=field(coord+sun*0.5).r-fog;
    var shade=0.24+light+0.34*dot(sun,normalize(rr))-1.42*depression-0.12*density;
    if(rind>0.0){
      let filament=field(coord*5.27).b-.5;
      let erosion=field(coord*10.41).a-.5;
      let depth=max(0.,a*(3.85*fog-1.36-.49*gaps+.32*filament+.13*erosion)-.087-.21*gaps);
      density=mix(density,depth,raking);
      let neighbor=dot(vec3f(field(coord+sun*.23).r,field(coord*2.12+sun*.36).g,field(coord*4.36+sun*.67).b),vec3f(.51,.31,.18));
      shade+=raking*(1.83*(fog-neighbor)+.23*filament+.11-.062*depth);
      tint*=max(.28,1.+.51*(fog-neighbor)-.21*depth);
    }
    let skirtFade=select(1.,.58+.42*smoothstep(4.11,4.87,d),!staging && z< -32.);
    var front=scatter(q,density*select(0.51,1.08,staging)*skirtFade,shade,tint,ds);
    if(rind>0.0){
      let rim=clamp(.167+shade*.71+.37*max(0.,.6-density),0.,1.);
      let mist=mix(vec3f(.144,.144,.178),vec3f(.897,.894,.951),rim);
      let amber=mix(vec3f(.287,.189,.162),vec3f(1.295,.963,.661),rim);
      let pigment=mix(mist,amber,smoothstep(.03,.75,tint))+vec3f(.14,.072,.042)*max(tint-.86,0.);
      front=vec4f(mix(front.rgb,pigment*front.a,.91*raking),front.a);
    }
    if(staging && tint>0.01){
      let incandescence=smoothstep(.16,.89,density)*clamp(tint,0.,1.);
      let rich=mix(vec3f(1.07,.497,.208),vec3f(1.35,1.11,.917),incandescence);
      front=vec4f(mix(front.rgb,rich*front.a,.87*smoothstep(.022,.75,tint)),front.a);
    }
    color+=(1.0-color.a)*front;
    if(color.a>0.993){break;}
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
  let rise=select(9.4,11.0,stepDown)*age-1.25;
  let size=vec3f(ring+spread*1.4,spread*2.2,ring+spread*1.4);
  let p=f.eye-(f.booster-35.49*f.axis);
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
    let vapor=vec3f(0.45,0.41,0.37)+vec3f(daylight+0.32*value);
    let glow=select(0.65,1.0,stepDown)*smoothstep(0.12,0.72,structure);
    let absorption=1.0-exp(-density*ds*select(0.57,0.96,stepDown));
    color+=(1.0-color.a)*absorption*vec4f(mix(vapor,amber,glow),1.0);
  }
  return color;
}

fn skirt(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let landing=f.time>34.94 && f.time<43.52 && f.eye.z > -1900.0;
  let firing=f.events.x>0.0;
  let age=select(f.time-24.7,f.time-f.events.x,firing);
  let vent=smoothstep(-0.87,-0.19,age)*(1.0-smoothstep(0.04,1.08,age));
  let seal=select(0.0,smoothstep(35.52,38.25,f.time)*(1.0-smoothstep(39.3,42.5,f.time)),landing);
  if((vent<0.002 && seal<0.002)||f.time<23.35){ return vec4f(0); }
  let center=f.booster+f.axis*select(-30.25,23.2,landing);
  let offset=f.eye-center;
  let side=f.lateral;
  let west=cross(side,f.axis);
  let a=vec3f(dot(offset,side),dot(offset,f.axis),dot(offset,west));
  let b=vec3f(dot(dir,side),dot(dir,f.axis),dot(dir,west));
  let track=span(a,b,select(vec3f(14.0,21.0,14.0),vec3f(22.0,14.9,18.2),landing));
  let end=min(dist,track.y);
  if(track.x>=end){return vec4f(0);}
  let n=select(14,42,f.detail>0.5);
  let ds=(end-track.x)/f32(n);
  var color=vec4f(0);
  for(var i=0;i<n;i++){
    let p=a+b*(track.x+(f32(i)+jitter)*ds);
    let radius=length(p.xz);
    if(radius<4.2){continue;}
    var u=0.0;
    var thermal=0.0;
    var flow=vec3f(0);
    if(landing){
      let local=p+vec3f(1.05,0,2.8);
      let y=local.y;
      let wedge=length(vec3f(local.x*0.68,y*0.82,local.z*1.26+4.3));
      let jet=smoothstep(1.35,4.5,radius)*(1.0-smoothstep(0.3,8.4,wedge));
      let residual=max(0.0,1.0-length(vec3f((radius-9.6)/6.55,(y+9.63)/10.78,(p.z+3.85)*0.081)));
      u=(jet*0.55+residual*0.7)*seal;
      flow=p*.45+vec3f(1.14,-1.49,1.31)*f.time;
    }else{
      let ramp=smoothstep(-6.6,13.0,p.y);
      let jacket=abs(radius-(4.78+ramp*2.16+max(age,0.0)*1.91));
      let radial=p.xz/max(1.0,radius);
      let m=field(vec3f(radial*3.8,.83*age));
      let ribbons=field(vec3f(radial*8.05,age*1.63-.044*p.y));
      let skirt=1.0-smoothstep(0.15,2.15+3.74*ramp,jacket);
      let region=smoothstep(-6.68,-4.7,p.y)*(1.0-smoothstep(2.1,16.1,p.y));
      let apertures=smoothstep(.15,.82,.37*m.x+.63*ribbons.y);
      u=skirt*region*vent*(.08+1.53*apertures)*(.4+1.04*m.x);
      flow=p*vec3f(.98,.76,.98)-vec3f(1.08,age*9.8,-.38);
      flow+=vec3f(1.13*m.x,1.55*ribbons.w,1.44*ribbons.x);
      thermal=smoothstep(-.02,.13,age)*(1.-smoothstep(.14,.72,age))*max(0.0,1.0-.065*abs(p.y+5.));
    }
    if (u<.012){continue;}
    let curl=field(flow*0.44).xyz;
    let noise=turbulence(flow+2.28*curl);
    let confetti=field(flow*6.1).w;
    let density=max(0.0,u*(noise*3.12-1.04+.22*(confetti-.47))-.061);
    let lit=clamp(.77+.1*dot(sun,p/max(radius,1.0))+.23*(noise-curl.g),.12,1.0);
    let opacity=1.-exp(-density*ds*select(.855,.46,landing));
    let golden=smoothstep(.33,.81,.87*noise+.13*confetti);
    let c=mix(vec3f(.75,.794,.848)*lit,mix(vec3f(.93,.298,.057),vec3f(1.12,.825,.68),golden),thermal);
    color+=(1.0-color.a)*opacity*vec4f(c,1.0);
    if(color.a>.971){break;}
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
  let width=.42+select(.34,.59,duration>.5)*front;
  let section=span(eye-vec3f(.5*(front+tail),0,0),rayDir,vec3f(.72*spanLength+.5,width,width));
  let end=min(dist,section.y);
  if(end<=section.x || fade<=.0){return vec4f(0);}
  let n=select(12,28,f.detail>.5);
  let ds=(end-section.x)/f32(n);
  var color=vec4f(0.);
  for(var i=0;i<n;i++){
    let q=eye+rayDir*(section.x+(f32(i)+jitter)*ds);
    if(q.x<=0.){continue;}
    let expansion=select(.135+q.x*.192,.275+q.x*.46,duration>.5);
    let p=vec3f(q.x-front,q.yz)/(.19+.24*expansion);
    let band=field(p*.41+origin*.024);
    let stream=turbulence(p+(band.yzx-.5)*1.3);
    let bend=vec2f(.06,-.051)*q.x+(.58*band.rg-.29)*expansion;
    let level=length(q.yz+bend)/expansion;
    let billow=1.-smoothstep(.21,1.27,level+.63*(.5-stream));
    let force=smoothstep(tail-.55,tail+.09,q.x)*(1.-smoothstep(front-.15*width,front+.51*width,q.x));
    let alpha=force*fade*billow*(.75+2.36*stream)*exp(-select(.27,.242,duration>.5)*q.x);
    let light=vec3f(.81,.895,.986)*(.78+.57*stream+.27*exp(-q.x));
    let a=1.-exp(-ds*alpha*2.1);
    color+=(1.-color.a)*vec4f(light*a,a);
  }
  return color;
}

fn attitude(dir:vec3f,dist:f32,jitter:f32)->vec4f{
  let elapsed=f.time-f.control.x;
  var gas=vec4f(0.);
  if(elapsed>=0. && elapsed<.35 && abs(f.control.y)>.5){
    for(var k=0;k<2;k++){
      let side=select(1.,-1.,k==1);
      let axis=f.lateral*(side*f.control.y);
      let port=f.booster+f.axis*(27.*side)+axis*4.61;
      gas+=(1.-gas.a)*bleed(port,axis,f.axis,elapsed,.16,48.,dir,dist,jitter);
    }
  }
  let trim=f.time-13.55;
  if(trim>0. && trim<1.18 && f.second==0.){
    let rear=cross(f.lateral,f.axis);
    let axis=f.lateral*.83-rear*.558;
    let vent=f.booster+f.axis*30.41+axis*4.51;
    gas+=(1.-gas.a)*bleed(vent,axis,f.axis,trim,.99,16.,dir,dist,jitter);
  }
  return gas;
}

@fragment
fn vapor(in:Screen)->@location(0) vec4f {
  let dir=ray(in.uv);
  let d=vehicleDepth(dir,in.uv);
  let jitter=0.18+0.64*hash(in.position.xy);
  let land=pad(dir,d,jitter);
  let pall=skirt(dir,d,jitter);
  let jets=attitude(dir,d,jitter);
  let vaporCloud=shell(dir,d,jitter)+pall+(1.-pall.a)*transients(dir,d,jitter);
  let ice=jets+(1.-jets.a)*vaporCloud;
  if(f.eye.y>f.booster.y || f.time>12.8){return ice+(1.0-ice.a)*land;}
  return land+(1.0-land.a)*ice;
}
`;
