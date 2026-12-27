// 3D window (test): the drawing, plain WebGL 2. Three passes: the stage and
// the fixture bodies lit by the lamps, the beams in the haze at half size,
// then both together on the canvas. Knows nothing of the page, so the same
// code runs in a worker (normal) or on the page (to compare).

import type { Beam, Body, Light, Rig, V3 } from './rig';

const MAX_LIGHTS = 96, MAX_BEAMS = 256, MAX_BODIES = 512;

const SCENE_VS = `#version 300 es
layout(location=0) in vec3 p; layout(location=1) in vec3 n;
layout(location=2) in vec4 m0; layout(location=3) in vec4 m1; layout(location=4) in vec4 m2;
layout(location=5) in vec3 size; layout(location=6) in vec3 color; layout(location=7) in vec3 glow;
uniform mat4 vp; out vec3 wp; out vec3 wn; flat out vec3 col; flat out vec3 em;
void main(){ vec3 q=p*size; wp=vec3(dot(m0,vec4(q,1.)),dot(m1,vec4(q,1.)),dot(m2,vec4(q,1.)));
  vec3 k=n/size; wn=normalize(vec3(dot(m0.xyz,k),dot(m1.xyz,k),dot(m2.xyz,k)));
  col=color; em=glow; gl_Position=vp*vec4(wp,1.); }`;

// Lights: 4 texels each: position + tan, direction + flux, colour + lens, axis + half length.
const SCENE_FS = `#version 300 es
precision highp float; precision highp sampler2D;
in vec3 wp; in vec3 wn; flat in vec3 col; flat in vec3 em;
uniform sampler2D lights; uniform int count; uniform vec3 eye; out vec4 o;
void main(){ vec3 n=normalize(wn); if(dot(n,eye-wp)<0.) n=-n;
  vec3 sum=vec3(.03,.033,.042)*(.6+.4*n.y);
  for(int i=0;i<count;i++){
    vec4 a=texelFetch(lights,ivec2(0,i),0), b=texelFetch(lights,ivec2(1,i),0), c=texelFetch(lights,ivec2(2,i),0), d=texelFetch(lights,ivec2(3,i),0);
    vec3 at=a.xyz+d.xyz*clamp(dot(wp-a.xyz,d.xyz),-d.w,d.w);
    vec3 v=wp-at; float z=dot(v,b.xyz); if(z<=0.) continue;
    float dist2=dot(v,v), R=c.w+z*a.w, rho2=max(0.,dist2-z*z)/(R*R); if(rho2>=1.) continue;
    float edge=1.-rho2; edge*=edge;
    float lam=max(0.,dot(n,-v)*inversesqrt(dist2)); lam=lam*.85+.15*step(.001,lam);
    sum+=c.rgb*(b.w*edge*lam*2.2/(R*R+.25)); }
  o=vec4(col*sum+em,1.); }`;

const BEAM_VS = `#version 300 es
layout(location=0) in vec2 p; /* angle 0..1, end 0/1 (2 = cap centre) */
layout(location=2) in vec4 a; layout(location=3) in vec4 b; layout(location=4) in vec4 c; layout(location=5) in float len;
uniform mat4 vp; uniform vec3 eye;
flat out vec3 A; flat out vec3 D; flat out vec3 col; flat out vec4 k; out vec3 wp;
void main(){ D=b.xyz; vec3 u=normalize(abs(D.y)<.9?cross(D,vec3(0,1,0)):cross(D,vec3(1,0,0))), w=cross(D,u);
  float z=p.y>0.5&&p.y<1.5||p.y>2.5?len:0., R=(c.w+z*a.w)*1.09*(p.y>1.5?0.:1.);
  float t=p.x*6.2831853; wp=a.xyz+D*z+(u*cos(t)+w*sin(t))*R; A=a.xyz; col=c.rgb; k=vec4(c.w,a.w,len,b.w); gl_Position=vp*vec4(wp,1.); }`;

