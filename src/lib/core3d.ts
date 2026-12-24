import * as T from "three";

/**
 * The 3D logo and the space behind it: one canvas that lives behind every page.
 * Pages only talk to `core`: they say where the logo belongs and what is happening, and the scene follows.
 */
export const core = {
  /** The empty box on the current page that the logo should fill. */
  target: null as HTMLElement | null,
  /** The logo is in the middle of the window while Game Mode starts or stops. */
  launch: false,
  /** 0 to 1: how charged the logo looks. */
  energy: 0,
  /** What `energy` goes back to when a page is done: higher while Game Mode is on. */
  rest: 0,
  /** 0 to 1: speed through the stars. */
  warp: 0,
  /** Extra turn of the star, in radians. */
  spin: 0,
  /** 0 to 1 while junk is pulled in, below 0 when off. */
  suck: -1,
  /** 0 to 1 when the ring is a gauge, below 0 when off. */
  fill: -1,
  /** Processor load in percent: how fast the light runs round the ring. */
  load: 10,
  /** Temperature in Celsius: the colour of the light. */
  temp: 45,
  /** "Reduce motion": draw once per change, never on a timer. */
  still: false,
  /** Game Mode is on and another window is in front: draw nothing, so the game gets everything. */
  resting: false,
  /** A benchmark is running: draw only when asked, so the picture does not disturb the numbers. */
  measuring: false,
  /** The PC has no usable WebGL: pages show the flat logo instead. */
  failed: false,
  pulse: (_strength?: number): void => undefined,
  dirty: (): void => undefined,
};

/** Where the logo is on screen, for sparks that fly to it. */
export function corePoint(): [number, number] {
  const r = core.target?.getBoundingClientRect();
  return r ? [r.left + r.width / 2, Math.max(20, r.top + r.height / 2)] : [innerWidth / 2, innerHeight / 3];
}
export const centerOf = (e: Element): [number, number] => {
  const r = e.getBoundingClientRect();
  return [r.left + r.width / 2, r.top + r.height / 2];
};

/** A spark with a tail that flies in an arc between two points. Resolves when it lands. */
export async function spark([x0, y0]: [number, number], [x1, y1]: [number, number], color = "#d980f5"): Promise<void> {
  if (core.still || core.resting) return;
  const cx = (x0 + x1) / 2 + (Math.random() - 0.5) * 160;
  const cy = Math.min(y0, y1) - 40 - Math.random() * 70;
  const path = Array.from({ length: 17 }, (_, i) => {
    const t = (i / 16) ** 1.4;
    const q = 1 - t;
    return `translate(${q * q * x0 + 2 * q * t * cx + t * t * x1}px,${q * q * y0 + 2 * q * t * cy + t * t * y1}px)`;
  });
  let landed: Promise<unknown> = Promise.resolve();
  for (let i = 0; i < 9; i++) {
    const dot = document.createElement("i");
    dot.className = "spark";
    dot.style.setProperty("--c", color);
    document.body.append(dot);
    const fly = dot.animate(
      path.map((t, j) => ({ transform: `${t} scale(${(1.7 - i * 0.15) * (j > 14 ? 0.6 : 1)})`, opacity: 1 - i * 0.1 })),
      { duration: 620, delay: i * 16, fill: "backwards" },
    );
    fly.onfinish = () => dot.remove();
    if (i === 0) landed = fly.finished;
  }
  await landed;
}

const mix = (a: number, b: number, t: number) => a + (b - a) * t;

