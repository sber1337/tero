#version 300 es
precision highp float;
uniform vec2 res, pan;
uniform float z;
uniform sampler2D sky;
out vec4 frag;
float hash(vec2 p) {
  vec3 a=fract(vec3(p.xyx)*vec3(.1031,.103,.0973));
  a+=dot(a,a.yzx+33.33);
  return fract((a.x+a.y)*a.z);
}
void main(){
  vec2 uv=gl_FragCoord.xy/res;
  vec2 p=(uv-.5)*vec2(res.x/res.y,-1.);
  float a=.50+.24*sin(.94*z);
  mat2 r=mat2(cos(a),-sin(a),sin(a),cos(a));
  vec2 q=r*(p-pan*.006)*(.86+.14*cos(z*2.7));
  q+=vec2(.34-.15*z,.075+.22*sin(z*1.6));
  vec3 neb=texture(sky,vec2(.5)+q*vec2(.29,.50)).rgb;
  vec3 gas=texture(sky,vec2(.47,.52)+vec2(q.x*.19,-.19*q.y+.15*q.x)).rgb;
  float l=dot(neb,vec3(.42,.4,.18));
  float d=dot(gas,vec3(.42,.4,.18));
  vec3 cool=vec3(.23,.36,.5);
  vec3 warm=vec3(.65,.39,.245);
  vec3 hue=mix(cool,warm,smoothstep(-.35,.72,p.x+.45*sin(z)));
  vec3 c=vec3(.008,.013,.022)+hue*(pow(l,1.48)*.96+pow(d,1.9)*.39);
  c+=mix(cool,warm,uv.x)*.026;
  c*=mix(1.,.52,smoothstep(.22,.74,length(uv-.5)));
  c+=(hash(gl_FragCoord.xy)-.5)*.022;
  frag=vec4(c,1.);
}
