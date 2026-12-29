export const combustion = `
const mixStart=3.6;
const mixEnd=8.6;

fn clustered(j:Jet,section:vec2f,view:vec2f,s:f32,air:f32)->vec3f{
  let press=j.feed.x;
  let seed=j.state.w;
  let spread=smoothstep(.26,9.,s);
  let tt=flowClock()-s*(.056+.012*fract(seed*1.26));
  let start=vec2f(2.38,.43)*seed;
  let p=section-.34*view;
  let swirl=field(vec3f(p*.96+start,tt*4.7));
  let warp=p+(.29+.58*spread)*(swirl.yx-.5);
  let small=field(vec3f(warp*2.77+start,tt*8.04+.58*swirl.x));
  let ribbon=field(vec3f(warp*6.62+small.xy*2.15,tt*12.31+swirl.w));
  let spark=field(vec3f(p*13.6+ribbon.yz*1.65+start.yx,tt*14.43+small.w));
  let rough=dot(vec3f(swirl.y,small.z,ribbon.x)-.5,vec3f(.45,.41,.26));
  let heat=dot(vec4f(swirl.w,small.y,ribbon.w,spark.z)-.5,vec4f(.52,.27,.19,.15));
  let rho=length(section);
  let fade=(1.-smoothstep(1.15,1.56,rho))*smoothstep(.01,.72,press);
  let width=j.mouth.w*(4.38+1.23*fract(seed*.353))*(1.+1.31*air)*(.74+.32*press);
  let phase=s/width+.05*swirl.z+.37*heat;
  let z=abs(2.*fract(phase)-1.);
  let shock=exp(-.127*s)*(1.-.65*spread);
  let r=max(0.,rho+(.16+.68*spread)*rough+.17*spread*(spark.g-.5))/(.85+.11*spread-.31*shock*(1.-z));
  let mach=exp(-sq((r-.77*z)/(.09+.088*spread)))*smoothstep(.0,.11,phase);
  let skin=exp(-sq((r-.81+.17*heat)/(.098+.23*spread)));
  let edge=exp(-sq((rough+.18*(spark.z-.5)+.45*heat-.27*(r-.53))/.062));
  let bright=smoothstep(.24,.74,swirl.z+.63*heat+.53*rough);
  let tongues=smoothstep(.21,.86,small.w+.45*rough+.32*heat+.26*(ribbon.b-.5));
  let filament=smoothstep(.03,.56,heat+.35*bright);
  let ion=mix(vec3f(.206,.395,1.29),vec3f(.93,.39,1.12),saturate(.74*swirl.w+.31*fract(seed*.71)+.45*rough));
  let ice=mix(vec3f(.83,1.1,1.45),vec3f(1.24,.77,1.25),small.z);
  let fill=exp(-1.77*r*r)*(.36+1.12*tongues+.39*edge);
  let veil=skin*(.15+.38*bright+.52*tongues)+.24*edge*exp(-1.4*r*r);
  let focus=exp(-4.63*r*r)*(.52*exp(-.41*s)+1.14*exp(-sq(5.*z)));
  let base=ion*(fill*(.76+.75*bright)+veil)+ice*(focus+.79*mach)*shock;
  let blade=ice*(.34+1.33*filament)*fill+ion*.6*veil;
  let power=.223*(1.-.52*air)*fade;
  let streak=exp(-sq((r-.57+.2*heat+.07*(spark.x-.5))/.082));
  let pocket=smoothstep(.36,.895,swirl.g+.58*heat+.18*(ribbon.y-.5));
  let knots=pow(max(.001,pocket),2.)*(.45+.64*filament+.49*tongues);
  let arc=vec3f(2.1,.82,.31)*streak*knots*(.5+bright);
  let shade=mix(vec3f(.51,.76,1.42),vec3f(1.27,.76,.89),.41+heat+.36*bright);
  let plume=(base+blade)*shade*(.86+.42*(swirl.r-.5)) + arc;
  return plume*power*mix(.7+.72*pocket,.14+1.82*tongues+.42*edge,spread);
}

fn blending()->f32{
  if(!scoped()){return 0.;}
  let rate=min(min(f.wake[0].x,f.wake[1].x),min(min(f.wake[3].x,f.wake[4].x),f.wake[13].x));
  let full=select(smoothstep(4.,5.8,f.time),smoothstep(1.,4.,f.sky.z)*(1.-smoothstep(130.,134.,f.sky.z)),f.sky.x>=0.);
  return smoothstep(.52,.84,rate)*full;
}

fn plumeScreen(i:u32)->Jet{
  let v=vec2f(f32((i<<1u)&2u),f32(i&2u));
  let weight=blending();
  let axis=-f.axis;
  let origin=f.booster+35.66*axis;
  let air=rarefied();
  let span=82.+14.*air;
  let clearance=(origin.y-1.86)/max(.5,-axis.y);
  let len=select(span,min(span,max(1.,clearance)),f.time<8.96);
  let uv=select(vec2f(0.),v,weight>.001 && distance(origin,f.eye)<1300. && i<3u);
  let pos=vec4f(2.*uv-1.,.0,1.);
  let supply=(f.wake[0]+2.*f.wake[1]+3.*f.wake[3]+7.*f.wake[4]+20.*f.wake[13])/33.;
  return Jet(pos,vec2f(uv.x,1.-uv.y),vec4f(origin,4.66),vec4f(axis,len),vec4f(weight,air,.065+.215*air*air,-1.),f.lateral,supply);
}

fn mixZone(j:Jet)->vec4f{
  let d=ray(j.uv);
  let q=f.eye-j.mouth.xyz;
  let axis=j.plume.xyz;
  let pitch=dot(d,axis);
  let s=dot(q,axis);
  let extent=j.plume.w;
  let depth=vehicleDepth(d,j.uv);
  let inv=1./select(pitch,.000001,abs(pitch)<.000001);
  let head=(mixStart-s)*inv;
  let tail=(extent-s)*inv;
  var a=max(0.,min(head,tail));
  var b=min(depth,max(head,tail));
  if(a>=b){discard;}
  let frame=mat2x3f(j.across,cross(j.across,axis));
  let eye=q*frame;
  let rate=d*frame;
  let radial=j.mouth.w;
  let spread=j.state.z;
  let r=1.38*(radial+spread*s);
  let k=1.38*spread*pitch;
  let A=dot(rate,rate)-k*k;
  let B=dot(eye,rate)-r*k;
  let C=dot(eye,eye)-r*r;
  let discriminant=B*B-A*C;
  if(discriminant<=0. && A>0.){discard;}
  let root=sqrt(max(0.,discriminant));
  if(abs(A)<.00001){
    if(B>.0001){b=min(b,-C/(2.*B));}
    if(B< -.0001){a=max(a,-C/(2.*B));}
  }else{
    if(A>0. || pitch>0.){a=max(a,(-B-root)/A);}
    if(A>0. || pitch<0.){b=min(b,(-B+root)/A);}
  }
  if(a>=b){discard;}
  let air=j.state.y;
  let speed=flowClock();
  let steps=select(8,14,f.detail>.5);
  let stepSize=(b-a)/f32(steps);
  let first=a+stepSize*(.5+.114*(hash(floor(j.position.xy))-.5));
  let origin=eye+rate*first;
  let z0=s+pitch*first;
  let axial=abs(pitch);
  let overall=.132/(1.+1.22*axial*axial*axial*axial);
  let density=stepSize*overall;
  let open=saturate(.72*j.feed.x+.28*j.feed.z);
  var color=vec3f(0.);
  var throughput=1.;
  for(var i=0;i<steps;i++){
    let path=f32(i)*stepSize;
    let z=z0+path*pitch;
    let radius=radial+spread*z;
    let v=(origin+rate*path)/radius;
    let rr=length(v);
    if(rr>1.35){continue;}
    let wake=speed-z*.022-log(1.+z*.095)*.28-.051*v.y;
    let breakup=smoothstep(2.,26.,z);
    let veil=smoothstep(.24,.87,z/extent);
    let cell=eddies(vec3f(v*2.36,3.72*wake));
    let offset=v+(cell.xy-.5)*(.31+.53*breakup);
    let wave=field(vec3f(offset*4.59+1.63*cell.gb,5.13*wake+.34*cell.w));
    let ribbons=field(vec3f(offset*9.08+1.83*wave.yz,wake*8.73+.61*cell.w+.50*wave.x));
    let lace=field(vec3f(offset*23.57+2.1*ribbons.wz,wake*12.72+.74*wave.w+ribbons.y));
    let serration=dot(vec4f(cell.w,wave.x,ribbons.y,lace.x)-.5,vec4f(.46,.28,.19,.11));
    let noise=dot(vec3f(wave.z,ribbons.x,lace.z)-.5,vec3f(.47,.34,.19));
    let h=length(offset)+serration*(.32+.61*breakup)+.18*noise;
    let shear=exp(-sq((h-.81)/(.108+.16*breakup)));
    let mixRate=smoothstep(.16,.78,ribbons.r+.66*noise);
    let core=1.-smoothstep(.41,1.05,h);
    let hot=smoothstep(.56,.92,cell.z+.6*noise+.41*(lace.w-.5));
    let fuel=smoothstep(.11,.7,.59+1.51*serration+.68*noise-.33*veil);
    let blend=smoothstep(mixStart,mixEnd,z)*(1.-smoothstep(.31,1.,z/extent));
    let skin=shear*(.27+.71*mixRate+.45*lace.a)*fuel;
    let inner=core*(.18+.82*mixRate+.5*hot)*fuel;
    let peripheral=mix(vec3f(.64,.41,1.13),vec3f(1.44,.68,.3),smoothstep(.29,.88,cell.x+.68*noise)*breakup*(1.-air));
    let light=mix(vec3f(.69,.4,1.18),vec3f(1.33,.76,.9),.35+noise);
    let slender=field(vec3f((v+.19*(wave.xy-.5))*13.1+cell.zy*2.18,12.47*wake+.79*ribbons.w+.86*wave.z));
    let clump=smoothstep(.24,.82,slender.r+.56*(ribbons.x-.5)+.2*noise);
    let streak=(.09+1.49*clump*clump+.42*hot)*(.72+.55*ribbons.z);
    let plume=(inner*light+skin*peripheral+hot*(inner+skin)*vec3f(1.14,1.09,1.))*streak;
    let gas=transport(j.feed,z,air);
    let fade=blend*gas*(1.-smoothstep(1.1,1.35,rr));
    let thickness=density*fade*(4.66/radius);
    color+=plume*(thickness*throughput);
    throughput*=exp(-.28*(inner+skin)*thickness);
  }
  return vec4f(daylit(color,air)*j.state.x*open,0.);
}

fn kindling()->f32{
  if(!scoped() || f.sky.x<0. || !braking()){return 0.;}
  let age=f.sky.z-367.6;
  if(age<=0. || age>=2.2){return 0.;}
  let first=f.wake[1];
  let ring=f.wake[4];
  let pressure=max(dot(first,vec4f(.3,.4,.3,0.)),dot(ring,vec4f(.3,.4,.3,0.)));
  return smoothstep(.015,.56,pressure)*(1.-smoothstep(.6,1.75,age));
}

fn emberScreen(i:u32)->Jet{
  let power=kindling();
  if(power<=.001){return plumeScreen(i);}
  let down=-f.axis;
  let center=f.booster+37.6*down;
  let radius=13.;
  let index=array<vec2f,6>(vec2f(-1.,-1.),vec2f(1.,-1.),vec2f(1.,1.),vec2f(-1.,-1.),vec2f(1.,1.),vec2f(-1.,1.));
  let reach=distance(center,f.eye);
  let p=pixel(center);
  let half=radius/(sqrt(max(1.,reach*reach-radius*radius))*f.lens)*vec2f(1./f.aspect,1.)*.62;
  let wide=reach<radius*2.5;
  let ahead=dot(center-f.eye,f.forward)>0.;
  let uv=select(vec2f(0.),select(p.xy+index[i]*half,.5+.5*index[i],wide),(ahead || wide) && reach<4200.);
  let pos=vec4f((uv-.5)*vec2f(2.,-2.),0.,1.);
  return Jet(pos,uv,vec4f(center,radius),vec4f(down,1.),vec4f(power,rarefied(),f.sky.z-367.6,-2.),f.lateral,f.wake[1]);
}

fn blossom(j:Jet)->vec4f{
  let d=ray(j.uv);
  let q=f.eye-j.mouth.xyz;
  let limit=j.mouth.w;
  let travel=dot(q,d);
  let inside=travel*travel-dot(q,q)+limit*limit;
  if(inside<=0.){discard;}
  let root=sqrt(inside);
  let a=max(0.,-travel-root);
  let b=min(vehicleDepth(d,j.uv),-travel+root);
  if(a>=b){discard;}
  let down=j.plume.xyz;
  let power=j.state.x;
  let age=j.state.z;
  let grown=1.-exp(-2.7*age);
  let stream=smoothstep(.42,1.55,age);
  let ringRadius=2.5+4.5*grown-2.1*stream;
  let ringHeight=.9-4.6*smoothstep(.02,.72,age)+12.5*stream;
  let girth=.95+1.45*grown+.8*stream;
  let steps=select(10,15,f.detail>.5);
  let stride=(b-a)/f32(steps);
  let first=a+stride*(.5+.8*(hash(floor(j.position.xy))-.5));
  let spin=6.4*(1.-exp(-1.5*age));
  var color=vec3f(0.);
  var clear=1.;
  for(var i=0;i<steps;i++){
    let p=q+(first+f32(i)*stride)*d;
    let h=dot(p,down);
    let side=p-h*down;
    let r=length(side);
    let height=h-ringHeight;
    let bearing=side/max(.05,r);
    let lobes=field(bearing*1.7+down*(2.3*age)+vec3f(3.1,7.4,1.8))-.5;
    let away=r-ringRadius*(1.+.42*lobes.x);
    let lift=height+2.9*lobes.y;
    let m=length(vec2f(away,lift*(1.-.45*stream)))/(girth*(1.+.7*lobes.z));
    let slab=abs(h-.4-2.6*stream)<2.1*(1.3+2.2*stream) && r<1.6*ringRadius;
    let shaft=age>.18 && h> -3.3 && r<1.85*(3.5+.16*max(h,0.));
    if(m>2.1 && !slab && !shaft){continue;}
    let turn=spin/(1.+.9*m*m);
    let cs=cos(turn);
    let sn=sin(turn);
    let source=bearing*(ringRadius+away*cs-lift*sn)+down*(lift*cs+away*sn-3.4*age-9.*stream);
    let broad=eddies(source*.36+vec3f(4.7,1.2,8.3));
    let curls=eddies(source*.93+1.9*broad.xyz);
    let fine=field(source*2.35+2.3*curls.yzw-vec3f(0.,1.6*age,0.));
    let rough=.5*(broad.x-.5)+.33*(curls.y-.5)+.2*(fine.z-.5);
    let ring=1.-smoothstep(.3,1.14,m-1.9*rough);
    let below=smoothstep(-2.2,.6,h+1.9*rough);
    let sheet=(1.-smoothstep(.55,1.1,r/ringRadius-rough))*exp(-sq((h-.4-2.6*stream)/(1.3+2.2*stream)));
    let column=(1.-smoothstep(.5,1.15,r/(3.5+.16*max(h,0.))-1.3*rough))*below*smoothstep(.18,.8,age);
    let gas=max(ring,max(.75*sheet,.62*column))*(1.-smoothstep(.72,.98,length(p)/limit));
    if(gas<=.002){continue;}
    let torn=smoothstep(.24+.2*stream,.86,.46+1.75*rough+.3*(1.-stream)*gas);
    let heat=saturate(.94-.42*age+1.5*rough+.22*(1.-m)*ring+.26*sheet);
    let glow=mix(mix(vec3f(.36,.052,.012),vec3f(1.5,.4,.045),smoothstep(.08,.5,heat)),vec3f(2.35,1.42,.48),smoothstep(.5,1.,heat));
    let density=gas*torn*power;
    let opacity=1.-exp(-density*stride*.4);
    color+=clear*opacity*glow;
    clear*=1.-.8*opacity;
  }
  return vec4f(color*1.12,0.);
}

fn vacuumFlow(j:Jet,delta:vec3f,z:f32,phase:f32,air:f32)->vec3f{
  let radius=j.mouth.w;
  let x=z/radius;
  let big=smoothstep(.76,1.03,radius);
  let along=x/(1.+.023*x);
  let seed=j.state.w;
  let v=vec2f(dot(delta,j.across),dot(delta,cross(j.plume.xyz,j.across)));
  let spread=j.state.z+(.026-.023*big)*air;
  let base=radius*(1.+.082*air*(1.-exp(-.89*x)))+spread*z;
  let size=v/base;
  let rr=length(size);
  if(rr>1.6){return vec3f(0.);}
  let release=flowClock()-.044*along-.012*z-.077*rr;
  let rush=vec2f(1.787,.137)*seed;
  let vane=field(vec3f(size*1.42+rush,3.74*release));
  let p=size+(.12+.99*smoothstep(.45,8.,x))*(vane.yz-.5);
  let twist=field(vec3f(p*3.52+1.48*vane.rg+rush.yx,7.9*release+.71*vane.a));
  let streak=field(vec3f(size*8.94+2.11*twist.ba+rush,9.17*release+.92*twist.g));
  let dust=field(vec3f(size*18.01+2.47*streak.zw,14.15*release+.65*twist.x));
  let flow=dot(vec4f(vane.x,twist.b,streak.w,dust.y)-.5,vec4f(.47,.32,.16,.09));
  let heat=smoothstep(.11,.78,vane.z+.72*flow+.13*(dust.g-.5));
  let fragments=smoothstep(.16,.79,twist.r+.48*flow+.41*(streak.w-.5));
  let loose=smoothstep(.36,6.85,x);
  let k=max(0.,length(p)+flow*(.063+.59*loose)+.18*loose*(dust.z-.5));
  let shock=exp(-.117*x)*(1.-.84*air);
  let wave=abs(2.*fract(x/(4.91+6.2*air)+.21*flow)-1.);
  let ring=exp(-sq((k-.775+.19*shock*(1.-wave))/(.091+.138*loose)));
  let wall=exp(-sq((k-.88)/(.051+.17*loose)));
  let core=exp(-3.72*k*k);
  let veil=1.-smoothstep(.33,1.13,k);
  let focus=exp(-.38*x);
  let flange=ring*(.34+.74*heat)+wall*(.16+.8*fragments);
  let empty=mix(.18+.55*fragments+.26*heat,.041+1.29*fragments,loose);
  let film=veil*(focus*.51+empty*.66)+core*empty*.68;
  let near=vec3f(.96,1.02,1.65)*focus*(core*(.79+.53*heat)+flange*.73+.48*veil);
  let ridge=mix(vec3f(.2,.49,1.56),vec3f(.76,.41,1.14),.33+.42*vane.b+.53*flow);
  let far=mix(vec3f(.28,.31,.9),vec3f(.845,.46,.92),heat);
  let edge=(.61+.57*fragments)*flange*ridge;
  let glow=mix(vec3f(.61,.86,1.51),far,.24+.73*loose)*film;
  let roll=1.-smoothstep(.12,1.,phase);
  let decay=(.04+.96*radius/base)*roll*(1.-smoothstep(1.26,1.6,rr));
  let scale=(.52-.08*big)*(1.-.54*air);
  let flowFront=field(vec3f(.72*size+rush,.155*seed+release*6.29));
  let gust=smoothstep(.22,.79,flowFront.z+.24*flow+.31*(twist.x-.5));
  let activity=mix(1.,.061+1.34*gust*gust+.21*streak.r,loose);
  let seam=exp(-sq((flow+(dust.b-.5)*.35-.13*(k-.65))/.067));
  let flicker=(.87+.37*twist.g+.26*seam)*activity;
  let light=(near+glow+edge)*decay*flicker;
  let flare=vec3f(1.63,.53,.13)*decay*(core+.18*film+flange);
  let tone=dot(light,vec3f(.34,.41,.25));
  let pale=mix(light,tone*vec3f(.93,.97,1.16),.42*air);
  return mix(pale,flare,.72*j.state.y)*scale;
}

fn jetLight(j:Jet, fallback:vec3f, d:vec3f, q:vec3f, near:f32, axial:f32, depth:f32, air:f32, index:u32)->vec3f{
  let radius=j.mouth.w;
  let pixels=f.height*radius/(2.*f.lens*max(1.,length(q)));
  let limit=min(j.plume.w,radius*(15.0+air*5.0));
  let resolve=smoothstep(2.5,8.,pixels)*(1.-smoothstep(.37*limit,limit,axial))*smoothstep(.06,.39,j.state.x);
  if(resolve<=.001 || limit<.13){return fallback;}
  let axis=j.plume.xyz;
  let pitch=dot(axis,d);
  let dir=d-axis*pitch;
  let view=q+near*d;
  let along=dot(view,axis);
  let foot=view-along*axis;
  let v=max(.00001,dot(dir,dir));
  let t=-dot(foot,dir)/v;
  let closest=foot+t*dir;
  let maxRadius=radius*(1.38+.38*air)+(.041+.08*air)*limit;
  let sq=maxRadius*maxRadius-dot(closest,closest);
  if(sq<=0.){return fallback*(1.-resolve);}
  let root=sqrt(sq/v);
  var entry=max(-near,t-root);
  var exit=min(depth-near,t+root);
  if(abs(pitch)>.00001){
    let a=-along/pitch;
    let b=(limit-along)/pitch;
    entry=max(entry,min(a,b));
    exit=min(exit,max(a,b));
  }else if(along<=0. || along>=limit){return fallback*(1.-resolve);}
  if(exit<=entry){return fallback*(1.-resolve);}
  let seed=j.state.w;
  let tangent=normalize(cross(axis,j.across));
  let bitangent=cross(tangent,axis);
  let origin=vec2f(dot(foot,bitangent),dot(foot,tangent));
  let rate=vec2f(dot(dir,bitangent),dot(dir,tangent));
  let clock=flowClock();
  let lining=f.thermal[index];
  let packing=select(0.,packing(),index<33u);
  let packed=packing>.5;
  let braking=index<33u && f.time>23.;
  let feed=saturate(lining.x);
  let fluct=field(vec3f(seed*.74,6.87,clock*6.1));
  let cell=radius*(3.79+1.5*feed+.28*(fluct.y-.5))*(1.+air*1.7);
  let speed=clock*(8.74+.213*cos(seed*2.716));
  let start=vec2f(1.276,-.467)*seed;
  let ignition=select(j.state.y,flaring(chamberAge(seed)),braking && f.sky.x>=0.);
  let wide=select(.032+.089*air,.112+.026*air,index>=33u);
  let power=mix(.88,1.1,lining.w)*(.88+.23*fluct.a);
  let weight=select(mix(mix(.78,.68,smoothstep(3.,5.,crewed())),.241,packing),.455,index>=33u);
  let glare=mix(vec3f(.26,.55,1.91),vec3f(1.17,.64,1.47),select(.71,.051,braking));
  let tint=mix(glare,vec3f(2.18,.92,.23),ignition);
  let rim=mix(mix(vec3f(.098,.47,2.13),vec3f(.57,.17,1.24),select(.56,.11,braking)),vec3f(2.31,.32,.065),ignition);
  let hot=mix(vec3f(2.41,2.62,2.84),vec3f(2.91,1.95,.63),ignition);
  let budget=select(select(5.,10.,f.detail>.5),select(4.,5.,f.detail>.5),packed);
  let steps=i32(clamp(3.+min(pixels*.34,(exit-entry)/radius*2.8),4.,budget));
  let stride=(exit-entry)/f32(steps);
  let jitter=(hash(floor(j.position.xy))-.5)*.225;
  var sum=vec3f(0.);
  var throughput=1.;
  for(var k=0;k<steps;k++){
    let at=entry+(f32(k)+.5+jitter)*stride;
    let z=max(.0,along+pitch*at);
    let x=z/radius;
    let run=z*.525-speed;
    let narrow=mix(1.,.94-.148*smoothstep(.06,1.84,x)+.19*smoothstep(4.,15.,x),packing);
    let width=(radius*(.94+select(.85,.097,index>=33u)*air*(1.-exp(-.48*x)))+wide*z)*narrow;
    let local=(origin+at*rate)/width;
    if(dot(local,local)>2.37){continue;}
    let away=smoothstep(.02,5.,x);
    let mixing=smoothstep(.41,16.5,x);
    let rolls=field(vec3f(local*1.45+start,run+seed));
    let whorl=field(vec3f(local*3.89+start.yx+2.1*rolls.xy,run*1.915+.72*rolls.z));
    let lace=field(vec3f(local*9.87+whorl.wy*1.95,run*3.56+whorl.x+.78*seed));
    let noise=dot(vec3f(rolls.z,whorl.x,lace.w)-.5,vec3f(.52,.32,.16));
    let parcels=field(vec3f(local*.32+start*.51,run*1.21+.61*rolls.z));
    let surge=smoothstep(.17,.82,parcels.r+.19*(whorl.b-.5));
    let pulse=.53+1.29*noise+.39*(lace.r-.5)+.47*(surge-.5);
    let rr=length(local+(.018+.13*mixing)*(rolls.xy-.5));
    let phase=z/cell+.018*(fluct.g-.5)+(.21+.39*mixing)*noise+.083*(surge-.5);
    let band=abs(2.*fract(phase)-1.);
    let shock=exp(-.147*x)*(1.-air*.74);
    let neck=1.-(.36-.32*band)*shock+(.037+.16*away)*(surge-.5);
    let r=max(.0,(rr+(.045+.28*away+.61*mixing)*noise)/neck);
    let inside=1.-smoothstep(.72,1.01,r);
    let pinch=(r-.79*band)/(.114+.084*mixing);
    let ridge=exp(-pinch*pinch)*shock;
    let flange=(r-.81)/(.085+.124*mixing);
    let edge=exp(-flange*flange)*(.29+.96*whorl.z);
    let flare=exp(-3.44*r*r)*(.13+.48*exp(-.41*x)+1.58*exp(-29.*band*band)*shock)*(.42+1.08*surge);
    let curl=smoothstep(.1,.88,pulse+.6*(whorl.g-.5));
    let blade=clamp(1.-4.6*abs(whorl.g-.55),.0,1.);
    let shear=edge*(.18+1.76*curl+.65*blade);
    let halo=inside*(.055+.58*curl*curl+.17*blade)*(.34+1.1*surge);
    let density=.46*shear+halo+.4*ridge+flare;
    let opacity=1.-exp(-density*stride*.416/width);
    let light=hot*(flare+ridge*(.74+.77*surge))+rim*shear+tint*halo*(.55+curl*1.49);
    let gas=transport(j.feed,z,air);
    let fade=1.-smoothstep(.8*limit,limit,z);
    let source=opacity*gas*fade*(.62+.69*surge);
    sum+=throughput*source*light/max(.002,density);
    throughput*=1.-source*.34;
  }
  let energy=weight*power*mix(1.1,.55,abs(pitch)*abs(pitch));
  let medium=sum*energy*select(1.,j.state.x,index<33u);
  return mix(fallback,medium,resolve*select(mix(.69,.62,packing),.48,index>=33u));
}
`;