// Works out the stretch of the view ray inside the cone and adds up the lit
// haze on it. The back of the cone is drawn, so it also works from inside.
const BEAM_FS = `#version 300 es
precision highp float; precision highp sampler2D;
flat in vec3 A; flat in vec3 D; flat in vec3 col; flat in vec4 k; in vec3 wp;
uniform vec3 eye, fwd; uniform sampler2D depth; uniform vec2 nf; uniform float haze; out vec4 o;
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
  float sum=0., st=(t1-t0)/6.;
  for(int i=0;i<6;i++){ float t=t0+(float(i)+.5)*st; vec3 v=q+d*t; float z=dot(v,D), R=k.x+z*k.y;
    float e=max(0.,1.-max(0.,dot(v,v)-z*z)/(R*R)); float soft=smoothstep(0.,.35,1.-z/k.z);
    sum+=e*e*soft*exp(-z*.06)/((R+.05)*(R+.05)); }
  float phase=.7+.6*pow(max(0.,dot(d,-D)),4.);
  o=vec4(col*(sum*st*k.w*phase*haze),1.); }`;

const FULL_VS = `#version 300 es
void main(){ gl_Position=vec4(vec2((gl_VertexID<<1)&2,gl_VertexID&2)*2.-1.,0.,1.); }`;
const OUT_FS = `#version 300 es
precision highp float; uniform sampler2D scene, beams; uniform vec2 res; out vec4 o;
void main(){ vec2 uv=gl_FragCoord.xy/res; vec3 c=texture(scene,uv).rgb+texture(beams,uv).rgb;
  float m=max(c.r,max(c.g,c.b)); c+=max(0.,m-1.2)*.12; c=pow(1.-exp(-c*1.25),vec3(1./2.2));
  float n=fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715)))); o=vec4(c+(n-.5)/255.,1.); }`;

export interface Camera { yaw: number; pitch: number; dist: number; target: V3 }
export interface Stats { fps: number; /** Script time per picture. */ cpu: number; /** Graphics card time per picture, when the browser tells. */ gpu: number | null; beams: number; lights: number; fixtures: number; missing: number; w: number; h: number; gl: string }

type Any = HTMLCanvasElement | OffscreenCanvas;

export class Draw {
  private gl!: WebGL2RenderingContext;
  private scene!: WebGLProgram; private beam!: WebGLProgram; private out!: WebGLProgram;
  private u: Record<string, WebGLUniformLocation | null> = {};
  private boxVao!: WebGLVertexArrayObject; private cylVao!: WebGLVertexArrayObject; private beamVao!: WebGLVertexArrayObject; private none!: WebGLVertexArrayObject;
  private boxN = 0; private cylN = 0; private beamN = 0;
  private bodyBuf!: WebGLBuffer; private beamBuf!: WebGLBuffer; private lightTex!: WebGLTexture;
  private bodies = new Float32Array(MAX_BODIES * 21); private beams = new Float32Array(MAX_BEAMS * 13); private lights = new Float32Array(MAX_LIGHTS * 16);
  private sceneFb!: WebGLFramebuffer; private beamFb!: WebGLFramebuffer;
  private tex: WebGLTexture[] = [];
  private w = 0; private h = 0; private hdr = true;
  private timer: any = null; private query: WebGLQuery | null = null;
  cam: Camera = { yaw: 24, pitch: 6, dist: 13, target: [-0.5, 2.3, -2.5] };
  /** Pictures a second at most; 0 = as many as the screen shows. */
  cap = 0;
  visible = true;
  dirty = true;
  private raf = 0; private last = 0;
  private n = 0; private cpu = 0; private gpu = 0; private gpuN = 0; private since = performance.now(); private first = false;
  private lost = false; private seen = { beams: 0, lights: 0 };

