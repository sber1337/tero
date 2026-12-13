#version 300 es
precision highp float;
uniform vec2 res,pan;
uniform float z,time,speed;
out vec2 uv;
out vec3 glow;
float rand(float v){return fract(sin(v*31.351)*43758.546);}
void main(){
  float i=float(gl_VertexID/6)+.5;
  int corner=gl_VertexID%6;
  uv=vec2(corner==1||corner==4||corner==5?1.:-1.,corner==2||corner==3||corner==5?1.:-1.);
  float depth=fract(rand(i+6.)-.35*z);
  float size=rand(i+25.);
  vec2 p=vec2(rand(i),rand(i+77.))-.5;
  p=p*vec2(2.5,1.7)+pan*.008;
  p/=depth+.02;
  float trail=min(.075,abs(speed)*.002)*length(p)/(.1+depth);
  float lum=pow(size,10.);
  float scale=(1.+lum*4.)*(.85+.22/(depth+.1))*max(res.y/940.,.8);
  vec2 direction=normalize(p);
  vec2 point=direction*uv.x*(scale+trail*res.y)+vec2(-direction.y,direction.x)*uv.y*scale;
  gl_Position=vec4((p*res.y+point)*2./res,0,1);
  float light=(.3+lum*.96)*(.87+.16*sin(i*10.+time*(.8+size)));
  glow=mix(vec3(.66,.8,1.),vec3(1.,.83,.63),rand(i+1.))*light*smoothstep(0.,.16,depth)*(1.-smoothstep(.84,1.,depth));
}