export const refraction = `
struct Distortion { glow:vec3f, offset:vec2f, bend:vec2f }

fn heatHaze(uv:vec2f,emission:vec4f)->Distortion{
  let square=vec2f(1./f.aspect,1.);
  let blur=.0038*square;
  let broad=blur*3.82;
  let left=min(hot(uv-vec2f(blur.x,0.)),vec3f(1.58));
  let right=min(hot(uv+vec2f(blur.x,0.)),vec3f(1.58));
  let high=min(hot(uv-vec2f(0.,blur.y)),vec3f(1.58));
  let low=min(hot(uv+vec2f(0.,blur.y)),vec3f(1.58));
  let near=left+right+high+low;
  let scale=select(.064,mix(.015,.047,smoothstep(80.,260.,distance(f.eye,f.booster))),f.sky.x>=0.);
  let diag=vec2f(broad.x,-broad.y);
  let halo=min(hot(uv+broad),vec3f(1.76))+min(hot(uv-broad),vec3f(1.76))
           +min(hot(uv+diag),vec3f(1.76))+min(hot(uv-diag),vec3f(1.76));
  let aura=scale*(near+.61*halo);
  let luma=vec3f(.3,.44,.26);
  let strength=dot(luma,emission.rgb+.23*near+.08*halo);
  let wall=1.-saturate(emission.a);
  let fog=smoothstep(.009,.21,strength)*wall;
  let air=exp(-max(0.,f.sky.x-1300.)*.000082);
  if(fog<.002 || air<.008){return Distortion(aura,vec2f(0.),vec2f(0.));}
  let mouth=f.booster-f.axis*35.66;
  let anchor=pixel(mouth);
  let displacement=(pixel(mouth-5.*f.axis).xy-anchor.xy)/square;
  let axis=displacement/max(.0001,length(displacement));
  let side=vec2f(axis.y,-axis.x);
  let delta=(uv-anchor.xy)/square;
  let p=vec2f(dot(delta,side),dot(delta,axis));
  let clock=flowClock();
  let roll=field(vec3f(p*vec2f(66.,32.)-vec2f(0.,12.51*clock),clock*3.96));
  let flicker=field(vec3f(p*vec2f(172.,79.)-vec2f(0.,33.8*clock)+1.65*roll.xy,clock*6.69));
  let twist=field(vec3f(p*vec2f(316.,137.)+1.98*flicker.zw,clock*18.43));
  let movement=1.52*(roll.zw-.5)+1.14*(flicker.xy-.5)+.6*(twist.xy-.5);
  let edge=vec2f(dot(luma,right-left),dot(luma,low-high));
  let vector=side*movement.x+axis*movement.y*.66;
  let span=min(1.,.07/(anchor.z*f.lens*.0024));
  let wave=(vector-.26*clamp(edge,vec2f(-1.),vec2f(1.)))*square*(.0029+.0028*span)*fog*air;
  let flame=wave*mix(.19,.74,smoothstep(.03,.24,length(delta)));
  return Distortion(aura,wave,flame);
}
`;
