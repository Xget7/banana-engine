export const exhaust = `
struct Jet {
  @builtin(position) position:vec4f,
  @location(0) uv:vec2f,
  @location(1) @interpolate(flat) mouth:vec4f,
  @location(2) @interpolate(flat) plume:vec4f,
  @location(3) @interpolate(flat) state:vec4f,
  @location(4) @interpolate(flat) across:vec3f,
  @location(5) @interpolate(flat) feed:vec4f,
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

fn rarefied()->f32{
  return 1.0-exp(-max(f.sky.x,0.0)/11000.0);
}

fn eddies(q:vec3f)->vec4f{
  let c=q-.5;
  let i=floor(c);
  let u=c-i;
  return field(i+u*u*(3.0-2.0*u)+0.5);
}

fn sq(a:f32)->f32{return a*a;}

struct Skin {place:vec2f, s:f32, rim:f32}

fn envelope(d:vec3f,spread:f32,local:f32,sample:f32)->Skin{
  let down=-f.axis;
  let base=f.eye-f.booster-35.6*down;
  let pitch=dot(down,d);
  let along=dot(base,down);
  let travel=dot(base,d);
  let v=max(0.02,1.0-pitch*pitch);
  let s=(along-pitch*travel)/v;
  let near=(pitch*along-travel)/v;
  let radius=4.95+spread*max(s,0.0);
  let rim=length(base+near*d-s*down)/radius;
  let chord=min(16.,radius*sqrt(smoothstep(.0,1.,1.-rim*rim)/v));
  let axial=smoothstep(.82,.983,abs(pitch));
  let volume=mix(near-chord,local*pitch-travel,axial*(.33+.66*sample));
  let p=base+volume*d;
  let z=clamp(dot(p,down),0.0,max(0.,s+30.));
  let side=vec2f(dot(p,f.lateral),dot(p,cross(f.lateral,f.axis)));
  return Skin(side/(4.95+spread*z),z,rim);
}

fn braking()->bool{
  return select(f.time>23.,f.sky.z>360.,f.sky.x>=0.);
}

fn settled(bank:vec4f)->f32{
  return dot(bank,vec4f(.34,.28,.22,.16));
}

fn crewed()->f32{
  if(!scoped()){return f.engines;}
  let level=array<f32,5>(settled(f.wake[0]),settled(f.wake[1]),settled(f.wake[3]),settled(f.wake[4]),settled(f.wake[13]));
  let size=array<f32,5>(1.,2.,3.,7.,20.);
  var total=0.;
  for(var i=0;i<5;i++){total+=size[i]*smoothstep(0.,.42,level[i]);}
  return total;
}

fn packing()->f32{
  return smoothstep(13.5,24.,crewed());
}

fn firstRing()->f32{
  if(!scoped()){return 1.-descent();}
  return smoothstep(.02,.68,settled(f.wake[4]));
}

fn gathered()->f32{
  if(braking() || f.sky.x<0.){return firstRing();}
  if(!scoped()){return saturate(.5*f.firing.y+1.04*f.firing.z);}
  return saturate(.5*settled(f.wake[4])+1.04*settled(f.wake[13]));
}

fn flaring(age:f32)->f32{
  return 1.-smoothstep(.52,1.85,age);
}

fn daylit(c:vec3f,air:f32)->vec3f{
  let landing=braking();
  let tone=dot(c,vec3f(.34,.41,.25));
  let pale=tone*mix(vec3f(1.1,.98,1.03),vec3f(.92,.97,1.16),air);
  let calm=mix(c,pale,select(.35+.17*air,.2,landing));
  return calm*select(mix(.6,.42,air),.82,landing);
}

fn chamberAge(seed:f32)->f32{
  let met=f.sky.z;
  let middle=seed>4.;
  let outer=seed>22.;
  if(f.sky.x<0.){
    let pad=select(select(2.56,2.79,middle),3.07,outer);
    let age=f.time-select(pad,f.events.x,f.events.x>0.);
    return age-.035*fract(seed*2.176+.26);
  }
  var start=select(select(-1.18,-1.06,middle),-.84,outer);
  if(met>146. && middle){start=select(147.5,148.4,outer);}
  if(met>360.){start=select(367.6,367.76,middle);}
  return met-start-.078*fract(seed*2.176+.26);
}

fn transported(feed:vec4f,age:f32)->f32{
  let throat=mix(feed.x,feed.y,saturate(age/.078));
  let core=mix(throat,feed.z,saturate((age-.078)/.157));
  return mix(core,feed.w,saturate((age-.235)/.305));
}

fn transport(history:vec4f,s:f32,air:f32)->f32{
  let age=s/(757.+air*338.)*(1.+.013*s);
  let peak=max(max(history.x,history.y),max(history.z,history.w));
  let parcel=transported(history,age)/max(.001,peak);
  return min(1.,parcel)*(1.-smoothstep(.54,.67,age));
}

fn impulse(epoch:f32,seed:f32)->f32{
  let p=field(floor(vec3f(epoch,seed*2.1+5.,17.))+.5);
  let strength=.14+.43*p.y+1.13*smoothstep(.66,.96,p.w);
  let crest=.46+.27*p.x;
  let width=.28+.14*p.z;
  let age=fract(epoch);
  return strength*smoothstep(crest-width,crest,age)*(1.-smoothstep(crest,crest+.25,age));
}

fn flowField(p:vec2f,z:f32)->vec4f{
  return eddies(vec3f(p,z));
}

fn radiance(j:Jet,section:vec2f,view:vec2f,s:f32,h:f32,air:f32,foot:f32,skin:Skin)->vec3f{
  let t=flowClock();
  let seed=j.state.w;
  let radius=j.mouth.w;
  let feed=j.feed;
  let landing=braking();
  let peak=max(max(feed.x,feed.y),max(feed.z,feed.w));
  let spent=1.-saturate(feed.x/max(.001,peak));
  let overlap=max(gathered(),max(.82*spent*smoothstep(0.,.5,max(f.wake[4].w,f.wake[13].w)),select(0.,.85,seed>22. && !landing)));
  let solo=1.-overlap;
  let size=fract(seed*.727+0.11);
  let mixRatio=fract(seed*.389+.43);
  let velocity=mix(8.5,12.3,size)*(1.+.59*overlap+.38*air);
  let rr=length(section);
  let border=2.06-.46*overlap*air;
  if(rr>=border || h>=.995){return vec3f(0.);}
  let layer=smoothstep(.18,1.22,rr);
  let travel=(.53*s+3.29*log(1.+s/7.))/velocity+.12*layer*s/(s+9.);
  let transit=min(.54,s/max(83.,j.plume.w/.515)*(.96+.03*size+.092*min(1.,rr*rr)));
  let start=chamberAge(seed)-transit;
  let uneven=.062*smoothstep(0.,.16,h);
  let bound=max(transported(feed,transit),max(transported(feed,max(0.,transit-uneven)),transported(feed,transit+uneven)));
  if(bound*smoothstep(-.014,.122,start)<=.0001){return vec3f(0.);}
  let fresh=(1.-smoothstep(.13,.75,start))*(1.-.5*air);
  let release=t-travel;
  let blend=smoothstep(2.1,16.,s);
  let gather=select(overlap*(1.-air),0.,landing);
  let mixIn=smoothstep(4.-2.*gather,26.-11.*gather,s);
  let glancing=.61*sqrt(max(.0,1.-.65*rr*rr));
  let plume=section-glancing*view;
  let port=vec2f(seed*3.181,seed*.876);
  let roll=flowField(plume*.86+port,release*3.5+.32*seed);
  let lane=plume+(roll.xy-.5)*(.39+.83*blend);
  let warp=(roll.z-.5)*.94+rr*.23;
  let curl=flowField(lane*1.72+port*.77,release*6.32+warp);
  let rotation=vec2f(.5-curl.y,curl.x-.5);
  let parcel=clamp(transit+2.4*uneven*(.62*(roll.y-.5)+.38*(curl.z-.5)),max(0.,transit-uneven),transit+uneven);
  let rate=transported(feed,parcel)*smoothstep(-.014,.122,start);
  if(rate<=.0001){return vec3f(0.);}
  let waning=1.-saturate(rate/max(.001,peak));
  let detached=waning*smoothstep(0.,.35,spent);
  let vortex=(curl.xy-.5)*.43+(roll.yx-.5)*.24+rotation*(.2+.44*blend);
  let filament=lane+vortex;
  let braid=flowField(filament*3.71+port,release*8.16+warp+.64*curl.w);
  let detail=1.-smoothstep(.024,.108,foot);
  var silk=vec4f(.5);
  if(detail>0.){
    let thread=field(vec3f(filament*9.4+braid.xy*1.75+port,release*7.15+2.03*warp+curl.z));
    silk=mix(silk,thread,detail);
  }
  let face=release*6.17-.057*s+.46*curl.z;
  let twist=vec2f(.72*roll.y-.36,.75*roll.x-.375);
  let rolling=vec3f((section+.24*view+twist)*3.08+port,face+seed+rr*.26);
  let rotor=flowField(rolling.xy+vortex*1.6,rolling.z+.8*roll.z);
  let vein=mix(vec4f(.5),field(vec3f(rolling.xy*2.73+rotor.zw*2.46+vortex*5.6,
    rolling.z*1.59+1.57*rotor.x+.62*braid.w)),1.-smoothstep(.048,.36,foot));
  let gust=impulse(release*(2.72+.72*mixRatio)+seed+.44*warp+.13*curl.y,seed);
  let pulse=gust*exp(-2.55*h)*(1.-.71*detached);
  var thermal=.42*(roll.w-.5)+.26*(curl.y-.5)+.15*(braid.x-.5)+.12*(rotor.x-.5)+.05*(silk.z-.5);
  var contour=.43*(roll.y-.5)+.25*(curl.w-.5)+.15*(braid.g-.5)+.12*(rotor.z-.5)+.05*(silk.x-.5);
  var shift=roll.x-.5;
  var lobe=pulse;
  let combined=overlap*mixIn;
  if(combined>.001){
    let wake=t-.022*skin.s-.28*log(1.+skin.s*.091)-.04*skin.place.y;
    let crosswind=flowField(skin.place*1.3,wake*3.87+1.258);
    let wakeShift=skin.place+.37*(crosswind.xy-.5);
    let cloud=flowField(wakeShift*2.93,wake*4.51);
    let billow=flowField(wakeShift*4.47+cloud.xy*2.63,wake*6.5+cloud.z*.86);
    let rake=field(vec3f(skin.place*10.2+2.11*billow.yz+2.1*cloud.xy,wake*9.04+billow.g+cloud.z));
    let large=.52*(cloud.y-.5)+.35*(billow.y-.5)+.25*(rake.g-.5);
    thermal=mix(thermal,large+.32*gather*(crosswind.z-.5),(.89-.5*air)*combined);
    shift=mix(shift,cloud.w-.5,.89*combined);
    contour+=combined*(.39*(billow.r-.5)+.24*(rake.w-.5));
    lobe=mix(lobe,impulse(wake*2.95+.4*(cloud.z-.5)+.2*billow.x,4.5)*exp(-1.63*h),.76*combined);
  }

  let ratio=.14*(mixRatio-.5)+.39*thermal+.12*(braid.y-.5)+.13*lobe+.36*fresh;
  let methane=rate*(1.+ratio);
  let oxygen=rate*(1.-.25*ratio);
  let reaction=min(methane,oxygen);
  let rich=smoothstep(.06,.39,(methane-reaction)/rate);
  let loaded=smoothstep(0.,.43,rate)*(.42+.58*sqrt(rate))*reaction/rate;
  let press=saturate(rate);
  let pitch=radius*(4.38+1.48*size)*(1.+air*1.25)*(.74+.32*press);
  let cell=s/pitch;
  let ease=exp(-cell*.25)*(1.-.52*blend)*(1.-.64*detached);
  let breathe=.045*sin(11.7*t+seed*1.2)+.022*sin(7.9*t+seed*4.3);
  let phase=cell*(1.+.018*cell+breathe)+.027*sin(16.4*t+3.4*seed)+.148*thermal+.041*pulse;
  let squeeze=abs(fract(phase+.09)-.5)*2.;
  let shear=contour*(.29+1.8*blend+1.25*h)+(.5-silk.w)*.092+(.5-vein.x)*(.05+.32*blend)+mixIn*(rotor.x-.5)*.57;
  let opening=.81+.086*squeeze*ease+.08*lobe+.084*mixIn;
  let y=max(0.,rr-shear)/opening;
  let hot=exp(-2.86*y*y);
  let surround=exp(-1.54*y*y);
  let rim=(y-.9+.13*(braid.b-.5))/(.095+.16*blend+.34*min(.2,foot));
  let shockWidth=.062+.449*squeeze+.075*blend+.1*(rotor.w-.5);
  let shock=(y-shockWidth)/(.052+.065*blend+.47*min(.31,foot));
  let ring=exp(-shock*shock)*(.25+.75*(1.-squeeze))*smoothstep(.04,.31,cell);
  let mach=exp(-sq(y/(.205+.094*squeeze))-sq(squeeze/.197));
  let bright=.5+thermal*1.86+.18*(braid.a-.5)+.16*(silk.x-.5)+.28*lobe;
  let whirl=.58*(rotor.y-.5)+.27*(vein.w-.5)+.15*(curl.x-.5);
  let tendril=exp(-sq((whirl+.27*thermal-.25*(y-.86))/.098));
  let lean=smoothstep(-.18,.23,whirl+.36*(silk.w-.5));
  let broken=.31+.61*lean+.46*tendril+.18*braid.b;
  let front=smoothstep(.386,.681,bright+.29*(curl.x-.5));
  let ridge=exp(-sq((bright-.69)/.074));
  let tongue=smoothstep(.21+.28*h,.7+.18*h,bright+.26*contour);
  let shredded=smoothstep(.105+.42*h,.56+.43*h,bright+.33*(braid.r-.5)+.61*whirl);
  let exhaustAge=h+.15*(.48-bright)-.055*lobe;
  let decay=(1.-smoothstep(.39,.98,exhaustAge))*(1.-smoothstep(.8,1.,h));
  let halo=(1.-smoothstep(border-.69,border,rr))*decay;
  let broad=surround*mix(.86+.45*thermal,.09+.38*air+(1.18-.45*air)*tongue,blend);
  let throat=exp(-3.9*y*y-s/(radius*3.6));
  let veil=exp(-rim*rim)*ease;
  let core=hot*(.29+.7*front+.28*ridge+.75*lobe);
  let side=surround*(.23+.92*front+.47*lobe)*(.43+.91*ridge+.51*silk.w);
  let violet=vec3f(.37,.226,.94);
  let blue=vec3f(.165,.31,1.1);
  let ion=mix(blue,violet,saturate(.085+.6*mixRatio+.51*shift+.49*mixIn+.21*rich));
  let ice=mix(vec3f(.53,.75,1.29),vec3f(1.06,.56,.96),smoothstep(.32,.85,mixRatio+thermal));
  let lilac=mix(vec3f(.39,.32,.91),vec3f(.89,.47,.75),saturate(.12+.36*overlap+.83*shift));
  let gold=mix(vec3f(1.83,.31,.022),vec3f(2.35,1.19,.27),smoothstep(.25,.91,bright));
  let ash=(1.-air)*overlap*smoothstep(4.,37.,s+shift*6.);
  let edge=smoothstep(.44,.98,skin.rim+.33*contour);
  let warm=ash*smoothstep(.12,1.08,.13+edge*.61+.43*shift+.28*bright+.22*rich);
  let flare=select(fresh,flaring(start),landing);
  let flush=select(warm,flare*smoothstep(.08,.65,bright+.87*mixIn+.22*rich),landing);
  let amber=mix(gold,vec3f(2.37,1.92,.84),saturate(.13+.53*front+.28*lean));
  let burnt=mix(ion,lilac,mixIn);
  let fire=mix(gold,amber,smoothstep(.29,1.11,start)*(1.-.7*h))*mix(vec3f(1.),vec3f(.74,.43,.34),smoothstep(.12,.8,h));
  let tint=mix(burnt,fire,max(fresh,flush));
  let single=mix(.86,.61,select(1.,smoothstep(.0,.6,settled(f.wake[3])),scoped()))+.08*step(3.5,f.sky.w);
  let bank=mix(mix(.395,.31,step(5.,seed)),single,solo);
  let load=mix(mix(.267,.127,mixIn),mix(.67,.54,mixIn),solo);
  let intensity=select(load,mix(bank,bank*mix(.56,.81,solo),mixIn),landing);
  let strength=select(intensity*(1.-.39*air)*(1.-.42*air*overlap*mixIn),intensity,landing);
  let density=mix(1.,mix(.17+1.35*shredded,.6+.62*shredded,air),smoothstep(.32,8.,s));
  let near=1.-smoothstep(1.8,19.,s);
  var c=(broad*.63+core*.66+side*.45)*tint*density*broken;
  let edgeLight=surround*(.15+.79*front+.48*lobe)*(.11+.71*lean+.77*tendril);
  c+=mix(ice,tint,.67)*edgeLight*density*(.3+.24*blend);
  c+=ice*(.115+.5*front+.54*lobe)*hot*near*(1.-fresh)*(.44+.61*broken);
  c+=mix(ion,gold,fresh)*veil*(.28+.35*front+.46*braid.w)*broken;
  let pinch=mix(vec3f(.56,1.02,1.73),vec3f(1.24,.79,1.17),.65*mixRatio+.27*lean);
  let wave=ring*(.34+.64*front+.54*whirl)+mach*(1.04+1.19*front+.69*pulse);
  c+=pinch*wave*ease*(1.-fresh)*(.52+.56*broken);
  let flamelet=exp(-sq((thermal+.36*whirl+.18*(silk.x-.5)-.28*(y-.52))/.054));
  c+=mix(ice,tint,.5+.42*fresh)*flamelet*surround*detail*(.23+.49*front+.24*lobe)*density;
  c+=tint*hot*(.11+.3*combined)*(1.-.48*h);
  c+=mix(vec3f(1.36,1.61,1.81),gold,fresh)*throat*(.82+.38*front);
  let wisps=smoothstep(.0,.42,1.-waning-.5*(1.-saturate(.18+.62*shredded+.55*(roll.z-.5)+.3*(braid.x-.5))));
  return c*halo*loaded*strength*mix(1.,wisps,smoothstep(.04,.3,waning))*(1.-.15*detached);
}

@vertex
fn nozzle(@builtin(instance_index) i:u32, @builtin(vertex_index) vertex:u32)->Jet{
  if(i==39u){return emberScreen(vertex);}
  let ship=i>=33u;
  let spec=f.ports[i];
  let axis=select(f.axis,f.nose,ship);
  let lateral=select(f.lateral,f.transverse,ship);
  let stage=select(f.booster,f.ship,ship);
  let basis=mat3x3f(lateral,axis,cross(lateral,axis));
  let axisJet=select(axis,basis*swivel(vec3f(0.,1.,0.)),directs(i));
  let crossSection=lateral*spec.x+cross(lateral,axis)*spec.z;
  let origin=stage+basis*(spec.xyz+bell(vec3f(0.),i));
  let bank=select(select(0u,1u,i>=3u),2u,i>=13u);
  let live=!ship && (scoped() || f.sky.x>=0.);
  let clock=flowClock();
  let air=select(0.0,rarefied(),live);
  let start=f32(i)*1.763;
  let seed=fract(sin(start+0.1)*157.21);
  let residual=select(0.,.7*shutdown(),bank==0u && !live);
  let supply=select(max(f.firing[bank],residual),select(f.control.z,f.control.w,i>=36u),ship);
  let trim=f.sky.w==2. && bank==1u && i!=3u && i!=7u && i!=10u;
  let failed=(i==0u && !directs(i)) || (f.firing.w>0.5 && i<13u && i%3u==2u);
  var feed=vec4f(select(supply,0.,trim));
  if(scoped()){feed=f.wake[i];}
  let peak=max(max(feed.x,feed.y),max(feed.z,feed.w));
  let strength=select(feed.x,peak,ship);
  let firing=select(strength>.03,strength>.0001,live);
  let legacy=select(firing && !failed,f.second>0. && strength>.001,ship);
  let on=select(legacy,peak>.0001,scoped());
  let idle=vec4f(-3,-3,0,1);
  if(!on || distance(f.eye,origin)>select(1300.,4200.,live && f.sky.z>360.)){
    return Jet(idle,vec2f(0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),lateral,vec4f(0.));
  }
  let mixLevel=smoothstep(0.,select(.34,.52,ship),strength);
  var direction=-axisJet;
  var len=0.;
  var grow=0.;
  var energy=0.;
  var ignition=0.;
  if(live){
    let recovery=braking();
    let cluster=firstRing();
    let cushion=1.-smoothstep(105.,190.,origin.y);
    let span=mix(59.+37.*cushion,121.,cluster)-10.*smoothstep(386.,390.,f.sky.z);
    let returnBurn=smoothstep(138.3,141.1,f.sky.z);
    let reach=mix(82.,mix(96.,88.,returnBurn),air);
    len=select(reach,span,recovery)*(.92+.16*seed);
    grow=select(mix(.056,mix(.196,.172,returnBurn),air*air),mix(.029,.057,cluster),recovery);
    direction=normalize(-axisJet+crossSection*mix(.0025,.015,air));
    let age=chamberAge(start);
    ignition=1.-smoothstep(.16,.79,age);
    energy=smoothstep(-.014,.122,age)*mixLevel*(.69+.31*sqrt(strength));
  }else{
    let settled=descent();
    let surge=sin(clock*17.3+start*2.7)*sin(clock*41.9+start);
    let flicker=.93+.045*sin(clock*53.7+start)+.03*cos(clock*74.6+start*4.)+.045*surge;
    let burst=max(0.,1.-smoothstep(.04,.51,f.time-f.events.x));
    let spark=max(max(1.-smoothstep(2.51,4.68,f.time),.72*burst),shutdown()*smoothstep(0.,.12,f.time-f.events.w));
    ignition=select(spark,1.-smoothstep(.25,1.01,f.time-f.events.z),ship);
    let spread=.007*vec2f(sin(start*23.+clock*6.1),cos(start*.87+clock*9.2));
    let wander=spread.x*lateral+spread.y*cross(lateral,axis);
    direction=normalize(-axisJet+crossSection*select(.0025,.012,ship)+wander);
    let separation=distance(f.booster+34.2*f.axis,f.ship-25.94*f.nose);
    len=select(mix(63.,46.,settled),clamp(separation*1.5,1.,57.),ship);
    grow=select(select(.062,mix(.064,.034,settled),f.time>15.36),select(.115+.075*rarefied(),.16+.085*rarefied(),spec.w>.9),ship);
    energy=mixLevel*flicker*(.69+.39*sqrt(strength));
    if(!ship && f.time<8.96){len=min(len,max(1.,origin.y+.3));}
    len*=(.79+.24*seed)*flicker*sqrt(mixLevel)*mix(.66,1.12,sqrt(strength))*select(1.,mix(1.,.2,smoothstep(.0,.24,f.time-f.events.w)),residual>0.);
  }
  if(live && f.time<8.96){len=min(len,max(1.,origin.y+.3));}
  let pa=pixel(origin);
  let combined=blending()>=.999 && !ship;
  let limit=select(len,mixEnd,combined);
  let pb=pixel(origin+direction*limit);
  let scale=vec2f(1./f.aspect,1.)*(.5/f.lens);
  let flare=select(0.,1.15*flaring(chamberAge(start)),live && scoped() && braking());
  let expansion=select(select(0.,1.1*rarefied(),ship && scoped()),.11*air+flare,live);
  let width=spec.w*(1.+expansion);
  let border=select(select(2.6,2.25,live),1.6,combined);
  let a=border*width;
  let b=border*(width+grow*limit);
  let ra=(scale+abs(pa.xy-.5))*a/max(.001,pa.z-a);
  let rb=(scale+abs(pb.xy-.5))*b/max(.001,pb.z-b);
  let minimum=min(pa.xy-ra,pb.xy-rb);
  let maximum=max(pa.xy+ra,pb.xy+rb);
  let index=array<vec2f,6>(vec2f(0,0),vec2f(1,0),vec2f(1,1),vec2f(0,0),vec2f(1,1),vec2f(0,1));
  let uv=mix(saturate(minimum),saturate(maximum),index[vertex]);
  let pos=vec4f((uv-0.5)*vec2f(2,-2),0.0,1.0);
  return Jet(pos,uv,vec4f(origin,spec.w),vec4f(direction,len),vec4f(energy,ignition,grow,start),lateral,feed);
}

fn methalox(r:f32,s:f32,h:f32,size:f32,seed:f32,power:f32,flow:vec3f,solo:f32,section:vec2f)->vec3f{
  let cell=size*mix(2.48,3.68,power);
  let x=s/cell;
  let pull=1.0-exp(-.29*s);
  let fall=smoothstep(.055,.86,h);
  let z=s*.34-flowClock()*12.4;
  let skew=field(vec3f(section*.64+vec2f(.91*seed,-.117*seed),z*.42));
  let fold=field(vec3f(section*1.74+skew.zw*1.18+seed,z*.88+.86*skew.g));
  let eddy=field(vec3f(section*(3.54+1.74*fall)+fold.rg*1.36-3.5*seed,z*1.43));
  let strands=field(vec3f(section*11.8+1.29*eddy.zy+fold.zw,z*.71+seed*3.13));
  let fine=field(vec3f(section*17.4+2.56*strands.wz,z*3.71+fold.w));
  let plume=dot(vec4f(skew.r,fold.g,eddy.b,strands.w),vec4f(.24,.41,.21,.14));
  let pulse=.65*(skew.y-.5)+.32*(fold.r-.5)+.22*(eddy.a-.5);
  let edge=(1.0+.25*solo)*(.08+.85*pull+1.77*fall);
  let shear=r+((.5-plume)*1.57+.35*(.5-eddy.y)+.1*(.5-fine.x))*edge;
  let phase=x*(1.0+0.024*x)+.03*sin(flowClock()*28.+seed)+pulse*min(x*.69,1.2);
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
  let flow=flowClock()*5.2;
  let bend=field(vec3f(place*0.55,s*0.09-flow*0.35));
  let lane=place+(bend.xy-0.5)*(0.35+0.075*s);
  let broad=field(vec3f(lane*1.15,s*0.055-flow*0.3));
  let streak=field(vec3f(lane*3.7+seed*0.13,s*0.12-flow*0.63));
  let hair=field(vec3f(lane*9.4,s*0.24-flow*1.25));
  let billow=field(vec3f(place*0.95+bend.zw,s*0.47-flow*1.7));
  let ribs=clamp(0.5+1.45*(streak.x-0.5)+0.8*(hair.y-0.5)+0.95*(broad.z-0.5),0.0,1.25);
  let rough=clamp(0.56+1.2*(billow.x-0.5)+0.8*(n-0.5),0.12,1.2);
  let away=smoothstep(.015,.35,s);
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
  if(j.state.w< -1.5){return blossom(j);}
  if(j.state.w<0.){return mixZone(j);}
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
  var distanceAlong=clamp(u,0.0,l);
  let ship=seed>=32.5*1.763;
  let live=!ship && (scoped() || f.sky.x>=0.);
  let merge=select(blending(),0.,ship);
  if(merge>=.999 && distanceAlong>=mixEnd){
    if(pitch> -.69 || parallel<=0. || length(q-(parallel/pitch)*d)>radius){discard;}
    distanceAlong=0.;
  }
  let near=distanceAlong*pitch-travel;
  if(near<0.0){discard;}
  let orbital=ship && scoped();
  let air=select(0.0,rarefied(),live || orbital);
  let delta=q+near*d-distanceAlong*axis;
  let width=radius*(1.0+select(1.1,.11,orbital)*air*(1.0-exp(-distanceAlong/(2.6*radius))))+j.state.z*distanceAlong
    +select(0.,1.15*radius*flaring(chamberAge(seed))*(1.-exp(-distanceAlong/2.2))*exp(-distanceAlong/16.),live && scoped() && braking());
  let norm=length(delta)/width;
  if(norm>select(select(2.6,2.25,live),1.6,merge>=.999)){discard;}
  let depth=vehicleDepth(d,j.uv);
  if(near>depth+radius*1.5){discard;}
  let cover=select(1.,smoothstep(-.02,.15,parallel+depth*pitch),parallel<0. && pitch>0.);
  let visible=cover*(1.-smoothstep(-.22,1.47,(near-depth)/radius));
  if(visible<.001){discard;}
  let height=distanceAlong/l;
  let gate=1.0-smoothstep(0.21,1.0,height);
  let packing=select(packing(),0.,ship);
  let packed=packing>0.;
  let brake=!ship && f.time>23.0;
  let inner=smoothstep(-radius*0.9,0.03,u);
  var c=vec3f(0.0);
  if(live){
    let section=vec2f(dot(delta,j.across),dot(delta,cross(axis,j.across)))/width;
    let view=vec2f(dot(d,j.across),dot(d,cross(axis,j.across)))/sqrt(v);
    if(merge<.999){
      var skin=Skin(vec2f(0.),distanceAlong,norm*.5);
      if(gathered()>.001 || seed>22.){skin=envelope(d,j.state.z+mix(.0025,.015,air)*4.2,distanceAlong,fract(seed*.727+.11));}
      let footprint=2.*f.lens*near/(f.height*width);
      c=radiance(j,section,view,distanceAlong,height,air,footprint,skin);
    }
    if(merge>.001 && distanceAlong<mixEnd){
      c=mix(c,clustered(j,section,view,distanceAlong,air),merge);
    }
  }else if(orbital){
    c=vacuumFlow(j,delta,distanceAlong,height,air);
  }else{
    let wobble=sin(flowClock()*83.0+seed);
    let p=delta/width;
    let scroll=distanceAlong*0.42-flowClock()*19.0;
    let coords=vec3f(p.x*1.64+scroll*0.1,p.z*1.67+0.4*seed,scroll+seed);
    let spin=field(vec3f(p.x*2.1+0.9*seed,p.z*1.3+seed+flowClock()*1.4,scroll*.273)).xyz-.5;
    let n=turbulence(coords+spin*(.22+.76*height));
    let broken=smoothstep(0.32,4.2,distanceAlong);
    let jetField=field(vec3f(delta.x*0.75+0.24*seed,delta.z,scroll*0.42));
    let whorl=length(p+broken*(jetField.xyz-0.5)*vec3f(.61,.32,.68));
    if(brake){
      let solo=descent();
      let strands=field(vec3f(p.x*1.9+seed,p.z*1.9,distanceAlong*0.19-flowClock()*8.7));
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
      let root=1.-smoothstep(.35,7.2,distanceAlong);
      let angle=distanceAlong/(1.91*radius);
      let pulse=.5+.5*cos(4.55*angle+.35*spin.y+.17*wobble);
      let radial=norm/(.86+.12*pulse);
      let spear=exp(-3.65*radial*radial)*(.62+.32*pulse+.28*n);
      let fringe=exp(-38.*(radial-.73)*(radial-.73))*(.59+.41*spin.x);
      let line=(vec3f(.14,.405,1.34)*fringe+vec3f(.6,.83,1.18)*spear)*root;
      c=c*(1.-.47*root)+line*mix(.68,.49,packing);
      c*=mix(2.1,1.,packing);
      let light=exp(-2.0*whorl*whorl)*gate*(0.25+1.2*n);
      c=mix(c,light*vec3f(1.05,0.43,0.12)*mix(1.0,.32,packing),0.85*j.state.y);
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
  }
  c*=visible*inner*mix(0.38,1.0,smoothstep(0.22,0.94,sqrt(v)));
  var source=select(1.,j.state.x,live);
  if(ship && scoped()){
    c*=transport(j.feed,distanceAlong,air);
    source=transport(j.feed,0.,air);
  }
  if(scoped()){
    let index=u32(round(seed/1.763));
    c=jetLight(j,c,d,q,near,distanceAlong,depth,air,index);
  }
  if(!ship && f.booster.y<175.){
    let point=f.eye+near*d;
    let floorLevel=select(.8,1.86,dot(point.xz,point.xz)<1267.);
    c*=smoothstep(floorLevel,floorLevel+1.5,point.y);
  }
  c*=1.-merge*smoothstep(mixStart,mixEnd,distanceAlong);
  if(live && scoped()){c=daylit(c,air);}
  var radiant=0.0;
  let ending=select(0.,max(max(j.feed.x,j.feed.y),max(j.feed.z,j.feed.w)),live && scoped());
  if((source>0. || ending>0.) && parallel>0.0 && pitch< -0.001 && -parallel/pitch<depth+.085){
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
    let clock=flowClock();
    let leak=field(vec3f(flat*1.7+4.2*seed,1.9*clock));
    let grain=field(vec3f(flat*7.3+5.72*seed,radial*2.1));
    let splash=field(vec3f(flat*3.1+leak.xy*1.6+6.7*seed,clock*6.3));
    let rimDepth=select(0.49,0.84,radius>0.8)*(0.9+0.22*vent);
    let skew=0.075*vec2f(cos(seed*5.1),sin(seed*5.1))+0.09*(leak.zw-0.5);
    let bore=length(disk+(d/(-pitch)+axis)*rimDepth+j.across*skew.x+meridian*skew.y);
    let rootRadius=select(0.58,0.6,radius>0.8)+0.06*(age-0.5)+0.24*(splash.x-0.5);
    let fine=1.0-smoothstep(0.033,0.085,edgeSize);
    let tubes=cos(84.0*theta+1.4*grain.r)*smoothstep(0.5,0.8,bore)*fine;
    let scorch=smoothstep(0.52,0.78,leak.r+0.25*(grain.g-0.5)+0.1*(vent-0.5));
    let sun=mix(vec3f(3.25,2.5,1.42),vec3f(3.0,2.52,1.75),age);
    let ice=vec3f(2.35,2.85,3.6);
    let tint=mix(mix(sun,ice,select(0.0,0.72,brake)),vec3f(3.3,1.5,0.42),0.45*j.state.y*(1.-packing));
    let tone=1.035+.16*(vent-.5)+.11*tubes+.40*(grain.b-.5)-.15*scorch;
    let lip=1.0-0.3*smoothstep(0.8,0.95,radial);
    let hot=1.0-smoothstep(rootRadius-0.059-edgeSize,rootRadius+0.067+edgeSize,bore);
    let burst=smoothstep(0.6,0.8,splash.y+0.17*(vent-0.5)+0.1*(leak.b-0.5));
    let wall=mix(1.,.67 + .20*age,smoothstep(.31,.56,-pitch)*(1.-smoothstep(.68,.93,-pitch)));
    var interior=tint*tone*lip*wall+vec3f(2.4,2.5,2.7)*hot*(0.8+0.5*leak.g)+vec3f(1.5,1.35,1.05)*burst;
    if(live){
      let grit=field(vec3f(flat*2.3+leak.xy*1.4+6.7*seed,clock*9.7));
      let deep=exp(-2.6*bore*bore);
      let wall=mix(vec3f(1.12,0.7,0.34),vec3f(1.55,1.12,0.68),0.55*grit.x+0.45*age);
      let throat=vec3f(2.3,2.15,1.95)*(0.82+0.36*grit.y);
      let glint=smoothstep(0.62,0.86,grit.z+0.2*(vent-0.5));
      let ember=mix(vec3f(1.0),vec3f(1.35,0.6,0.2),0.8*j.state.y);
      let wallLight=wall*(.55+.34*bore)*(1.+.16*tubes-.22*scorch)*lip;
      interior=(wallLight+throat*deep+vec3f(.57,.51,.46)*glint)*ember;
    }
    if(brake && live){
      let fuel=field(vec3f(flat*2.18+leak.xy*1.4+seed,clock*4.54));
      let arc=exp(-2.24*bore*bore);
      let center=exp(-2.85*radial*radial);
      let wear=vec3f(.95,.49,.31)*(.51+.41*age+.23*tubes+.28*grain.r)*lip;
      let flux=mix(vec3f(.24,.52,1.11),vec3f(.81,.44,.91),vent)*(.56+.76*leak.r+.39*fuel.g);
      let surface=(.77*wear+.73*flux*lip)*(1.-.28*scorch);
      let bright=surface+vec3f(1.71,1.99,2.63)*arc+vec3f(.89,1.11,1.38)*center;
      interior=mix(bright,vec3f(2.95,1.56,.35)*(lip+arc),j.state.y);
    }
    radiant=select(1.,source,ship)*aperture*smoothstep(0.025,0.58,j.state.x)*smoothstep(0.045,0.48,-pitch);
    if(live){
      let slope=smoothstep(.21,.95,-pitch);
      let inside=.58+.29*hot+.14*leak.w;
      interior*=mix(inside,1.,.56*slope)*select(.83,.72,brake);
    }
    if(scoped()){
      let edge=smoothstep(.56,.948,radial);
      let recess=smoothstep(.41,.87,bore);
      let liner=f.thermal[u32(round(seed/1.763))].y;
      let anneal=mix(vec3f(.73,.55,.47),vec3f(1.26,.877,.592),liner);
      let fluting=1.+.19*tubes+.55*(grain.y-.5)+.31*(leak.g-.5);
      let ceramic=anneal*fluting*(.55+.6*age)*(.48+.38*abs(pitch));
      let spindle=1.-smoothstep(.18,.64,bore+.13*(splash.z-.5));
      let hotCore=vec3f(1.43,1.32,1.26)*spindle*(.47+.81*liner);
      let ring=mix(.91,.64+.17*age,recess)*(1.-.44*edge);
      interior=mix(interior,ceramic,.49*recess+.48*edge)*ring+hotCore;
      if(packed){
        let sparse=interior;
        let charge=field(vec3f(.813*seed,clock*7.36,seed*.24));
        let root=clamp(.98+.46*(charge.x-.5)+.31*(charge.z-.5),.64,1.38);
        let veil=smoothstep(.236,.88,splash.b+.43*(leak.w-.5)+.23*(splash.x-.5));
        let eddy=pow(veil,3.);
        let spray=smoothstep(.32,.65,bore)*(.22+.78*edge);
        let pit=exp(-sq((bore-.48+.083*(leak.r-.5))/.116));
        let wallShade=mix(vec3f(.35,.28,.26),vec3f(.95,.83,.6),veil);
        let wallTint=vec3f(1.44,.68,.21)*(.24+.66*charge.y);
        let coreTint=mix(vec3f(1.12,.83,.66),vec3f(1.,1.1,1.39),.2+.8*charge.w);
        let strand=smoothstep(.43,.88,splash.y+.64*(grain.r-.5)+.38*(charge.r-.5));
        let chamber=1.-smoothstep(.399-edgeSize,.513+edgeSize,bore+.066*(leak.g-.5));
        let axial=mix(.31,1.,chamber);
        let waves=1.+.46*tubes+.19*(splash.r-.5)+.22*(leak.r-.5);
        let sleeve=(.33+.67*(1.-edge))*waves*mix(wallTint,vec3f(1.42,1.12,.79),.62)*(.16+.67*liner);
        let ripple=saturate(.5+1.62*(charge.y-.5)+.33*(leak.w-.5));
        interior*=root*mix(coreTint,wallShade,spray)*axial;
        interior+=sleeve+wallTint*(.13+1.42*eddy)*pit+vec3f(1.91,.87,.21)*strand*spray;
        interior+=chamber*vec3f(1.26,1.31,1.49)*(.78+.4*ripple);
        interior=mix(sparse,interior,packing);
      }
    }
    c*=1.-select(.81,.946,live)*aperture;
    c+=source*aperture*interior*mix(1.,1.075,packing);
    let halo=mix(vec3f(1.0,.66,.32),vec3f(.12,.5,1.2),select(0.0,1.0,brake));
    c+=source*halo*exp(-.83*radial*radial)*(.05+.2*burst)*select(1.,mix(1.,.67,packing),scoped());
    if(ending>0.){
      let liner=f.thermal[u32(round(seed/1.763))].y;
      let cooling=smoothstep(0.,.3,ending)*(1.-smoothstep(0.,.42,source));
      let ember=mix(vec3f(.42,.055,.012),vec3f(1.02,.31,.06),liner*(.62+.5*leak.r));
      c+=aperture*cooling*liner*liner*ember*(.42+.58*smoothstep(.2,.8,bore))*(1.+.2*tubes);
    }
  }
  return vec4f(max(vec3f(0),c)*select(j.state.x,1.,live),radiant);
}
`;