  constructor(private canvas: Any, private rig: Rig, private onStats: (s: Stats) => void, private onFirst: () => void) {
    canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); this.lost = true; });
    canvas.addEventListener('webglcontextrestored', () => { this.lost = false; this.w = 0; this.init(); this.dirty = true; });
    this.init();
    const loop = (t: number) => { this.raf = requestAnimationFrame(loop); this.tick(t); };
    this.raf = requestAnimationFrame(loop);
  }

  stop() { cancelAnimationFrame(this.raf); this.gl.getExtension('WEBGL_lose_context')?.loseContext(); }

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
    this.timer = gl.getExtension('EXT_disjoint_timer_query_webgl2'); this.query = null;
    this.scene = this.program(SCENE_VS, SCENE_FS); this.beam = this.program(BEAM_VS, BEAM_FS); this.out = this.program(FULL_VS, OUT_FS);
    this.u = {};
    for (const [k, p, names] of [['s', this.scene, ['vp', 'lights', 'count', 'eye']], ['b', this.beam, ['vp', 'eye', 'fwd', 'depth', 'nf', 'haze']], ['o', this.out, ['scene', 'beams', 'res']]] as const)
      for (const n of names) this.u[k + n] = gl.getUniformLocation(p, n);
    this.bodyBuf = gl.createBuffer()!; this.beamBuf = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.bodyBuf); gl.bufferData(gl.ARRAY_BUFFER, this.bodies.byteLength, gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.beamBuf); gl.bufferData(gl.ARRAY_BUFFER, this.beams.byteLength, gl.DYNAMIC_DRAW);
    const box = boxMesh(), cyl = cylinderMesh(20), cone = coneMesh(20);
    this.boxN = box.length / 6; this.cylN = cyl.length / 6; this.beamN = cone.length / 2;
    this.boxVao = this.vao(box, 3); this.cylVao = this.vao(cyl, 3); this.beamVao = this.vao(cone, 2); this.none = gl.createVertexArray()!;
    this.lightTex = this.texture(gl.RGBA32F, 4, MAX_LIGHTS, gl.RGBA, gl.FLOAT, gl.NEAREST);
    this.sceneFb = gl.createFramebuffer()!; this.beamFb = gl.createFramebuffer()!; this.tex = [];
  }

  private vao(mesh: Float32Array, dims: 2 | 3) {
    const gl = this.gl, v = gl.createVertexArray()!;
    gl.bindVertexArray(v);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()!); gl.bufferData(gl.ARRAY_BUFFER, mesh, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, dims, gl.FLOAT, false, dims === 3 ? 24 : 8, 0);
    if (dims === 3) { gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 24, 12); }
    for (const [i] of (dims === 3 ? [4, 4, 4, 3, 3, 3] : [4, 4, 4, 1]).entries()) { gl.enableVertexAttribArray(2 + i); gl.vertexAttribDivisor(2 + i, 1); }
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
    // Nothing changed or nobody looks: no drawing at all.
    if (this.visible && !this.lost && (this.dirty || this.rig.moving) && !(this.cap && t - this.last < 1000 / this.cap - 3)) {
      const dt = Math.min(0.1, (t - this.last) / 1000);
      this.last = t; this.dirty = false;
      const a = performance.now();
      this.picture(t / 1000, dt);
      const b = performance.now();
      this.cpu += b - a; this.n++;
      if (!this.first && this.rig.count) { this.first = true; this.onFirst(); }
    }
    const now = performance.now();
    if (now - this.since >= 1000) {
      this.onStats({ fps: (this.n * 1000) / (now - this.since), cpu: this.n ? this.cpu / this.n : 0, gpu: this.gpuN ? this.gpu / this.gpuN : null, ...this.seen,
        fixtures: this.rig.count, missing: this.rig.missing, w: this.canvas.width, h: this.canvas.height, gl: this.name() });
      this.n = this.cpu = this.gpu = this.gpuN = 0; this.since = now;
    }
  }
  private name() { const e = this.gl.getExtension('WEBGL_debug_renderer_info'); return e ? String(this.gl.getParameter(e.UNMASKED_RENDERER_WEBGL)) : ''; }

  private picture(t: number, dt: number) {
    const gl = this.gl, f = this.rig.frame(t, dt);
    this.targets();
    const { w, h } = this, c = this.cam, D = Math.PI / 180;
    const fwd: V3 = [-Math.sin(c.yaw * D) * Math.cos(c.pitch * D), -Math.sin(c.pitch * D), -Math.cos(c.yaw * D) * Math.cos(c.pitch * D)];
    const eye: V3 = [c.target[0] - fwd[0] * c.dist, c.target[1] - fwd[1] * c.dist, c.target[2] - fwd[2] * c.dist];
    const near = 0.1, far = 80, vp = viewProj(eye, fwd, w / h, near, far);

    // A new query only once the last one answered.
    if (this.timer && this.query && gl.getQueryParameter(this.query, gl.QUERY_RESULT_AVAILABLE)) {
      if (!gl.getParameter(this.timer.GPU_DISJOINT_EXT)) { this.gpu += gl.getQueryParameter(this.query, gl.QUERY_RESULT) / 1e6; this.gpuN++; }
      gl.deleteQuery(this.query); this.query = null;
    }
    const timing = this.timer && !this.query;
    if (timing) { this.query = gl.createQuery(); gl.beginQuery(this.timer.TIME_ELAPSED_EXT, this.query!); }

    const nl = this.fillLights(f.lights), [boxes, cyls] = this.fillBodies(f.bodies, eye), nb = this.fillBeams(f.beams);
    this.seen = { beams: nb, lights: nl };
    gl.bindTexture(gl.TEXTURE_2D, this.lightTex);
    if (nl) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 4, nl, gl.RGBA, gl.FLOAT, this.lights);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.bodyBuf); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.bodies, 0, (boxes + cyls) * 21);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.beamBuf); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.beams, 0, nb * 13);

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.sceneFb); gl.viewport(0, 0, w, h);
    gl.disable(gl.BLEND); gl.disable(gl.CULL_FACE); gl.enable(gl.DEPTH_TEST); gl.depthMask(true);
    gl.clearColor(0.003, 0.003, 0.004, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(this.scene);
    gl.uniformMatrix4fv(this.u.svp, false, vp); gl.uniform1i(this.u.scount, nl); gl.uniform3fv(this.u.seye, eye); gl.uniform1i(this.u.slights, 0);
    const sizes = [4, 4, 4, 3, 3, 3];
    gl.bindVertexArray(this.boxVao); this.instances(this.bodyBuf, sizes, 0); gl.drawArraysInstanced(gl.TRIANGLES, 0, this.boxN, boxes);
    gl.bindVertexArray(this.cylVao); this.instances(this.bodyBuf, sizes, boxes); gl.drawArraysInstanced(gl.TRIANGLES, 0, this.cylN, cyls);

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.beamFb); gl.viewport(0, 0, Math.ceil(w / 2), Math.ceil(h / 2));
    gl.disable(gl.DEPTH_TEST); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT);
    if (nb) {
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); gl.enable(gl.CULL_FACE); gl.cullFace(gl.FRONT);
      gl.useProgram(this.beam); gl.bindTexture(gl.TEXTURE_2D, this.tex[2]);
      gl.uniformMatrix4fv(this.u.bvp, false, vp); gl.uniform3fv(this.u.beye, eye); gl.uniform3fv(this.u.bfwd, fwd); gl.uniform1i(this.u.bdepth, 0); gl.uniform2f(this.u.bnf, near, far); gl.uniform1f(this.u.bhaze, 0.05);
      gl.bindVertexArray(this.beamVao); this.instances(this.beamBuf, [4, 4, 4, 1], 0); gl.drawArraysInstanced(gl.TRIANGLES, 0, this.beamN, nb);
      gl.disable(gl.BLEND); gl.disable(gl.CULL_FACE);
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, w, h);
    gl.useProgram(this.out); gl.bindVertexArray(this.none);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.tex[1]); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.tex[0]);
    gl.uniform1i(this.u.oscene, 0); gl.uniform1i(this.u.obeams, 1); gl.uniform2f(this.u.ores, w, h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (timing) gl.endQuery(this.timer.TIME_ELAPSED_EXT);
  }

  private fillLights(ls: Light[]) {
    const n = Math.min(ls.length, MAX_LIGHTS);
    for (let i = 0; i < n; i++) { const l = ls[i]; this.lights.set([...l.pos, l.tan, ...l.dir, l.flux, ...l.color, l.lens, ...l.axis, l.half], i * 16); }
    return n;
  }
  private fillBeams(bs: Beam[]) {
    const n = Math.min(bs.length, MAX_BEAMS);
    for (let i = 0; i < n; i++) {
      const b = bs[i];
      // Down to the floor and no further.
      const len = Math.min(16, b.dir[1] < -0.01 ? (b.pos[1] + 0.5) / -b.dir[1] : 16);
      this.beams.set([...b.pos, b.tan, ...b.dir, b.flux, ...b.color, b.lens, Math.max(0.5, len)], i * 13);
    }
    return n;
  }
  /** Boxes first, then cylinders. */
  private fillBodies(bs: Body[], eye: V3): [number, number] {
    let i = 0;
    const put = (pos: number[], rot: number[][], size: number[], color: number[], glow: number[]) => {
      if (i >= MAX_BODIES) return;
      this.bodies.set([rot[0][0], rot[1][0], rot[2][0], pos[0], rot[0][1], rot[1][1], rot[2][1], pos[1], rot[0][2], rot[1][2], rot[2][2], pos[2], ...size, ...color, ...glow], i++ * 21);
    };
    const flat = [[1, 0, 0], [0, 1, 0], [0, 0, 1]], no = [0, 0, 0];
    for (const o of this.rig.objects) {
      if (o.kind === 'box') put(o.pos, flat, o.size, [0.1, 0.1, 0.105], no);
      // A ceiling is left out when looking down on the stage.
      else if (!(o.down && eye[1] > o.pos[1])) put([o.pos[0], o.pos[1] - (o.down ? 0 : 0.01), o.pos[2]], flat, [o.size[0], 0.02, o.size[1]], [0.16, 0.16, 0.165], no);
    }
    for (const b of bs) if (!b.round) put(b.pos, b.rot, b.size, b.color, b.glow);
    const boxes = i;
    for (const b of bs) if (b.round) put(b.pos, b.rot, b.size, b.color, b.glow);
    return [boxes, i - boxes];
  }
}

function viewProj(eye: V3, f: V3, aspect: number, near: number, far: number): Float32Array {
  const l = Math.hypot(f[0], f[2]), s: V3 = [-f[2] / l, 0, f[0] / l];
  const u: V3 = [s[1] * f[2] - s[2] * f[1], s[2] * f[0] - s[0] * f[2], s[0] * f[1] - s[1] * f[0]];
  const dot = (a: V3) => a[0] * eye[0] + a[1] * eye[1] + a[2] * eye[2];
  // 45° high; in a narrow window 45° wide, so the stage stays in the picture.
  const g = 1 / Math.tan(Math.PI / 8), y = aspect < 1.2 ? (g * aspect) / 1.2 : g, x = y / aspect;
  const a = -(far + near) / (far - near), b = (-2 * far * near) / (far - near);
  const vz = dot(f);
  return new Float32Array([s[0] * x, u[0] * y, -f[0] * a, f[0], s[1] * x, u[1] * y, -f[1] * a, f[1], s[2] * x, u[2] * y, -f[2] * a, f[2], -dot(s) * x, -dot(u) * y, vz * a + b, -vz]);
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