/** Builds the scene in `cv`. Throws when the PC has no usable WebGL, and the caller then shows the flat logo. */
export function startCore(cv: HTMLCanvasElement, main: HTMLElement): () => void {
  const stop = new AbortController(),
    on = { passive: true, signal: stop.signal };
  const R = new T.WebGLRenderer({ canvas: cv, antialias: true, powerPreference: "low-power" });
  R.outputEncoding = T.sRGBEncoding;
  R.toneMapping = T.ACESFilmicToneMapping;
  R.toneMappingExposure = 1.05;
  R.setClearColor(0x08050e);
  const scene = new T.Scene(),
    cam = new T.PerspectiveCamera(30, 1, 0.1, 80);
  cam.position.z = 12;
  const px = { value: 1 },
    add = { transparent: true, depthWrite: false, blending: T.AdditiveBlending };

  // studio lighting for the chrome: a few coloured softboxes, baked once
  const st = new T.Scene();
  st.add(new T.Mesh(new T.SphereGeometry(20, 32, 16), new T.MeshBasicMaterial({ color: 0x140a26, side: T.BackSide })));
  (
    [
      [0xffffff, 14, [6, 9, 6], [7, 2.5]],
      [0xd980f5, 10, [-10, 1, 4], [3, 9]],
      [0x7a4dff, 9, [9, -5, 3], [4, 7]],
      [0xf2c14e, 9, [2, -10, 5], [8, 2]],
      [0xffffff, 6, [-3, 3, 13], [1.2, 6]],
      [0xb99cf8, 5, [0, 4, -12], [14, 5]],
    ] as [number, number, [number, number, number], [number, number]][]
  ).forEach(([c, k, p, s]) => {
    const m = new T.Mesh(new T.PlaneGeometry(...s), new T.MeshBasicMaterial({ color: new T.Color(c).multiplyScalar(k), side: T.DoubleSide }));
    m.position.set(...p);
    m.lookAt(0, 0, 0);
    st.add(m);
  });
  const env = new T.PMREMGenerator(R).fromScene(st, 0.02).texture;

  // nebula, baked once to a texture so it costs nothing per frame
  const rt = new T.WebGLRenderTarget(1600, 1000, { wrapS: T.MirroredRepeatWrapping, wrapT: T.MirroredRepeatWrapping }),
    bake = new T.Scene();
  bake.add(
    new T.Mesh(
      new T.PlaneGeometry(2, 2),
      new T.ShaderMaterial({
        vertexShader: "varying vec2 v;void main(){v=uv;gl_Position=vec4(position.xy,0.,1.);}",
        fragmentShader: `varying vec2 v;
 float h(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
 float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
 float f(vec2 p){float a=.5,s=0.;for(int i=0;i<6;i++){s+=a*n(p);p=mat2(1.6,1.2,-1.2,1.6)*p;a*=.5;}return s;}
 void main(){vec2 p=v*vec2(4.4,2.75);vec2 q=vec2(f(p),f(p+5.2));vec2 r=vec2(f(p+3.*q+1.7),f(p+3.*q+8.3));float c=f(p+2.6*r);
 vec3 k=vec3(.031,.02,.055);k+=vec3(.30,.16,.56)*pow(c,2.4)*1.1;k+=vec3(.55,.16,.42)*pow(r.x,3.6)*.9;k+=vec3(.5,.32,.1)*pow(max(q.y*c,0.),4.)*2.2;
 k*=.35+.9*smoothstep(.85,.1,distance(v,vec2(.62,.58)));gl_FragColor=vec4(k,1.);}`,
      }),
    ),
  );
  R.setRenderTarget(rt);
  R.render(bake, cam);
  R.setRenderTarget(null);
  // the clouds drift: the baked picture is carried along a slow swirling current in three overlapping phases
  const nu = {
    t: { value: rt.texture },
    g: { value: 1 },
    n: { value: 0 },
    c: { value: new T.Vector2(0.5, 0.5) },
    rp: { value: 9 },
    asp: { value: 1.7 },
    tint: { value: new T.Color("#b99cf8") },
    hot: { value: 0 },
  };
  const neb = new T.Mesh(
    new T.PlaneGeometry(1, 1),
    new T.ShaderMaterial({
      depthWrite: false,
      uniforms: nu,
      vertexShader: "varying vec2 v;void main(){v=uv;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}",
      fragmentShader: `varying vec2 v;uniform sampler2D t;uniform float g,n,rp,asp,hot;uniform vec2 c;uniform vec3 tint;
 vec2 flow(vec2 p){return vec2(sin(p.y*6.+1.3*sin(p.x*3.+n*.9))+.55*sin(p.y*13.+p.x*5.-n*1.1),cos(p.x*7.+1.2*sin(p.y*4.-n*.7))+.55*cos(p.x*11.-p.y*6.+n))*.085+vec2(.06,.02);}
 vec3 lay(vec2 p,vec2 f,float o){float h=fract(n+o);return texture2D(t,p-f*(h-.5)*1.5).rgb*(1.-cos(h*6.28318))/3.;}
 void main(){vec2 d=(v-c)*vec2(asp,1.);float l=length(d),k=l-rp*.8,w=exp(-k*k*260.)*max(0.,1.-rp);
 vec2 p=v+d/(l+.02)*sin(k*55.)*w*.035,f=flow(p);
 vec3 a=lay(p,f,0.)+lay(p,f,.3333)+lay(p,f,.6667);
 vec3 b=texture2D(t,p*.6+vec2(n*.11,-n*.05)-f*.35).rgb;
 vec3 q=a*1.12+b*b*1.5+a*b*1.3;q+=tint*(w*.16+hot*.1*smoothstep(.75,0.,l)*(.4+a.b*2.));
 gl_FragColor=vec4(q*g,1.);}`,
    }),
  );
  neb.position.z = -14;
  neb.renderOrder = -2;
  scene.add(neb);

  // stars: points at rest, streaks at warp speed
  const N = 520,
    sp: number[] = [],
    lp: number[] = [],
    le: number[] = [];
  for (let i = 0; i < N; i++) {
    const a = [(Math.random() - 0.5) * 26, (Math.random() - 0.5) * 17, Math.random() * 24];
    sp.push(...a);
    lp.push(...a, ...a);
    le.push(0, 1);
  }
  const su = { w: { value: 0 }, s: { value: 0 }, px },
    move = "float z=mod(position.z+w,24.)-13.;";
  const pg = new T.BufferGeometry();
  pg.setAttribute("position", new T.Float32BufferAttribute(sp, 3));
  const pts = new T.Points(
    pg,
    new T.ShaderMaterial({
      ...add,
      uniforms: su,
      vertexShader: `uniform float w,px;varying float a;void main(){${move}vec4 m=modelViewMatrix*vec4(position.xy,z,1.);a=smoothstep(-13.,-8.,z)*(.25+.75*fract(position.x*7.3));gl_PointSize=px*(.5+fract(position.y*9.1)*1.3)*26./-m.z;gl_Position=projectionMatrix*m;}`,
      fragmentShader: "varying float a;void main(){float d=length(gl_PointCoord-.5);gl_FragColor=vec4(.86,.79,1.,a*smoothstep(.5,.05,d));}",
    }),
  );
  const lg = new T.BufferGeometry();
  lg.setAttribute("position", new T.Float32BufferAttribute(lp, 3));
  lg.setAttribute("e", new T.Float32BufferAttribute(le, 1));
  const lin = new T.LineSegments(
    lg,
    new T.ShaderMaterial({
      ...add,
      uniforms: su,
      vertexShader: `attribute float e;uniform float w,s;varying float a;void main(){${move}a=(1.-e)*s*smoothstep(-13.,-6.,z);gl_Position=projectionMatrix*modelViewMatrix*vec4(position.xy,z-e*s*5.,1.);}`,
      fragmentShader: "varying float a;void main(){gl_FragColor=vec4(.88,.74,1.,a);}",
    }),
  );
  pts.frustumCulled = lin.frustumCulled = false;
  pts.renderOrder = lin.renderOrder = -1;
  scene.add(pts, lin);

  // the logo as a real object: a cut star inside a tilted ring
  const obj = new T.Group(),
    lean = new T.Group(),
    tilt = new T.Group();
  obj.add(lean);
  lean.add(tilt);
  scene.add(obj);
  tilt.rotation.set(0.342, 0, 0.487, "ZXY");
  const A = 288,
    B = 30,
    E = 2 / 0.63,
    v: number[] = [],
    ix: number[] = [];
  for (const side of [1, -1]) {
    const base = v.length / 3;
    for (let j = 0; j <= B; j++)
      for (let i = 0; i < A; i++) {
        const t = (i / A) * Math.PI * 2,
          c = Math.cos(t),
          s = Math.sin(t),
          f = j / B,
          x = f * Math.sign(c) * Math.abs(c) ** E,
          y = f * Math.sign(s) * Math.abs(s) ** E;
        v.push(x, y, side * 0.4 * (1 - f * f) ** 0.6 * (1 - 0.9 * Math.hypot(x, y)));
      }
    for (let j = 0; j < B; j++)
      for (let i = 0; i < A; i++) {
        const a = base + j * A + i,
          b = base + j * A + ((i + 1) % A),
          c = a + A,
          d = b + A;
        side > 0 ? ix.push(a, c, b, b, c, d) : ix.push(a, b, c, b, d, c);
      }
  }
  const sg = new T.BufferGeometry();
  sg.setAttribute("position", new T.Float32BufferAttribute(v, 3));
  sg.setIndex(ix);
  sg.computeVertexNormals();
  const chrome = Object.assign(new T.MeshPhysicalMaterial({
    color: 0xf1eaff,
    metalness: 0.92,
    roughness: 0.16,
    envMap: env,
    envMapIntensity: 1.15,
    
    emissive: 0x3a2560,
    emissiveIntensity: 0.35,
  }), { iridescence: 0.7, iridescenceIOR: 1.5 });
  const star = new T.Mesh(sg, chrome);
  lean.add(star);
  const lens = (w: number, h: number) =>
    new T.LatheGeometry(
      Array.from({ length: 29 }, (_, i) => {
        const a = (i / 28) * Math.PI * 2;
        return new T.Vector2(1.217 + Math.cos(a) * w, Math.sin(a) * h);
      }),
      220,
    );
  const band = chrome.clone();
  tilt.add(new T.Mesh(lens(0.139, 0.04), band));
  const lu = { a: { value: 0 }, fill: { value: -1 }, c: { value: new T.Color() }, k: { value: 1 } };
  tilt.add(
    new T.Mesh(
      lens(0.146, 0.05),
      new T.ShaderMaterial({
        ...add,
        uniforms: lu,
        vertexShader: "varying float u;void main(){u=uv.x;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}",
        fragmentShader: `varying float u;uniform float a,fill,k;uniform vec3 c;void main(){float d=fract(u-a),e=fract(d+.5);float g=(pow(d,7.)*smoothstep(1.,.985,d)+.45*pow(e,9.)*smoothstep(1.,.985,e))*k;
 if(fill>=0.)g=step(u,fill)*.85+smoothstep(.03,0.,abs(u-fill))*1.2;gl_FragColor=vec4(mix(c,vec3(1.),clamp(g*.5-.15,0.,.8)),g);}`,
      }),
    ),
  );

  // dust in orbit, and a second cloud that the cleaner pulls in
  const cloud = (n: number, f: () => number[], vs: string, u: Record<string, T.IUniform>) => {
    const g = new T.BufferGeometry(),
      d: number[] = [],
      q: number[] = [];
    for (let i = 0; i < n; i++) {
      const o = f();
      d.push(o[0], o[1], o[2]);
      q.push(o[3], o[4]);
    }
    g.setAttribute("position", new T.Float32BufferAttribute(d, 3));
    g.setAttribute("q", new T.Float32BufferAttribute(q, 2));
    const m = new T.Points(
      g,
      new T.ShaderMaterial({
        ...add,
        uniforms: u,
        vertexShader: vs,
        fragmentShader:
          "varying float a;varying float h;uniform vec3 c;void main(){float d=length(gl_PointCoord-.5);gl_FragColor=vec4(mix(c,vec3(1.,.88,.72),h),a*smoothstep(.5,0.,d));}",
      }),
    );
    m.frustumCulled = false;
    tilt.add(m);
    return m;
  };
  const du = { t: { value: 0 }, k: { value: 0 }, c: lu.c, px };
  cloud(
    1500,
    () => {
      const r = 1.42 + Math.random() ** 2 * 1.25;
      return [r, (Math.random() - 0.5) * 0.16 * r, Math.random() * 6.283, Math.random(), Math.random()];
    },
    "attribute vec2 q;uniform float t,k,px;varying float a;varying float h;void main(){float r=position.x*(1.+k*.12*sin(q.x*40.)),g=position.z+t/pow(position.x,1.5);vec4 m=modelViewMatrix*vec4(cos(g)*r,position.y*(1.+k*2.),sin(g)*r,1.);a=(.12+.75*q.x*q.x)*(.55+k*.6);h=q.y*q.y;gl_PointSize=px*(.7+q.y*1.9)*24./-m.z;gl_Position=projectionMatrix*m;}",
    du,
  );
  const ku = { p: { value: -1 }, c: lu.c, px };
  const junk = cloud(
    2600,
    () => [3.2 + Math.random() * 3.6, (Math.random() - 0.5) * 2.6, Math.random() * 6.283, Math.random(), Math.random()],
    "attribute vec2 q;uniform float p,px;varying float a;varying float h;void main(){float l=clamp((p*1.55-q.x)/.55,0.,1.),e=l*l*(1.6-.6*l),r=position.x*(1.-e),g=position.z+e*8.;vec4 m=modelViewMatrix*vec4(cos(g)*r,position.y*(1.-e),sin(g)*r,1.);a=smoothstep(0.,.12,l)*(1.-smoothstep(.93,1.,l))*.9;h=e;gl_PointSize=px*(1.+q.y*2.6)*24./-m.z;gl_Position=projectionMatrix*m;}",
    ku,
  );

  // glow, flare and shock waves
  const c2 = document.createElement("canvas");
  c2.width = c2.height = 256;
  const x2 = c2.getContext("2d")!,
    gr = x2.createRadialGradient(128, 128, 0, 128, 128, 128);
  (
    [
      [0, 1],
      [0.12, 0.6],
      [0.3, 0.22],
      [0.6, 0.05],
      [1, 0],
    ] as const
  ).forEach(([o, a]) => gr.addColorStop(o, `rgba(255,255,255,${a})`));
  x2.fillStyle = gr;
  x2.fillRect(0, 0, 256, 256);
  const tex = new T.CanvasTexture(c2),
    spr = (z: number, s: [number, number], o: number) => {
      const m = new T.Sprite(new T.SpriteMaterial({ map: tex, ...add, toneMapped: false, opacity: o }));
      m.position.z = z;
      m.scale.set(...s, 1);
      obj.add(m);
      return m;
    };
  const glow = spr(-1.6, [6, 6], 0.5),
    f1 = spr(1.3, [5, 0.1], 0),
    f2 = spr(1.3, [0.1, 3.6], 0);
  const waves = Array.from({ length: 4 }, () => {
    const m = new T.Mesh(
      new T.RingGeometry(0.86, 1, 160),
      new T.ShaderMaterial({
        ...add,
        side: T.DoubleSide,
        uniforms: { o: { value: 0 }, c: lu.c },
        vertexShader: "varying float r;void main(){r=length(position.xy);gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}",
        fragmentShader: "varying float r;uniform float o;uniform vec3 c;void main(){gl_FragColor=vec4(mix(c,vec3(1.),.3),pow((r-.86)/.14,3.)*o);}",
      }),
    );
    m.rotation.x = Math.PI / 2;
    m.visible = false;
    tilt.add(m);
    return { m, life: 1, k: 1 };
  });
  const key = new T.DirectionalLight(0xffffff, 1.6);
  key.position.set(3, 5, 6);
  const rim = new T.PointLight(0xffffff, 3, 12);
  rim.position.set(-2, -1, 2);
  scene.add(key);
  lean.add(rim);

  let W = 0,
    H = 0,
    dpr = 0,
    q = 1,
    slow = 0,
    lite = false,
    retry = 0,
    pause = 15000,
    wide = false,
    tx = 0,
    ty = 0,
    ts = 1,
    ready = false,
    jump = false,
    nw = 1,
    nh = 1,
    dirty = 2,
    last = 0,
    clock = 0,
    wv = 0,
    bump = 0,
    sx = 0,
    sy = 0,
    sc = 0,
    en = 0,
    wp = 0,
    ry = 0,
    mx = 0,
    my = 0,
    lx = 0,
    ly = 0,
    lt = 0,
    rip = 9;
  const hot = ["#b99cf8", "#d980f5", "#f2c14e", "#ff6a45"].map((h) => new T.Color(h)),
    want = new T.Color();
  const size = () => {
    W = main.clientWidth;
    H = main.clientHeight;
    if (!W || !H) return;
    dpr = devicePixelRatio;
    const d = Math.min(dpr || 1, 1.75, Math.sqrt(5e6 / (W * H))) * q;
    R.setPixelRatio(d);
    R.setSize(W, H, false);
    px.value = (d * H) / 760;
    cam.aspect = W / H;
    cam.updateProjectionMatrix();
    const h = 2 * 26 * Math.tan(Math.PI / 12) * 1.12;
    nw = Math.max((h * W) / H, h * 1.6);
    nh = h * 1.05;
    neb.scale.set(nw, nh, 1);
    dirty = 2;
    jump = true;
    if (ready) paint(0);
  };
  const seen = new ResizeObserver(size);
  seen.observe(main);
  size();
  addEventListener(
    "pointermove",
    (e) => {
      mx = e.clientX / innerWidth - 0.5;
      my = e.clientY / innerHeight - 0.5;
    },
    on,
  );
  main.addEventListener(
    "scroll",
    () => {
      dirty = 2;
    },
    { ...on, capture: true },
  );
  core.dirty = () => {
    dirty = 3;
  };
  core.pulse = (k = 1) => {
    bump = Math.max(bump, k);
    const m = waves.reduce((a, b) => (a.life > b.life ? a : b));
    m.life = 0;
    m.k = k;
    if (k >= 0.4) rip = 0;
    m.m.visible = true;
    dirty = 2;
  };
  function frame(now: number) {
    if (stop.signal.aborted) return;
    requestAnimationFrame(frame);
    const real = now - last,
      dt = Math.min(0.05, real / 1000 || 0);
    last = now;
    if (devicePixelRatio !== dpr) size();
    // It may only have been busy for a while, so try again later.
    if (lite && now > retry && !core.resting) {
      lite = false;
      clock = 0;
    }
    const calm = core.still || core.measuring || lite;
    if (document.hidden || (core.resting && !dirty) || (calm && !dirty)) return;
    if (dirty) dirty--;
    if (!calm && !core.resting && clock > 1.5) {
      const f = real;
      slow = f > 24 ? slow + 1 : Math.max(0, slow - 2);
      // A graphics card that cannot keep up gets a lower resolution, and at last a still picture.
      if (slow > 40) {
        slow = 0;
        if (q > 0.5) {
          q = Math.max(0.5, q * 0.8);
          size();
        } else if (real > 45) {
          lite = true;
          retry = now + pause;
          pause *= 4;
          dirty = 3;
        }
      }
    }
    paint(dt);
    ready = true;
  }
  function paint(dt: number) {
    const calm = core.still || core.measuring || lite;
    const snap = calm || core.resting,
      k = (r: number) => (snap ? 1 : 1 - Math.exp(-dt * r));
    const m = main.getBoundingClientRect(),
      u = 6.43 / H,
      big = core.launch;
    if (big) {
      tx = 0;
      ty = H * 0.1 * u;
      ts = (Math.min(H * 0.62, W * 0.8) * u) / 2.75;
    }
    // Between two pages there is no target for a moment: stay where we are.
    else if (core.target?.isConnected) {
      const b = core.target.getBoundingClientRect();
      tx = (b.left + b.width / 2 - m.left - W / 2) * u;
      ty = -(b.top + b.height / 2 - m.top - H / 2) * u;
      ts = (Math.min(b.height, b.width * 0.95) * u) / 2.75;
    }
    if (!sc) {
      sx = tx;
      sy = ty;
      sc = snap ? ts : ts * 0.2;
      jump = false;
    }
    if (jump && !big) {
      sx = tx;
      sy = ty;
      sc = ts;
      jump = false;
    }
    const follow = k(big || Math.abs(ts - sc) > 0.04 ? 4.5 : 14);
    sx = mix(sx, tx, follow);
    sy = mix(sy, ty, snap ? 1 : k(big ? 4.5 : 20));
    sc = mix(sc, ts, k(4));
    en = mix(en, core.energy, k(3));
    wp = mix(wp, core.warp, k(2.4));
    lt = mix(lt, core.load / 100, k(3));
    bump *= Math.exp(-dt * 3.2);
    if (snap) bump = 0;
    if (!snap) {
      ry = mix(ry, core.spin, k(1.7));
      lx = mix(lx, mx, k(3));
      ly = mix(ly, my, k(3));
    } else ry = core.spin;
    if (!calm) {
      clock += dt;
      const v = 0.04 + lt * 0.42 + en * 0.3 + wp * 1.6;
      lu.a.value = (lu.a.value + dt * v) % 1;
      du.t.value += dt * (0.25 + v * 2.6);
      wv += dt * (0.12 + en * 1.1 + wp * 16);
      nu.n.value += dt * (0.06 + lt * 0.06 + en * 0.05 + wp * 0.2);
      rip += dt * 0.75;
    }
    if (snap) rip = 9;
    const h = Math.max(0, Math.min(2.999, (core.temp - 45) / 15));
    want.copy(hot[h | 0]).lerp(hot[(h | 0) + 1], h % 1);
    lu.c.value.lerp(want, k(3));
    obj.position.set(sx, sy, 0);
    obj.scale.setScalar(sc * (1 + bump * 0.07));
    lean.rotation.set(ly * 0.35 + Math.sin(clock * 0.5) * 0.05, lx * 0.6 + Math.sin(clock * 0.37) * 0.12, 0);
    star.rotation.set(Math.sin(clock * 0.6) * 0.09, Math.sin(clock * 0.45) * 0.42 + ry, 0);
    lu.fill.value = core.fill;
    // As a gauge, the part that is not reached yet goes dark.
    band.color.setHex(core.fill >= 0 ? 0x2a1d47 : 0xf1eaff);
    lu.k.value = 0.75 + lt * 0.4 + en * 0.7 + bump;
    du.k.value = Math.min(1, en * 0.6 + wp + bump * 0.5);
    ku.p.value = core.suck;
    junk.visible = core.suck >= 0;
    su.w.value = wv;
    su.s.value = calm ? 0 : Math.min(1, wp + en * 0.12);
    glow.material.color.copy(lu.c.value);
    rim.color.copy(lu.c.value);
    rim.intensity = 2 + en * 4 + bump * 8;
    glow.material.opacity = 0.42 + lt * 0.15 + en * 0.25 + bump * 0.5;
    glow.scale.setScalar(5.6 + en * 1.2 + bump * 2.5);
    const fl = Math.min(1, bump * 0.9 + wp * 0.7);
    f1.material.opacity = f2.material.opacity = fl;
    f1.scale.x = 3 + fl * 5;
    f2.scale.y = 2 + fl * 3;
    neb.material.uniforms.g.value = 0.9 + en * 0.08 - wp * 0.12;
    for (const w of waves)
      if (w.m.visible) {
        w.life += dt * 0.85;
        const e = 1 - (1 - Math.min(1, w.life)) ** 3;
        w.m.scale.setScalar(1.2 + e * 4.6 * w.k);
        w.m.material.uniforms.o.value = (1 - Math.min(1, w.life)) ** 1.6;
        if (w.life >= 1 || snap) {
          w.m.visible = false;
          w.life = 1;
        }
      }
    cam.position.x = lx * 0.25;
    cam.position.y = -ly * 0.18;
    cam.fov = 30 + wp * 13;
    const nz = Math.tan((cam.fov * Math.PI) / 360) / Math.tan(Math.PI / 12);
    neb.scale.set(nw * nz, nh * nz, 1);
    nu.c.value.set(0.5 + (sx * 26) / 12 / neb.scale.x, 0.5 + (sy * 26) / 12 / neb.scale.y);
    nu.asp.value = neb.scale.x / neb.scale.y;
    nu.rp.value = rip;
    nu.tint.value.copy(lu.c.value);
    nu.hot.value = Math.max(0, (core.temp - 60) / 35) + en * 0.15;
    if (wp > 0.002 || wide) {
      wide = wp > 0.002;
      cam.updateProjectionMatrix();
    }
    R.render(scene, cam);
  }
  requestAnimationFrame(frame);
  return () => {
    stop.abort();
    seen.disconnect();
    rt.dispose();
    R.dispose();
    core.pulse = core.dirty = () => undefined;
  };
}
