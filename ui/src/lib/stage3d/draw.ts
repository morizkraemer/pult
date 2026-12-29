// 3D window: the drawing, plain WebGL 2. Three passes: the stage and
// the fixture bodies lit by the lamps, the beams in the haze at half size,
// then both together on the canvas. Knows nothing of the page, so the same
// code runs in a worker (normal) or on the page (browsers that can't).

import { cross, dot, eyeOf, lens, type Camera, type V3 } from './geo';
import type { TypeBody } from './body';
import { Feed, Playout } from './feed';
import type { Aim, Beam, Body, Light, MeshPart, Rig } from './rig';

const MAX_LIGHTS = 96, MAX_BEAMS = 256, MAX_BODIES = 1024;
/** Gobo pictures: how many, and how many pixels wide. */
const MAX_GOBOS = 64;
export const GOBO_SIZE = 128;

// Light through up to two gobos: g = picture and turn, twice; no picture = -1.
const GOBO = `uniform lowp sampler2DArray gobos;
float gobo(vec2 p,vec4 g,float lod){ float s=1.;
  if(g.x>=0.){ float c=cos(g.y),d=sin(g.y); s*=textureLod(gobos,vec3(mat2(c,d,-d,c)*p*.5+.5,g.x),lod).r; }
  if(g.z>=0.){ float c=cos(g.w),d=sin(g.w); s*=textureLod(gobos,vec3(mat2(c,d,-d,c)*p*.5+.5,g.z),lod).r; }
  return s; }`;

const SCENE_VS = `#version 300 es
layout(location=0) in vec3 p; layout(location=1) in vec3 n;
layout(location=2) in vec4 m0; layout(location=3) in vec4 m1; layout(location=4) in vec4 m2;
layout(location=5) in vec3 size; layout(location=6) in vec3 color; layout(location=7) in vec3 glow;
uniform mat4 vp; out vec3 wp; out vec3 wn; flat out vec3 col; flat out vec3 em;
void main(){ vec3 q=p*size; wp=vec3(dot(m0,vec4(q,1.)),dot(m1,vec4(q,1.)),dot(m2,vec4(q,1.)));
  vec3 k=n/size; wn=normalize(vec3(dot(m0.xyz,k),dot(m1.xyz,k),dot(m2.xyz,k)));
  col=color; em=glow; gl_Position=vp*vec4(wp,1.); }`;

// Lights: 6 texels each: position + tan, direction + flux, colour + lens, axis + half length, gobo x + softness, gobos.
const SCENE_FS = `#version 300 es
precision highp float; precision highp sampler2D;
in vec3 wp; in vec3 wn; flat in vec3 col; flat in vec3 em;
uniform sampler2D lights; uniform int count; uniform vec3 eye; uniform float room, spot; out vec4 o;
${GOBO}
void main(){ vec3 n=normalize(wn); if(dot(n,eye-wp)<0.) n=-n;
  vec3 sum=vec3(0.);
  for(int i=0;i<count;i++){
    vec4 a=texelFetch(lights,ivec2(0,i),0), b=texelFetch(lights,ivec2(1,i),0), c=texelFetch(lights,ivec2(2,i),0), d=texelFetch(lights,ivec2(3,i),0);
    vec3 at=a.xyz+d.xyz*clamp(dot(wp-a.xyz,d.xyz),-d.w,d.w);
    vec3 v=wp-at; float z=dot(v,b.xyz); if(z<=0.) continue;
    float dist2=dot(v,v), R=c.w+z*a.w, rho2=max(0.,dist2-z*z)/(R*R); if(rho2>=1.) continue;
    float edge=1.-rho2; edge*=edge;
    vec4 g=texelFetch(lights,ivec2(5,i),0);
    if(g.x>=0.||g.z>=0.){ vec4 x=texelFetch(lights,ivec2(4,i),0);
      edge=mix(smoothstep(1.,.85,rho2)*.7,edge,x.w)*gobo(vec2(dot(v,x.xyz),dot(v,cross(b.xyz,x.xyz)))/R,g,x.w*5.5); }
    float lam=max(0.,dot(n,-v)*inversesqrt(dist2)); lam=lam*.85+.15*step(.001,lam);
    sum+=c.rgb*(b.w*edge*lam*2.2/(R*R+.25)); }
  sum=sum*spot+vec3(.03,.033,.042)*room*(.6+.4*n.y);
  o=vec4(col*sum+em,1.); }`;

