export const coast = `
@group(0) @binding(5) var flats: texture_2d<f32>;

const calm=array<vec3f,6>(
  vec3f(15.,320.,.1), vec3f(-30.,190.,.12), vec3f(50.,120.,.15),
  vec3f(-65.,80.,.15), vec3f(100.,56.,.12), vec3f(-10.,48.,.1)
);

fn surfaceNormal(xz:vec2f,cell:f32,fetch:f32)->vec3f{
  var slope=vec2f(0.);
  var fold=vec3f(0.);
  for(var i=0;i<6;i++){
    let wave=calm[i];
    let a=radians(wave.x)+2.83;
    let dir=vec2f(cos(a),sin(a));
    let length=wave.y*.116;
    let k=6.283185/length;
    let phase=k*dot(dir,xz)-sqrt(9.81*k)*f.time;
    let fade=saturate(length/(3.*cell)-1.);
    let steepness=wave.z*fade*fetch;
    slope+=steepness*cos(phase)*dir;
    fold+=steepness*sin(phase)*vec3f(dir.x*dir.x,dir.x*dir.y,dir.y*dir.y);
  }
  let tangent=vec3f(1.-fold.x,slope.x,-fold.y);
  let across=vec3f(-fold.y,slope.y,1.-fold.z);
  return normalize(cross(across,tangent));
}

fn tidalFlat(source:vec3f,position:vec3f)->vec3f{
  let uv=(position.xz+vec2f(4300.,-240.))/vec2f(2160.,1620.);
  let view=f.eye-position;
  let range=length(view);
  let sight=view/range;
  let cell=max(.12,2.*range*f.lens/(f.height*max(.1,sight.y)));
  let st=(vec2f(sight.x,sight.z)/vec2f(2160.,1620.))*min(1.25,.29*cell);
  let map=.5*textureSampleLevel(flats,repeatSampler,uv,0.).rgb
    +.25*textureSampleLevel(flats,repeatSampler,uv+st,0.).rgb
    +.25*textureSampleLevel(flats,repeatSampler,uv-st,0.).rgb;
  let clarity=1.+clamp((map.r-.5)*1.26,-.58,.52)*(1.-smoothstep(1.24,5.1,cell));
  var land=source*clarity;
  if(map.b<.01){return land;}
  let xz=position.xz;
  let shore=min(uv,vec2f(1.)-uv);
  let boundary=field(vec3f(xz*.012,0.)).y;
  let margin=min(shore.x,shore.y)*1.18;
  let bank=smoothstep(.008,.33,margin*(.81+.67*boundary));
  let eddy=field(vec3f(xz*.062,.07*f.time)).zw;
  let grain=field(vec3f(xz*.85+vec2f(.52,-.8)*f.time,2.41)).xy-.5;
  let amount=.068+.12*eddy.x+.035*eddy.y;
  let wind=field(vec3f(xz*.032,.038*f.time)).xy-.5;
  let gust=field(vec3f(xz*.134+vec2f(.13,-.19)*f.time,2.1)).yz-.5;
  let normal=surfaceNormal(xz+24.*wind+8.8*(eddy-.5)+3.3*gust,cell,map.b*amount);
  let n=normalize(normal+vec3f(gust.x,0.,gust.y)*.045+vec3f(grain.x,0.,grain.y)*(.039*(1.-smoothstep(.21,1.3,cell))));
  let light=normalize(f.sun.xyz);
  let glitter=pow(saturate(dot(normalize(sight+light),n)),227.);
  let facing=saturate(dot(sight,n));
  let fresnel=.024+.976*pow(1.-facing,5.);
  let skyHeight=saturate(reflect(-sight,n).y);
  let sky=mix(vec3f(.44,.528,.612),vec3f(.16,.252,.32),sqrt(skyHeight));
  let sediment=mix(vec3f(.067,.132,.128),vec3f(.211,.198,.116),smoothstep(.12,.215,source.g));
  let diffuse=.74+.26*dot(n,light);
  let lagoon=mix(.57*land+.43*sediment,sky,.23+fresnel*.67)*diffuse;
  let ripple=.096*dot(n.xz,light.xz);
  let sunFlash=vec3f(1.,.83,.58)*glitter*.27;
  return mix(land,lagoon+sunFlash+vec3f(ripple),bank*smoothstep(.02,.98,map.b));
}
`;
