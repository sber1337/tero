#version 300 es
precision highp float;
uniform vec2 res, center;
uniform vec3 tint, light;
uniform float radius, tilt, turn, strength, flare;
uniform int kind;
uniform sampler2D surface, relief;
out vec4 frag;
mat2 rot(float a){return mat2(cos(a),sin(a),-sin(a),cos(a));}
float sat(float v){return clamp(v,0.,1.);}
float hash(vec2 p){
  vec3 a=fract(vec3(p.xyx)*.1031);
  a+=dot(a,a.yzx+33.33);
  return fract((a.x+a.y)*a.z);
}
void main() {
  vec2 pos=vec2(gl_FragCoord.x,res.y-gl_FragCoord.y)/res.y;
  vec2 u=(pos-center)/radius;
  vec2 p=rot(-tilt)*u;
  float r=length(p);
  float aa=1./(res.y*radius);
  vec3 L=normalize(light);
  vec2 sun=normalize(L.xy);
  float side=max(0.,dot(normalize(u),sun));
  float shining=pow(side,6.);
  float halo=abs(r-1.);
  float edge=smoothstep(-aa,aa,1.-r);
  float lava=kind==1?1.:0.;
  float haze=.05+.95*shining;
  vec3 rim=mix(tint,vec3(1.,.95,.85),.72);
  float height=kind==2?.25:1.;
  vec3 scattering=tint*(.27*exp(-halo*12./height)+.52*exp(-halo*78./height))
    +rim*(.85*exp(-halo*420./height));
  vec3 color=scattering*haze*(1.-edge);
  float alpha=edge;
  if(r<1.+aa){
    vec3 n=vec3(u,sqrt(max(0.,1.-r*r)));
    vec2 st=vec2(atan(p.x,n.z)/6.2831853+turn,asin(clamp(p.y,-1.,1.))/3.141593+.5);
    vec3 land=texture(surface,st).rgb;
    float detail=0.;
    if(kind==1||kind==2){
      vec3 dust=texture(relief,rot(.28)*st*1.69-vec2(.14,.46)).rgb;
      float fine=texture(relief,vec2(st.x*6.4, .19+.6*abs(fract(st.y*3.1)*2.-1.))).g;
      detail=(dust.r-.53)*.72+(fine-.53)*.74;
      if(kind==1) {
        land=mix(land,vec3(land.r),.25)*vec3(1.11,.86,.72);
        land*=clamp(1.+detail*1.26,.38,1.62);
        land=pow(land,vec3(1.38));
      }else land=pow(land,vec3(1.74))*vec3(1.13,1.17,1.24)*(1.+detail*.7);
    }
    if(kind==3){
      float clouds=texture(relief,st*1.8).r;
      land=mix(land,vec3(.92),smoothstep(.59,.83,clouds)*.77);
    }
    float lambert=dot(n,L);
    float diffuse=pow(sat(lambert+detail*.18),.76);
    float ambient=(.025+.055*shining)*(.6+.4*n.z);
    vec3 lit=land*(ambient+diffuse*1.84);
    if(kind==1) lit+=vec3(.75,.20,.055)*diffuse*land.r*.42;
    lit+=tint*vec3(.88,.77,.71)*pow(1.-n.z,3.)*pow(side,2.)*.55;
    lit+=rim*pow(1.-n.z,11.)*haze;
    lit+=vec3(.008,.009,.012);
    color+=lit*edge;
  }
  if(kind==4){
    // Intersect the viewing ray with the tilted ring plane. Half the orbit lies behind the planet.
    float depth=.235;
    vec2 ring=vec2(p.x,p.y/depth);
    float d=length(ring);
    if(d>1.16 && d<2.22 && (p.y>0.||r>=1.)){
      float a=texture(relief,vec2(d*.015,.42)).g;
      a=(.62+.36*a+.11*sin(d*112.)+.08*sin(d*483.)*(1.-smoothstep(.002,.006,fwidth(d)))+.12*sin(d*63.));
      a*=smoothstep(1.17,1.25,d)*(1.-smoothstep(2.15,2.2,d));
      if(d<1.46) a*=.29;
      if(d>1.77 && d<1.85) a*=.09;
      if(abs(d-2.06)<.01||abs(d-1.52)<.006) a*=.27;
      vec3 v=vec3(u,ring.y*.972);
      float shadow=dot(L,v)<0.?smoothstep(.91,1.06,length(cross(L,v))):1.;
      vec3 rings=mix(vec3(.045),vec3(.85,.76,.64),shadow)*a;
      color=color*(1.-a)+rings*a;
      alpha+=a*(1.-alpha);
    }
  }
  vec2 delta=(u-sun)*radius;
  delta=rot(.035)*delta;
  float dist=length(delta);
  float rays=.92+.08*sin(atan(delta.y,delta.x)*22.);
  vec3 gold=vec3(1.,.51,.21);
  color+=flare*(gold*rays*(.17*exp(-dist*3.8)+.53*exp(-dist*13.)+.91*exp(-dist*48.))
    +vec3(1.,.86,.62)*2.5*exp(-dist*118.)
    +gold*(.18*exp(-abs(delta.y)*180.)+.17*exp(-abs(delta.y)*1100.))*exp(-abs(delta.x)*5.));
  color+=(hash(gl_FragCoord.xy)-.5)*.019*alpha;
  frag=vec4(color,alpha)*strength;
}