const BEAM_VS = `#version 300 es
layout(location=0) in vec2 p; /* angle 0..1, end 0/1 (2 = cap centre) */
layout(location=2) in vec4 a; layout(location=3) in vec4 b; layout(location=4) in vec4 c; layout(location=5) in float len; layout(location=6) in vec4 x; layout(location=7) in vec4 g;
uniform mat4 vp; uniform vec3 eye;
flat out vec3 A; flat out vec3 D; flat out vec3 col; flat out vec4 k; flat out vec4 X; flat out vec4 G; out vec3 wp;
void main(){ X=x; G=g; D=b.xyz; vec3 u=normalize(abs(D.y)<.9?cross(D,vec3(0,1,0)):cross(D,vec3(1,0,0))), w=cross(D,u);
  float z=p.y>0.5&&p.y<1.5||p.y>2.5?len:0., R=(c.w+z*a.w)*1.09*(p.y>1.5?0.:1.);
  float t=p.x*6.2831853; wp=a.xyz+D*z+(u*cos(t)+w*sin(t))*R; A=a.xyz; col=c.rgb; k=vec4(c.w,a.w,len,b.w); gl_Position=vp*vec4(wp,1.); }`;

// Works out the stretch of the view ray inside the cone and adds up the lit
// haze on it. The back of the cone is drawn, so it also works from inside.
const BEAM_FS = `#version 300 es
precision highp float; precision highp sampler2D;
flat in vec3 A; flat in vec3 D; flat in vec3 col; flat in vec4 k; flat in vec4 X; flat in vec4 G; in vec3 wp;
uniform vec3 eye, fwd; uniform sampler2D depth; uniform vec2 nf; uniform float haze; out vec4 o;
${GOBO}
void main(){ vec3 d=normalize(wp-eye);
  ivec2 px=ivec2(gl_FragCoord.xy)*2; float zb=texelFetch(depth,min(px,textureSize(depth,0)-1),0).r*2.-1.;
  float lin=2.*nf.x*nf.y/(nf.y+nf.x-zb*(nf.y-nf.x));
  float t0=0., t1=lin/dot(d,fwd);
  vec3 q=eye-A; float dz=dot(d,D), oz=dot(q,D);
  if(abs(dz)>1e-5){ float x=-oz/dz, y=(k.z-oz)/dz; t0=max(t0,min(x,y)); t1=min(t1,max(x,y)); } else if(oz<0.||oz>k.z) discard;
  /* radius^2 at depth z = (k.x + z*k.y)^2 */
  float r0=k.x+oz*k.y, r1=dz*k.y; vec3 pd=d-D*dz, pq=q-D*oz;
  float a=dot(pd,pd)-r1*r1, b=dot(pd,pq)-r0*r1, c=dot(pq,pq)-r0*r0, h=b*b-a*c;
  if(a>1e-7){ if(h<=0.) discard; h=sqrt(h); t0=max(t0,(-b-h)/a); t1=min(t1,(-b+h)/a); }
  else if(a<-1e-7&&h>0.){ h=sqrt(h); float lo=(-b+h)/a, hi=(-b-h)/a; if(dz>0.) t0=max(t0,hi); else t1=min(t1,lo); }
  if(t1<=t0) discard;
  bool pic=G.x>=0.||G.z>=0.; int n=pic?24:6; vec3 Y=cross(D,X.xyz);
  float sum=0., st=(t1-t0)/float(n);
  for(int i=0;i<n;i++){ float t=t0+(float(i)+.5)*st; vec3 v=q+d*t; float z=dot(v,D), R=k.x+z*k.y;
    float e=max(0.,1.-max(0.,dot(v,v)-z*z)/(R*R)); float soft=smoothstep(0.,.35,1.-z/k.z);
    e*=e; if(pic) e=mix(smoothstep(0.,.15,sqrt(e))*.7,e,X.w)*gobo(vec2(dot(v,X.xyz),dot(v,Y))/R,G,1.5+X.w*4.);
    sum+=e*soft*exp(-z*.06)/((R+.05)*(R+.05)); }
  float phase=.7+.6*pow(max(0.,dot(d,-D)),4.);
  o=vec4(col*(sum*st*k.w*phase*haze),1.); }`;

