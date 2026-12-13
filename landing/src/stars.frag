#version 300 es
precision highp float;
in vec2 uv;
in vec3 glow;
out vec4 frag;
void main(){
  float d=dot(uv,uv);
  frag=vec4(glow*(exp(-d*12.)+.095*exp(-d*3.)),1.);
}
