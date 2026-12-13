#version 300 es
precision highp float;
uniform vec2 res, pan;
uniform float z,time;
out vec2 uv;
flat out float seed;
flat out float lum;
flat out float scale;
float hash(float v){return fract(sin(v*77.89)*4174.71);}
void main(){
  float i=float(gl_VertexID/6)+.5;
  int corner=gl_VertexID%6;
  vec2 q=vec2(corner==1||corner==4||corner==5?1.:-1.,corner==2||corner==3||corner==5?1.:-1.);
  seed=hash(i+70.);
  float a=seed*6.28+.07*time+z*2.;
  float t=hash(i);
  float near=pow(hash(i+42.),4.);
  vec2 p=vec2(-.535+.48*t,-.36+.185*t+(.24-.16*t)*(hash(i+15.)-.5));
  float radius=.00045+near*.0046;
  if(i<1.){p=vec2(-.428,-.284);radius=.032;near=1.;}
  else if(i<2.){p=vec2(-.308,-.217);radius=.014;near=.86;}
  else if(i<3.){p=vec2(-.359,-.325);radius=.008;near=.60;}
  else if(i<4.){p=vec2(-.244,-.253);radius=.011;near=.55;}
  p+=pan*(.002+.021*near)+.002*vec2(sin(i+time*.12),cos(i+time*.16));
  float distance=max(.08,1.-z*(.84+near*1.38));
  float width=min(res.x,res.y*1.85);
  p.y*=min(1.05,res.y/width*1.29);
  p.y-=max(.0,res.y/res.x-1.)*.095;
  p=p*res/distance;
  scale=radius*width/distance;
  gl_Position=vec4((p+q*scale)*2./res,0,1);
  uv=mat2(cos(a),-sin(a),sin(a),cos(a))*q;
  lum=(.42+.58*hash(i+12.))*(1.-smoothstep(.42,.85,z));
}