const FULL_VS = `#version 300 es
void main(){ gl_Position=vec4(vec2((gl_VertexID<<1)&2,gl_VertexID&2)*2.-1.,0.,1.); }`;
const OUT_FS = `#version 300 es
precision highp float; uniform sampler2D scene, beams; uniform vec2 res; out vec4 o;
void main(){ vec2 uv=gl_FragCoord.xy/res; vec3 c=texture(scene,uv).rgb+texture(beams,uv).rgb;
  float m=max(c.r,max(c.g,c.b)); c+=max(0.,m-1.2)*.12; c=pow(1.-exp(-c*1.25),vec3(1./2.2));
  float n=fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715)))); o=vec4(c+(n-.5)/255.,1.); }`;

const BEAM_IN = [4, 4, 4, 1, 4, 4];
type Any = HTMLCanvasElement | OffscreenCanvas;

export class Draw {
  private gl!: WebGL2RenderingContext;
  private scene!: WebGLProgram; private beam!: WebGLProgram; private out!: WebGLProgram;
  private u: Record<string, WebGLUniformLocation | null> = {};
  private boxVao!: WebGLVertexArrayObject; private cylVao!: WebGLVertexArrayObject; private beamVao!: WebGLVertexArrayObject; private none!: WebGLVertexArrayObject;
  private boxN = 0; private cylN = 0; private beamN = 0;
  private bodyBuf!: WebGLBuffer; private beamBuf!: WebGLBuffer; private lightTex!: WebGLTexture;
  private bodies = new Float32Array(MAX_BODIES * 21); private beams = new Float32Array(MAX_BEAMS * 21); private lights = new Float32Array(MAX_LIGHTS * 24);
  private sceneFb!: WebGLFramebuffer; private beamFb!: WebGLFramebuffer;
  private tex: WebGLTexture[] = [];
  private w = 0; private h = 0; private hdr = true;
  /** Real bodies: the triangles, and one drawable per part. */
  private meshes = new Map<string, { corners: number[]; data: Float32Array; vaos: WebGLVertexArrayObject[] }>();
  /** Gobo pictures: their place in the texture, and the pixels for when the graphics card forgets. */
  private gobos = new Map<string, { at: number; data: Uint8Array }>();
  private goboTex!: WebGLTexture;
  cam: Camera = { yaw: 0, pitch: 8, dist: 13, target: [0, 2, 0] };
  /** A 1 m grid on the floor, outside Setup too (Setup always has it). */
  grid = false;
  /** Setup: work light, the grid, and the picked stage object lit up. */
  setup: { on: boolean; object: number | null } = { on: false, object: null };
  /** How bright (1 = normal): beams in the haze, light on surfaces, the room. */
  light = { beam: 1, spot: 1, room: 3 };
  /** Pictures a second at most; 0 = as many as the screen shows. */
  cap = 0;
  visible = true;
  dirty = true;
  /** The DMX that goes out, frame by frame. */
  readonly playout = new Playout();
  readonly feed = new Feed(this.playout);
  private raf = 0; private last = 0;
  private lost = false;

