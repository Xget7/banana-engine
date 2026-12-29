export const temper = `
fn heatGrain(q:vec3f)->vec4f{
  let c=q-.5;
  let i=floor(c);
  let u=c-i;
  return field(i+u*u*(3.-2.*u)+.5);
}

fn heatPatina(heat:f32)->vec3f{
  let straw=mix(vec3f(1.),vec3f(1.02,.89,.66),smoothstep(.03,.34,heat));
  let bronze=mix(straw,vec3f(.9,.68,.49),smoothstep(.34,.6,heat));
  let violet=mix(bronze,vec3f(.67,.59,.7),smoothstep(.62,.82,heat));
  return mix(violet,vec3f(.6,.71,.86),smoothstep(.84,1.08,heat));
}

fn heatStain(rgb:vec3f,localPos:vec3f,normal:vec3f,incidence:f32)->vec3f{
  let t=f.time;
  if(t<2.9){return rgb;}
  let staging=select(14.53,min(f.events.z,15.4),f.events.z>0.);
  let relight=select(24.9,min(f.events.x,25.6),f.events.x>0.);
  let soak=select(t,min(t,f.events.w+1.4),f.events.w>0.);
  let climb=smoothstep(2.9,13.6,t);
  let stage=smoothstep(staging,staging+3.8,t);
  let fall=smoothstep(20.9,29.4,t);
  let brake=smoothstep(relight,relight+11.5,soak);

  let y=localPos.y;
  let radius=max(.001,length(localPos.xz));
  let barrel=(1.-smoothstep(.25,.6,abs(normal.y)))*(1.-smoothstep(4.75,5.1,radius));
  let engine=1.-smoothstep(-33.6,-32.7,y);
  let fin=smoothstep(4.95,5.35,radius)*smoothstep(24.,25.2,y)*(1.-smoothstep(29.2,30.2,y));
  let aft=.35*climb+.13*fall+.38*brake;
  let lower=aft*exp(-max(0.,y+32.6)/(1.7+7.6*aft));
  let upper=.62*stage*exp(-max(0.,33.2-y)/(.8+2.8*stage));
  let flank=smoothstep(-.1,.92,-localPos.x/radius)*mix(.42,1.,1.-smoothstep(-28.,18.,y));
  let windward=.4*fall*flank*(1.-.6*engine);
  let exposure=max(max(lower,upper),windward)+.28*min(max(lower,upper),windward)+.18*fin*fall;
  if(exposure<.025){return rgb;}

  let world=f.booster+f.lateral*localPos.x+f.axis*y+cross(f.lateral,f.axis)*localPos.z;
  let footprint=2.*f.lens*distance(world,f.eye)/(f.height*max(.3,incidence));
  let broad=heatGrain(vec3f(localPos.x*.57,y*.105,localPos.z*.57)+vec3f(7.3,21.7,13.1));
  let bend=(broad.zw-.5)*.8;
  let streak=heatGrain(vec3f(localPos.x*2.7+bend.x,y*.13,localPos.z*2.7+bend.y)+vec3f(31.4,5.2,17.8));
  var fray=vec2f(.5);
  let near=1.-smoothstep(.022,.075,footprint);
  if(near>0.){
    fray=mix(fray,field(vec3f(localPos.x*10.7,y*1.35,localPos.z*10.7)+streak.xyz).xw,near);
  }
  let strands=mix(vec4f(.5),streak,1.-smoothstep(.12,.36,footprint));

  let course=(y+.02)/1.8;
  let plate=fract(floor(course)*.618034)-.5;
  let bead=abs(fract(course+.5)-.5)*1.8;
  let width=max(.085,footprint);
  let weld=barrel*(.085/width)*exp(-bead*bead/(width*width));

  let pattern=.42*broad.x+.46*strands.y+.12*fray.x-.5;
  let source=max(lower,upper)+.36*windward+.1*fin*fall;
  let deposit=1.22*source+2.15*pattern+.09*plate*barrel-.43;
  let soot=smoothstep(.0,.36,deposit)*smoothstep(.025,.22,exposure);
  let halo=smoothstep(-.19,.06,deposit)*(1.-soot);
  let gate=smoothstep(.025,.24,exposure);
  let island=mix(.16,1.,smoothstep(.36,.64,.7*broad.y+.3*strands.z+.16*(exposure-.3)));
  let film=1.18*exposure+.86*(broad.z-.5)+.36*(strands.w-.5)+.09*(fray.y-.5);
  let grazing=1.-saturate(incidence);
  let heat=film+.12*plate*barrel+.17*weld-.08*grazing;
  let restraint=1.-.56*engine-.25*fin;
  let tint=mix(vec3f(1.),heatPatina(heat),gate*restraint*min(1.,.86*island+.3*weld));

  let luma=dot(rgb,vec3f(.2126,.7152,.0722));
  let gleam=smoothstep(.54,.94,luma);
  let readable=mix(.5,1.,smoothstep(.02,.17,luma));
  let ash=vec3f(luma)*vec3f(.83,.81,.78);
  let metal=mix(rgb*tint,ash,.2*halo*gate*restraint);
  let coat=.79*soot*readable*restraint*(1.-.32*gleam)*(1.-.3*grazing*grazing*grazing);
  let carbon=rgb*vec3f(.27,.25,.235)+luma*luma*vec3f(.075,.08,.088);
  return saturate(mix(metal,carbon,coat));
}
`;
