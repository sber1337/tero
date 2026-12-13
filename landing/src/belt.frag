#version 300 es
precision highp float;
uniform sampler2D relief;
in vec2 uv;
flat in float seed;
flat in float lum;
flat in float scale;
out vec4 frag;
void main(){
  vec2 p=uv*vec2(1.12,1.48+seed*.5);
  vec2 v=p*.017+vec2(seed,.36+seed*.25);
  float h=textureLod(relief,v,.24).r;
  float g=textureLod(relief,v*3.,.5).r;
  float d=max(max(abs(p.x)*.91,abs(p.y)*.87),length(p)*.83)+.06*sin(8.*p.y+seed*62.)+.06*sin(5.*p.x)+.16*(h-.55);
  float z=sqrt(max(0.,.66-d*d))+.145*h+.045*g;
  vec3 n=normalize(vec3(-dFdx(z)*scale,-dFdy(z)*scale,1.));
  float a=(1.-smoothstep(.73,.73+.8/scale,d))*lum;
  float sun=pow(max(0.,dot(n,normalize(vec3(1.,.51,-.47)))),1.75);
  float bounce=max(0.,dot(n,normalize(vec3(-.6,.68,.0))));
  vec3 c=vec3(.017,.017,.024)+(.5+h)*(.16*vec3(.57,.61,.74)*bounce+vec3(1.,.72,.5)*sun);
  frag=vec4(c*a,a);
}