  constructor(private canvas: Any, private rig: Rig) {
    canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); this.lost = true; });
    canvas.addEventListener('webglcontextrestored', () => { this.lost = false; this.w = 0; this.init(); this.dirty = true; });
    this.init();
    const loop = (t: number) => { this.raf = requestAnimationFrame(loop); this.tick(t); };
    this.raf = requestAnimationFrame(loop);
  }

  stop() { this.feed.open(null); cancelAnimationFrame(this.raf); this.gl.getExtension('WEBGL_lose_context')?.loseContext(); }

  private program(vs: string, fs: string) {
    const gl = this.gl, p = gl.createProgram()!;
    for (const [t, s] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) {
      const x = gl.createShader(t)!; gl.shaderSource(x, s); gl.compileShader(x); gl.attachShader(p, x);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost())
      throw new Error(gl.getProgramInfoLog(p) || gl.getAttachedShaders(p)!.map((s) => gl.getShaderInfoLog(s)).join('\n'));
    return p;
  }

  private init() {
    const gl = this.canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'high-performance' }) as WebGL2RenderingContext | null;
    if (!gl) throw new Error('no WebGL 2');
    this.gl = gl;
    this.hdr = !!(gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'));
    this.scene = this.program(SCENE_VS, SCENE_FS); this.beam = this.program(BEAM_VS, BEAM_FS); this.out = this.program(FULL_VS, OUT_FS);
    this.u = {};
    for (const [k, p, names] of [['s', this.scene, ['vp', 'lights', 'count', 'eye', 'room', 'spot', 'gobos']], ['b', this.beam, ['vp', 'eye', 'fwd', 'depth', 'nf', 'haze', 'gobos']], ['o', this.out, ['scene', 'beams', 'res']]] as const)
      for (const n of names) this.u[k + n] = gl.getUniformLocation(p, n);
    this.bodyBuf = gl.createBuffer()!; this.beamBuf = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.bodyBuf); gl.bufferData(gl.ARRAY_BUFFER, this.bodies.byteLength, gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.beamBuf); gl.bufferData(gl.ARRAY_BUFFER, this.beams.byteLength, gl.DYNAMIC_DRAW);
    const box = boxMesh(), cyl = cylinderMesh(20), cone = coneMesh(20);
    this.boxN = box.length / 6; this.cylN = cyl.length / 6; this.beamN = cone.length / 2;
    this.boxVao = this.vao(box, 3); this.cylVao = this.vao(cyl, 3); this.beamVao = this.vao(cone, 2); this.none = gl.createVertexArray()!;
    for (const m of this.meshes.values()) m.vaos = this.partsOf(m.corners, m.data);
    this.lightTex = this.texture(gl.RGBA32F, 6, MAX_LIGHTS, gl.RGBA, gl.FLOAT, gl.NEAREST);
    this.goboTex = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.goboTex);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, Math.log2(GOBO_SIZE) + 1, gl.R8, GOBO_SIZE, GOBO_SIZE, MAX_GOBOS);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D_ARRAY, k, gl.CLAMP_TO_EDGE);
    gl.activeTexture(gl.TEXTURE0);
    this.fillGobos([...this.gobos.values()]);
    this.sceneFb = gl.createFramebuffer()!; this.beamFb = gl.createFramebuffer()!; this.tex = [];
  }

  private vao(mesh: Float32Array, dims: 2 | 3) {
    const gl = this.gl, v = gl.createVertexArray()!;
    gl.bindVertexArray(v);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()!); gl.bufferData(gl.ARRAY_BUFFER, mesh, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, dims, gl.FLOAT, false, dims === 3 ? 24 : 8, 0);
    if (dims === 3) { gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 24, 12); }
    for (const [i] of (dims === 3 ? [4, 4, 4, 3, 3, 3] : BEAM_IN).entries()) { gl.enableVertexAttribArray(2 + i); gl.vertexAttribDivisor(2 + i, 1); }
    gl.bindVertexArray(null);
    return v;
  }
  /** Points the per-object inputs of the bound VAO at item `from` of a buffer. */
  private instances(buf: WebGLBuffer, sizes: number[], from: number) {
    const gl = this.gl, stride = sizes.reduce((a, b) => a + b, 0) * 4;
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    let at = from * stride;
    sizes.forEach((n, i) => { gl.vertexAttribPointer(2 + i, n, gl.FLOAT, false, stride, at); at += n * 4; });
  }
  private texture(format: number, w: number, h: number, layout: number, type: number, filter: number) {
    const gl = this.gl, t = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, format, w, h, 0, layout, type, null);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, filter], [gl.TEXTURE_MAG_FILTER, filter], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    return t;
  }

  /** A fixture type's real body, drawn from now on for `key`. */
  addBody(key: string, b: TypeBody, data: Float32Array) {
    this.meshes.set(key, { corners: b.corners, data, vaos: this.partsOf(b.corners, data) });
    this.dirty = true;
  }
  private partsOf(corners: number[], data: Float32Array) {
    let at = 0;
    return corners.map((n) => { const v = this.vao(data.subarray(at * 6, (at + n) * 6), 3); at += n; return v; });
  }

  /** A gobo picture: GOBO_SIZE x GOBO_SIZE bytes, 255 = light gets through. */
  addGobo(key: string, data: Uint8Array) {
    if (this.gobos.has(key) || this.gobos.size >= MAX_GOBOS) return;
    const g = { at: this.gobos.size, data };
    this.gobos.set(key, g); this.fillGobos([g]);
  }
  private fillGobos(gs: { at: number; data: Uint8Array }[]) {
    if (!gs.length) return;
    const gl = this.gl;
    gl.activeTexture(gl.TEXTURE2);
    for (const g of gs) gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, g.at, GOBO_SIZE, GOBO_SIZE, 1, gl.RED, gl.UNSIGNED_BYTE, g.data);
    gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
    gl.activeTexture(gl.TEXTURE0);
  }
  /** Gobo x + softness, then the two pictures and turns. */
  private goboOf(b: Beam): number[] {
    const s = b.gobo?.slots.flatMap(({ key, turn }) => { const g = this.gobos.get(key); return g ? [g.at, turn] : []; }) ?? [];
    return [...b.side, b.gobo?.blur ?? 0, s[0] ?? -1, s[1] ?? 0, s[2] ?? -1, s[3] ?? 0];
  }

  resize(w: number, h: number) {
    w = Math.max(2, Math.round(w)); h = Math.max(2, Math.round(h));
    if (w === this.canvas.width && h === this.canvas.height) return;
    this.canvas.width = w; this.canvas.height = h; this.dirty = true;
  }

  private targets() {
    const gl = this.gl, { width: w, height: h } = this.canvas;
    if (w === this.w && h === this.h) return;
    this.w = w; this.h = h;
    for (const t of this.tex) gl.deleteTexture(t);
    const col = (a: number, b: number) => this.hdr ? this.texture(gl.RGBA16F, a, b, gl.RGBA, gl.HALF_FLOAT, gl.LINEAR) : this.texture(gl.RGBA8, a, b, gl.RGBA, gl.UNSIGNED_BYTE, gl.LINEAR);
    const depth = this.texture(gl.DEPTH_COMPONENT24, w, h, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, gl.NEAREST);
    this.tex = [col(w, h), col(Math.ceil(w / 2), Math.ceil(h / 2)), depth];
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.sceneFb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.tex[0], 0);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, depth, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.beamFb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.tex[1], 0);
  }

  private tick(t: number) {
    if (!this.visible || this.lost || (this.cap && t - this.last < 1000 / this.cap - 3)) return;
    const dmx = this.playout.next(t / 1000);
    if (dmx) { this.rig.setDmx(dmx); this.dirty = true; }
    // Nothing changed: no drawing at all.
    if (this.dirty || this.rig.moving) {
      const dt = Math.min(0.1, (t - this.last) / 1000);
      this.last = t; this.dirty = false;
      this.picture(t / 1000, dt);
    }
  }

  private picture(t: number, dt: number) {
    const gl = this.gl, f = this.rig.frame(t, dt);
    this.targets();
    const { w, h } = this, view = eyeOf(this.cam);
    const { eye, fwd } = view;
    const near = 0.1, far = 80, vp = viewProj(view, w / h, near, far);

    const nl = this.fillLights(f.lights), [boxes, cyls, parts] = this.fillBodies(f.bodies, f.meshes, f.aims, eye), nb = this.light.beam > 0 ? this.fillBeams(f.beams) : 0;
    gl.bindTexture(gl.TEXTURE_2D, this.lightTex);
    if (nl) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 6, nl, gl.RGBA, gl.FLOAT, this.lights);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.bodyBuf); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.bodies, 0, (boxes + cyls + parts.reduce((n, p) => n + p.count, 0)) * 21);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.beamBuf); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.beams, 0, nb * 21);

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.sceneFb); gl.viewport(0, 0, w, h);
    gl.disable(gl.BLEND); gl.disable(gl.CULL_FACE); gl.enable(gl.DEPTH_TEST); gl.depthMask(true);
    gl.clearColor(0.003, 0.003, 0.004, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(this.scene);
    gl.uniformMatrix4fv(this.u.svp, false, vp); gl.uniform1i(this.u.scount, nl); gl.uniform3fv(this.u.seye, eye); gl.uniform1i(this.u.slights, 0); gl.uniform1i(this.u.sgobos, 2);
    // Setup: work light on, so dark fixtures, floors and boxes show.
    gl.uniform1f(this.u.sroom, this.setup.on ? Math.max(9, this.light.room) : this.light.room); gl.uniform1f(this.u.sspot, this.light.spot);
    const sizes = [4, 4, 4, 3, 3, 3];
    gl.bindVertexArray(this.boxVao); this.instances(this.bodyBuf, sizes, 0); gl.drawArraysInstanced(gl.TRIANGLES, 0, this.boxN, boxes);
    gl.bindVertexArray(this.cylVao); this.instances(this.bodyBuf, sizes, boxes); gl.drawArraysInstanced(gl.TRIANGLES, 0, this.cylN, cyls);
    let from = boxes + cyls;
    for (const { key, part, count } of parts) {
      const m = this.meshes.get(key)!;
      gl.bindVertexArray(m.vaos[part]); this.instances(this.bodyBuf, sizes, from); gl.drawArraysInstanced(gl.TRIANGLES, 0, m.corners[part], count);
      from += count;
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.beamFb); gl.viewport(0, 0, Math.ceil(w / 2), Math.ceil(h / 2));
    gl.disable(gl.DEPTH_TEST); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT);
    if (nb) {
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); gl.enable(gl.CULL_FACE); gl.cullFace(gl.FRONT);
      gl.useProgram(this.beam); gl.bindTexture(gl.TEXTURE_2D, this.tex[2]);
      gl.uniformMatrix4fv(this.u.bvp, false, vp); gl.uniform3fv(this.u.beye, eye); gl.uniform3fv(this.u.bfwd, fwd); gl.uniform1i(this.u.bdepth, 0); gl.uniform2f(this.u.bnf, near, far); gl.uniform1f(this.u.bhaze, 0.05 * this.light.beam);
      gl.bindVertexArray(this.beamVao); gl.uniform1i(this.u.bgobos, 2); this.instances(this.beamBuf, BEAM_IN, 0); gl.drawArraysInstanced(gl.TRIANGLES, 0, this.beamN, nb);
      gl.disable(gl.BLEND); gl.disable(gl.CULL_FACE);
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, w, h);
    gl.useProgram(this.out); gl.bindVertexArray(this.none);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.tex[1]); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.tex[0]);
    gl.uniform1i(this.u.oscene, 0); gl.uniform1i(this.u.obeams, 1); gl.uniform2f(this.u.ores, w, h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  private fillLights(ls: Light[]) {
    const n = Math.min(ls.length, MAX_LIGHTS);
    for (let i = 0; i < n; i++) { const l = ls[i]; this.lights.set([...l.pos, l.tan, ...l.dir, l.flux, ...l.color, l.lens, ...l.axis, l.half, ...this.goboOf(l)], i * 24); }
    return n;
  }
  private fillBeams(bs: Beam[]) {
    const n = Math.min(bs.length, MAX_BEAMS);
    for (let i = 0; i < n; i++) {
      const b = bs[i];
      // Down to the floor and no further.
      const len = Math.min(16, b.dir[1] < -0.01 ? (b.pos[1] + 0.5) / -b.dir[1] : 16);
      this.beams.set([...b.pos, b.tan, ...b.dir, b.flux, ...b.color, b.lens, Math.max(0.5, len), ...this.goboOf(b)], i * 21);
    }
    return n;
  }
  /** Boxes first, then cylinders, then the real parts, equal ones together. */
  private fillBodies(bs: Body[], ms: MeshPart[], aims: Aim[], eye: V3): [number, number, { key: string; part: number; count: number }[]] {
    let i = 0;
    const put = (pos: number[], rot: number[][], size: number[], color: number[], glow: number[]) => {
      if (i >= MAX_BODIES) return;
      this.bodies.set([rot[0][0], rot[1][0], rot[2][0], pos[0], rot[0][1], rot[1][1], rot[2][1], pos[1], rot[0][2], rot[1][2], rot[2][2], pos[2], ...size, ...color, ...glow], i++ * 21);
    };
    const flat = [[1, 0, 0], [0, 1, 0], [0, 0, 1]], no = [0, 0, 0];
    // Metre lines a hair above the floor; the middle ones brighter.
    if (this.setup.on || this.grid) for (let k = -10; k <= 10; k++) {
      const c = k ? [0.05, 0.05, 0.055] : [0.16, 0.16, 0.17], t = this.cam.dist * (k ? 0.002 : 0.003);
      put([k, 0.004, 0], flat, [t, 0.004, 20], no, c); put([0, 0.004, k], flat, [20, 0.004, t], no, c);
    }
    // Where fixtures point: down to the floor, or a few metres into the air. Yellow = selected, as on MA3.
    for (const { pos: p, dir: d, selected } of aims) {
      const len = Math.min(16, d[1] < -0.01 ? Math.max(0.3, -p[1] / d[1]) : 6), t = this.cam.dist * 0.0025;
      const x = cross(d, Math.abs(d[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]), n = Math.hypot(...x), u: V3 = [x[0] / n, x[1] / n, x[2] / n];
      put([p[0] + (d[0] * len) / 2, p[1] + (d[1] * len) / 2, p[2] + (d[2] * len) / 2], [u, d, cross(u, d)], [t, len, t], no, selected ? [0.8, 0.6, 0] : [0.35, 0.05, 0.04]);
    }
    for (const o of this.rig.objects) {
      // A ceiling is left out when looking down on the stage.
      if (o.size[1] < 0.3 && o.pos[1] > 2 && eye[1] > o.pos[1]) continue;
      put(o.pos, o.rot, o.size, [0.14, 0.14, 0.145], this.setup.object === o.id ? [0.09, 0.07, 0.005] : no);
    }
    for (const b of bs) if (!b.round) put(b.pos, b.rot, b.size, b.color, b.glow);
    const boxes = i;
    for (const b of bs) if (b.round) put(b.pos, b.rot, b.size, b.color, b.glow);
    const cyls = i - boxes, parts: { key: string; part: number; count: number }[] = [];
    const same = new Map<string, MeshPart[]>();
    for (const m of ms) { const k = m.part + m.key, l = same.get(k); if (l) l.push(m); else same.set(k, [m]); }
    for (const l of same.values()) {
      const was = i;
      for (const m of l) put(m.pos, m.rot, [1, 1, 1], m.color, m.glow);
      if (i > was) parts.push({ key: l[0].key, part: l[0].part, count: i - was });
    }
    return [boxes, cyls, parts];
  }
}

function viewProj({ eye, fwd: f, right: s, up: u }: ReturnType<typeof eyeOf>, aspect: number, near: number, far: number): Float32Array {
  const [x, y] = lens(aspect);
  const a = -(far + near) / (far - near), b = (-2 * far * near) / (far - near);
  const vz = dot(f, eye);
  return new Float32Array([s[0] * x, u[0] * y, -f[0] * a, f[0], s[1] * x, u[1] * y, -f[1] * a, f[1], s[2] * x, u[2] * y, -f[2] * a, f[2], -dot(s, eye) * x, -dot(u, eye) * y, vz * a + b, -vz]);
}

function boxMesh() {
  const o: number[] = [];
  for (let ax = 0; ax < 3; ax++) for (const s of [-1, 1]) {
    const v = (a: number, b: number) => { const p = [0, 0, 0], n = [0, 0, 0]; p[ax] = s / 2; n[ax] = s; p[(ax + 1) % 3] = a / 2; p[(ax + 2) % 3] = b / 2; o.push(...p, ...n); };
    v(-1, -1); v(1, -1); v(1, 1); v(-1, -1); v(1, 1); v(-1, 1);
  }
  return new Float32Array(o);
}
/** Diameter 1 and height 1, standing on y. */
function cylinderMesh(n: number) {
  const o: number[] = [];
  for (let i = 0; i < n; i++) {
    const [a, b] = [i, i + 1].map((k) => [Math.cos((k / n) * 2 * Math.PI), Math.sin((k / n) * 2 * Math.PI)]);
    const v = (p: number[], y: number, r = 0.5) => o.push(p[0] * r, y, p[1] * r, p[0], 0, p[1]);
    v(a, -0.5); v(b, -0.5); v(b, 0.5); v(a, -0.5); v(b, 0.5); v(a, 0.5);
    for (const y of [-0.5, 0.5]) for (const [p, r] of [[a, 0.5], [b, 0.5], [a, 0]] as [number[], number][]) o.push(p[0] * r, y, p[1] * r, 0, Math.sign(y), 0);
  }
  return new Float32Array(o);
}
/** Closed cone: x = angle 0..1; y = 0 lens edge, 1 far edge, 2 lens centre, 3 far centre. Faces outwards. */
function coneMesh(n: number) {
  const o: number[] = [];
  for (let i = 0; i < n; i++) { const a = i / n, b = (i + 1) / n; o.push(a, 0, b, 1, b, 0, a, 0, a, 1, b, 1, a, 0, b, 0, a, 2, a, 1, a, 3, b, 1); }
  return new Float32Array(o);
}
