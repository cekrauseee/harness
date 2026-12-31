// Harness landing page. Everything here is enhancement: the copy, both install
// command pairs and the skill list are readable without it.
(() => {
  "use strict";
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const root = document.documentElement;
  const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
  const mix = (a, b, t) => a + (b - a) * t;
  const smooth = (a, b, x) => {
    const t = clamp((x - a) / (b - a));
    return t * t * t * (t * (t * 6 - 15) + 10);
  };

  /* ---------------------------------------------------------------- form --
   * One cable of strands in five groups: the primary, then four delegates.
   * v runs along the cable, -1..1 inside the working area. Each group has a
   * body (centre, reach on both sides, radius, twist, waist) that sits off the
   * axis between its fork and its return. The whole axis can bend into a ring.
   *
   * group: [offY, offZ, centre, radius, reachL, reachR, twist, waist,
   *         ruled, depth, line, dot, fork, join, wind, straight]
   */
  const STATES = [
    {
      // Ask: every strand belongs to one body.
      view: { yaw: -0.3, pitch: 0.2, bend: 0, cord: 0.036 },
      groups: [
        [0, 0, 0, 0.2, 0.42, 0.42, 1.4, 0, 0.3, 1, 0.9, 0, -0.9, 0.9, 0, 0],
        [0, 0, 0, 0.78, 0.8, 0.8, 2.6, 0, 0.3, 1, 1, 0, -0.9, 0.9, 0, 0],
        [0, 0, 0, 0.78, 0.8, 0.8, 2.6, 0, 0.3, 1, 0.1, 0.8, -0.9, 0.9, 0, 0],
        [0, 0, 0, 0.5, 0.62, 0.62, -2, 0, 0.3, 1, 0.7, 0, -0.9, 0.9, 0, 0],
        [0, 0, 0, 0.34, 0.5, 0.5, 1.8, 0, 0.3, 1, 0.8, 0, -0.9, 0.9, 0, 0],
      ],
    },
    {
      // Split: four bodies, each with its own size, density and texture.
      view: { yaw: -0.3, pitch: 0.2, bend: 0, cord: 0.036 },
      groups: [
        [0, 0, -0.74, 0.15, 0.16, 0.18, 1.6, 0, 0.2, 1, 0.9, 0, -0.9, 0.9, 0, 0],
        [-0.6, 0.16, -0.02, 0.5, 0.56, 0.6, 2.8, 0.6, 0.35, 1, 1, 0, -0.78, 0.94, 0, 0],
        [0.6, -0.1, -0.2, 0.42, 0.38, 0.42, 1.1, 0, 0, 1, 0.12, 1, -0.76, 0.86, 0, 0],
        [0.12, 0.5, 0.26, 0.24, 0.24, 0.26, -2.2, 0, 0.6, 1, 1, 0, -0.7, 0.88, 0, 0],
        [0.72, 0.3, 0.34, 0.22, 0.36, 0.38, 3.2, 0, 0.2, 1, 1, 0, -0.56, 0.99, 0, 0],
      ],
    },
    {
      // Debate: two peers cross, swap sides and meet again.
      view: { yaw: -0.24, pitch: 0.24, bend: 0, cord: 0.036 },
      groups: [
        [0, 0, -0.86, 0.1, 0.1, 0.12, 1.6, 0, 0.2, 1, 0.9, 0, -0.95, 0.95, 0, 0],
        [0.06, 0.66, 0, 0.56, 0.84, 0.84, 2.2, 0.62, 0, 1, 1, 0, -0.94, 0.94, 1, 0],
        [-0.06, -0.66, 0, 0.56, 0.84, 0.84, 1.2, 0.62, 0, 1, 0.12, 1, -0.94, 0.94, 1, 0],
        [0.06, 0.66, 0, 0.3, 0.8, 0.8, -2, 0.5, 0, 1, 0.8, 0, -0.94, 0.94, 1, 0],
        [-0.06, -0.66, 0, 0.34, 0.8, 0.8, -2, 0.5, 0, 1, 0.5, 0.5, -0.94, 0.94, 1, 0],
      ],
    },
    {
      // Check: open rims narrow to a single point of judgement.
      view: { yaw: 0.5, pitch: 0.24, bend: 0, cord: 0.03 },
      groups: [
        [0, 0, 0.6, 0.17, 0.13, 0.13, 1.2, 0, 0, 1, 1, 0, -0.9, 0.6, 0, 1],
        [-0.46, 0.1, -0.44, 0.56, 0.24, 1.04, 1.5, 0, 1, 1, 1, 0, -0.74, 0.6, 0, 1],
        [0.46, -0.24, -0.38, 0.5, 0.24, 0.98, 1, 0, 1, 1, 0.14, 1, -0.74, 0.6, 0, 1],
        [0.06, 0.62, -0.24, 0.26, 0.2, 0.84, -1.4, 0, 1, 1, 1, 0, -0.7, 0.6, 0, 1],
        [0.88, 0.3, -0.36, 0.2, 0.22, 0.96, 1.8, 0, 1, 1, 1, 0, -0.74, 0.6, 0, 1],
      ],
    },
    {
      // Keep: the cable closes on itself. Where it ended is where it starts.
      view: { yaw: 0.3, pitch: 0.7, bend: 1, cord: 0.02 },
      groups: [
        [0, 0, 0, 0.04, 9, 9, 0, 0, 0, 1, 0.8, 0, -3, 3, 0, 0],
        [0.13, 0, 0, 0.11, 9, 9, 0, 0, 0, 1, 1, 0, -3, 3, 3, 0],
        [-0.13, 0, 0, 0.12, 9, 9, 0, 0, 0, 1, 0.14, 1, -3, 3, 3, 0],
        [0, 0.13, 0, 0.09, 9, 9, 0, 0, 0, 1, 1, 0, -3, 3, 3, 0],
        [0, -0.13, 0, 0.09, 9, 9, 0, 0, 0, 1, 0.9, 0, -3, 3, 3, 0],
      ],
    },
  ];
  const GROUPS = 5;
  const FIELDS = 16;
  const LAST = STATES.length - 1;
  const RING = 0.82; // ring radius, in units of half the working height

  const params = new Float32Array(GROUPS * FIELDS);
  const sections = STATES[0].groups.map((_, g) => params.subarray(g * FIELDS, (g + 1) * FIELDS));
  const view = { yaw: 0, pitch: 0, bend: 0, cord: 0 };
  function blend(p) {
    const i = Math.min(LAST - 1, Math.floor(p));
    const t = p - i;
    const k = t * t * (3 - 2 * t);
    const a = STATES[i];
    const b = STATES[i + 1];
    for (const key in view) view[key] = mix(a.view[key], b.view[key], k);
    for (let g = 0; g < GROUPS; g++)
      for (let f = 0; f < FIELDS; f++)
        params[g * FIELDS + f] = mix(a.groups[g][f], b.groups[g][f], k);
  }

  // Shared by lines and points. place() returns a position in units of half the
  // working height; project() turns it into pixels.
  const COMMON = `#version 300 es
  precision highp float;
  uniform vec4 G[${GROUPS * 4}];
  uniform vec2 uSize, uCentre, uPointer;
  uniform vec4 uView;      // yaw, pitch, bend, cord radius
  uniform vec4 uAxis;      // half length, overrun, tilt cos, tilt sin
  uniform vec4 uTouch;     // strength, reach, tremble, time
  uniform float uFocus[${GROUPS}];
  uniform float uScale, uDpr, uSpin, uFine;
  layout(location = 0) in vec4 aStrand; // group, angle, shell, seed
  const float PI = 3.14159265;
  float smoother(float a, float b, float x) {
    float t = clamp((x - a) / (b - a), 0., 1.);
    return t * t * t * (t * (t * 6. - 15.) + 10.);
  }
  vec2 turn(vec2 p, float a) { float c = cos(a), s = sin(a); return vec2(c * p.x - s * p.y, s * p.x + c * p.y); }
  struct Spot { vec3 p; vec3 n; float body; };
  Spot place(float v) {
    int g = int(aStrand.x) * 4;
    vec4 a = G[g], b = G[g + 1], c = G[g + 2], d = G[g + 3];
    float focus = uFocus[int(aStrand.x)];
    float w = (v - a.z) / (v < a.z ? b.x : b.y);
    float m = clamp(abs(w), 0., 1.);
    float round_ = .5 + .5 * cos(PI * m);
    float bell = mix(round_, 1. - m, c.x);
    float waist = 1. - b.w * exp(-w * w * 9.);
    float radius = uView.w * aStrand.z + a.w * aStrand.z * bell * waist * (1. + .2 * focus);
    float near = smoother(d.x, mix(a.z - .3 * b.x, a.z, d.w), v);
    float far = 1. - smoother(a.z + .3 * b.y, d.y, v);
    float line = 1. - clamp((v - a.z) / max(d.y - a.z, .01), 0., 1.);
    float open = near * mix(far, line, d.w);
    float ang = aStrand.y + b.z * (1. - .35 * focus) * sin(clamp(w, -1., 1.) * PI * .5) + uSpin * (.6 + .4 * sin(aStrand.x * 2.4)) + v * PI;
    vec2 ring = vec2(cos(ang), sin(ang) * c.y);
    vec2 q = turn(a.xy * open * (1. + .06 * focus), PI * d.z * v) + ring * radius;
    float half_ = uAxis.x, theta = uView.z * PI * v;
    vec3 centre, up;
    if (uView.z > .001) {
      float R = half_ / (uView.z * PI);
      centre = vec3(R * sin(theta), R * (sin(uView.z * PI) / (uView.z * PI) - cos(theta)), 0.);
      up = vec3(-sin(theta), cos(theta), 0.);
    } else { centre = vec3(half_ * v, 0., 0.); up = vec3(0., 1., 0.); }
    vec3 p = centre + up * q.x + vec3(0., 0., 1.) * q.y;
    vec3 n = up * ring.x + vec3(0., 0., 1.) * ring.y;
    p.yz = turn(p.yz, uView.y); n.yz = turn(n.yz, uView.y);
    p.xz = turn(p.xz, uView.x); n.xz = turn(n.xz, uView.x);
    return Spot(p, n, bell * step(.0001, a.w));
  }
  // Most samples go to the working area. The straight ends only need a few.
  float along(float t) {
    float s = t * 2. - 1., m = abs(s);
    return m < .94 ? s / .94 : sign(s) * (1. + (m - .94) / .06 * (uAxis.y - 1.));
  }
  vec3 project(vec3 p) {
    float k = 4.6 / (4.6 - 1.5 * tanh(p.z / 1.5));
    vec2 s = vec2(p.x * uAxis.z - p.y * uAxis.w, p.x * uAxis.w + p.y * uAxis.z) * k;
    vec2 px = uCentre + vec2(s.x, -s.y) * uScale;
    vec2 away = px - uPointer;
    float d2 = dot(away, away) / (uTouch.y * uTouch.y);
    float part = uTouch.x * exp(-d2 * 2.) * (.55 + .9 * aStrand.w) * (.7 + .5 * p.z);
    px += away / (sqrt(dot(away, away)) + 6.) * part * uTouch.y * .42;
    px += vec2(-uAxis.w, uAxis.z) * uTouch.z * exp(-d2 * .5) * sin(aStrand.w * 40. + uTouch.w * 34.) * 7.;
    return vec3(px, p.z);
  }
  vec4 clip(vec2 px) { return vec4(px / uSize * vec2(2., -2.) + vec2(-1., 1.), 0., 1.); }
  float shade(vec3 n) { return clamp(.5 - .62 * dot(n, normalize(vec3(-.45, .75, .5))), 0., 1.); }
  `;

  // Lines swell on the shaded side of a body and thin out in the light, as in an engraving.
  const LINE_VS = `${COMMON}
  uniform float uSteps, uCore;
  out float vSide, vAlpha, vHalf;
  void main() {
    float t = float(gl_VertexID / 2) / uSteps;
    float side = float(gl_VertexID % 2) * 2. - 1.;
    float v = along(t), e = .5 / uSteps;
    Spot here = place(v);
    vec3 at = project(here.p);
    vec2 run = project(place(v + e).p).xy - project(place(v - e).p).xy;
    vec2 across = vec2(-run.y, run.x) / max(length(run), .0001);
    int g = int(aStrand.x) * 4;
    float ink = shade(here.n), near = clamp(.5 + .55 * at.z, 0., 1.);
    float body = smoothstep(0., .25, here.body);
    float weight = G[g + 2].z;
    float width = mix(.6, mix(.42, 1.7, ink * ink), body) * mix(.75, 1.15, near) * uFine;
    vAlpha = mix(.2, mix(.3, .95, ink) * mix(.4, 1., near), body) * mix(min(weight, 1.), 1., .22 * (1. - body));
    if (uCore > .5) { width = mix(1.7, 2.1, near) * uFine; vAlpha = 1.; }
    vHalf = width * .5 * uDpr;
    float reach = vHalf + 1.;
    vSide = side * reach;
    gl_Position = clip(at.xy + across * side * reach / uDpr);
  }`;
  const LINE_FS = `#version 300 es
  precision highp float;
  uniform vec3 uColor;
  in float vSide, vAlpha, vHalf;
  out vec4 color;
  void main() {
    float a = vAlpha * clamp(vHalf + .5 - abs(vSide), 0., 1.) * min(1., vHalf * 2.);
    color = vec4(uColor * a, a);
  }`;

  // Points are the halftone: larger where the form turns from the light.
  const DOT_VS = `${COMMON}
  uniform float uDots, uFlow, uCore;
  out float vAlpha, vR;
  void main() {
    float t = fract((float(gl_VertexID) + fract(float(gl_InstanceID) * .618)) / uDots + uFlow);
    float v = uCore > .5 ? mix(-uAxis.y, uAxis.y, t) : t * 2. - 1.;
    Spot here = place(v);
    vec3 at = project(here.p);
    int g = int(aStrand.x) * 4;
    float ink = shade(here.n), near = clamp(.5 + .55 * at.z, 0., 1.);
    float body = smoothstep(.02, .3, here.body);
    float size = mix(.7, 3.7, ink * ink) * mix(.7, 1.15, near) * body * G[g + 2].w * uFine;
    vAlpha = mix(.45, 1., near);
    if (uCore > .5) { size = 6.5 * uFine * smoothstep(0., .04, t) * smoothstep(1., .96, t); vAlpha = 1.; }
    vR = size * .5 * uDpr;
    gl_PointSize = vR * 2. + 2.;
    gl_Position = size < .3 ? vec4(2., 2., 2., 1.) : clip(at.xy);
  }`;
  const DOT_FS = `#version 300 es
  precision highp float;
  uniform vec3 uColor;
  in float vAlpha, vR;
  out vec4 color;
  void main() {
    float d = length(gl_PointCoord - .5) * (vR * 2. + 2.);
    float a = vAlpha * clamp(vR + .5 - d, 0., 1.);
    color = vec4(uColor * a, a);
  }`;

  /* ------------------------------------------------------------- strands -- */
  const COUNTS = [34, 112, 84, 58, 62];
  function strands(density) {
    const out = [];
    COUNTS.forEach((count, g) => {
      const total = Math.round(count * density);
      // Three nested shells, evenly spaced so the crossings stay regular.
      [[1, 0.6], [0.72, 0.28], [0.44, 0.12]].forEach(([shell, share], s) => {
        const n = Math.max(3, Math.round(total * share));
        for (let i = 0; i < n; i++)
          out.push(g, ((i + s / 3) / n) * Math.PI * 2, shell, (i * 0.618 + g * 0.37) % 1);
      });
    });
    return new Float32Array(out);
  }
  const cores = new Float32Array([1, 2, 3, 4, 0].flatMap((g) => [g, 0, 0, 0.5]));

  /* ------------------------------------------------------------ renderer -- */
  // Embedded browsers may offer Canvas 2D without WebGL. Sample the same cable
  // more sparsely, with a two-megapixel limit on the backing store.
  function createCanvasRenderer(canvas) {
    const ctx = canvas.getContext("2d");
    if (!ctx || typeof Path2D === "undefined") return null;
    const styles = getComputedStyle(root);
    const ink = styles.getPropertyValue("--ink");
    const request = styles.getPropertyValue("--request");
    const split = (data) => Array.from({ length: data.length / 4 }, (_, i) =>
      data.subarray(i * 4, i * 4 + 4));
    const wires = split(strands(0.41));
    const paths = split(cores);

    return function draw(s) {
      const dpr = Math.min(s.dpr, 2, Math.sqrt(2e6 / (s.width * s.height)));
      const w = Math.round(s.width * dpr);
      const h = Math.round(s.height * dpr);
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, s.width, s.height);
      ctx.lineJoin = "round";
      ctx.strokeStyle = ctx.fillStyle = ink;
      const steps = s.density < 1 ? 60 : 84;
      const points = new Path2D();
      function trace(strand) {
        const [g, , shell, seed] = strand;
        const line = sections[g][10], dot = sections[g][11];
        const core = !shell;
        let prevX, prevY, tone;
        ctx.beginPath();
        for (let i = -1; i <= steps + 1; i++) {
          const v = i < 0 ? -s.overrun : i > steps ? s.overrun : 2 * i / steps - 1;
          const [x, y, z, bell, shade] = locate(g, v, 0, 0, strand);
          const near = clamp(0.5 + z * 0.55);
          // Group adjacent segments by tone so the lit side stays fine and pale.
          const next = core ? 1 : Math.round(5 * (0.75 * shade + 0.25 * near)) / 5;
          if (next !== tone) {
            if (i !== -1) {
              ctx.lineTo(prevX, prevY);
              ctx.stroke();
              ctx.beginPath();
              ctx.moveTo(prevX, prevY);
            }
            tone = next;
            ctx.globalAlpha = core ? 1 : line * (0.23 + 0.7 * tone) * (0.4 + 0.6 * near);
            ctx.lineWidth = s.fine * (core ? 1.85 : 0.42 + 1.45 * tone * tone);
          }
          if (i > 0 && i <= steps) {
            ctx.quadraticCurveTo(prevX, prevY, (prevX + x) / 2, (prevY + y) / 2);
          } else ctx.lineTo(x, y);
          prevX = x;
          prevY = y;
          if (!core && dot && bell > 0.1 && (i + Math.floor(seed * 4)) % 2 === 0) {
            const r = Math.min(1, 4 * bell) * dot * s.fine * (0.35 + 1.7 * shade ** 2) * (0.7 + 0.5 * near);
            points.moveTo(x + r, y);
            points.arc(x, y, r, 0, 2 * Math.PI);
          }
        }
        ctx.stroke();
      }
      for (const strand of wires) trace(strand);
      ctx.globalAlpha = 0.76;
      ctx.fill(points);
      ctx.strokeStyle = ctx.fillStyle = request;
      for (const strand of paths) {
        trace(strand);
        for (let i = 0; i < 3; i++) {
          const t = ((i + strand[0] * 0.618) / 3 + s.flow / 30) % 1;
          const [x, y] = locate(strand[0], (2 * t - 1) * s.overrun, 0, 0, strand);
          ctx.beginPath();
          ctx.arc(x, y, 3.25 * s.fine, 0, 2 * Math.PI);
          ctx.fill();
        }
      }
    };
  }

  function createRenderer(canvas) {
    let gl;
    try {
      gl = canvas.getContext("webgl2", { antialias: false, alpha: true, powerPreference: "low-power" });
    } catch {
      // Some embedded browsers throw instead of returning null for an unsupported context.
    }
    if (!gl) return createCanvasRenderer(canvas);
    const compile = (vs, fs) => {
      const program = gl.createProgram();
      for (const [type, source] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
        const shader = gl.createShader(type);
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        gl.attachShader(program, shader);
      }
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
      const names = {};
      for (let i = gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS) - 1; i >= 0; i--) {
        const { name } = gl.getActiveUniform(program, i);
        names[name.replace("[0]", "")] = gl.getUniformLocation(program, name);
      }
      return { program, names };
    };
    const line = compile(LINE_VS, LINE_FS);
    const dot = compile(DOT_VS, DOT_FS);
    if (!line || !dot) return null;
    const mesh = (data) => {
      const vao = gl.createVertexArray();
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0);
      gl.vertexAttribDivisor(0, 1);
      return { vao, count: data.length / 4 };
    };
    const core = mesh(cores);
    let all = null;
    let density = 0;
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

    return function draw(s) {
      if (gl.isContextLost()) return;
      if (s.density !== density) all = mesh(strands((density = s.density)));
      const w = Math.round(s.width * s.dpr);
      const h = Math.round(s.height * s.dpr);
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      gl.viewport(0, 0, w, h);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      const use = ({ program, names: u }) => {
        gl.useProgram(program);
        gl.uniform4fv(u.G, params);
        gl.uniform2f(u.uSize, s.width, s.height);
        gl.uniform2f(u.uCentre, s.cx, s.cy);
        gl.uniform2f(u.uPointer, s.px, s.py);
        gl.uniform4f(u.uView, s.yaw, s.pitch, view.bend, view.cord);
        gl.uniform4f(u.uAxis, s.half, s.overrun, Math.cos(s.tilt), Math.sin(s.tilt));
        gl.uniform4f(u.uTouch, s.touch, s.reach, s.tremble, s.time);
        gl.uniform1fv(u.uFocus, s.focus);
        gl.uniform1f(u.uScale, s.scale);
        gl.uniform1f(u.uDpr, s.dpr);
        gl.uniform1f(u.uSpin, s.spin);
        gl.uniform1f(u.uFine, s.fine);
        return u;
      };
      const drawLines = (m, isCore, color) => {
        const u = use(line);
        gl.bindVertexArray(m.vao);
        gl.uniform1f(u.uSteps, s.steps);
        gl.uniform1f(u.uCore, isCore);
        gl.uniform3fv(u.uColor, color);
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 2 * (s.steps + 1), m.count);
      };
      const drawDots = (m, isCore, color, dots, flow) => {
        const u = use(dot);
        gl.bindVertexArray(m.vao);
        gl.uniform1f(u.uDots, dots);
        gl.uniform1f(u.uFlow, flow);
        gl.uniform1f(u.uCore, isCore);
        gl.uniform3fv(u.uColor, color);
        gl.drawArraysInstanced(gl.POINTS, 0, dots, m.count);
      };
      drawLines(all, 0, s.ink);
      drawLines(core, 1, s.accent);
      drawDots(all, 0, s.ink, s.dots, s.flow / s.dots);
      drawDots(core, 1, s.accent, 3, s.flow / 30);
    };
  }

  /* ---------------------------------------------------------------- page -- */
  const hero = $(".hero");
  const canvas = $("canvas", hero);
  const field = $(".field", hero);
  const radios = $$('input[name="step"]', hero);
  const notes = $$(".note", hero);
  const marker = $(".rule i", hero);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const tags = $$(".tag", hero).map((el) => {
    const read = (at) => at.split(" ").map(Number);
    const wide = read(el.dataset.at);
    return { el, state: wide[0], wide, tall: el.dataset.tall ? read(el.dataset.tall) : wide, w: 0, h: 0 };
  });
  const rgb = (name) => {
    const hex = getComputedStyle(root).getPropertyValue(name).trim();
    return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  };

  const scene = {
    width: 1, height: 1, dpr: 1, cx: 0, cy: 0, scale: 1, tilt: 0,
    yaw: 0, pitch: 0, half: 1, overrun: 1, px: -999, py: -999, touch: 0, reach: 150,
    tremble: 0, time: 0, spin: 0, flow: 0, fine: 1, density: 1, steps: 240, dots: 52,
    focus: new Float32Array(GROUPS), ink: rgb("--ink"), accent: rgb("--request"),
  };
  let draw = null;
  let step = Math.max(0, radios.findIndex((r) => r.checked));
  let ruleWidth = 0;
  let centre = [0, 0];
  let limits = [0, 0]; // Labels stay between these heights.
  let fits = STATES.map(() => [1, 0, 0]);
  let run = 1;
  let leaning = false;
  let labelled = true;
  let quality = 1;

  const AROUND = [[1, 0], [0.7, 0.7], [0, 1], [-0.7, 0.7], [-1, 0], [-0.7, -0.7], [0, -1], [0.7, -0.7]];

  // Damped springs. Each remembers where it is, so new input bends a movement
  // already under way instead of restarting it.
  const spring = (x) => ({ x, v: 0, to: x });
  const pull = (s, w, dt, damp = 1) => {
    s.v += (w * w * (s.to - s.x) - 2 * damp * w * s.v) * dt;
    s.x += s.v * dt;
    if (Math.abs(s.to - s.x) + Math.abs(s.v) < 0.003) {
      s.x = s.to;
      s.v = 0;
      return false;
    }
    return true;
  };
  const progress = spring(0); // Opens on the undivided cable, then moves to `step`.
  const yaw = spring(0);
  const pitch = spring(0);
  const touch = spring(0);
  const pace = spring(1);
  const focus = Array.from({ length: GROUPS }, () => spring(0));
  let speed = 2.4; // Unhurried until the visitor takes over.
  let last = 0;
  let raf = 0;
  let active = 0;
  let seen = true;
  let drag = null;

  // Shared projection for labels, pointer hit testing and the Canvas 2D strands.
  function locate(g, v, ly = 0, lz = 0, strand) {
    const [oy, oz, c, R, hl, hr, twist, waist, ruled, depth, , , fork, join, wind, straight] = sections[g];
    const w = (v - c) / (v < c ? hl : hr);
    const m = clamp(Math.abs(w));
    const bell = mix(0.5 + 0.5 * Math.cos(Math.PI * m), 1 - m, ruled);
    const lit = scene.focus[g];
    let shade = 0;
    if (strand) {
      const angle = strand[1] + twist * (1 - 0.35 * lit) * Math.sin(clamp(w, -1, 1) * Math.PI / 2)
        + scene.spin * (0.6 + 0.4 * Math.sin(g * 2.4)) + v * Math.PI;
      shade = clamp(0.5 - 0.48 * Math.cos(angle) - 0.28 * Math.sin(angle));
      ly = strand[2] * Math.cos(angle);
      lz = strand[2] * Math.sin(angle) * depth;
    }
    const radius = view.cord + R * (1 + 0.2 * lit) * bell * (1 - waist * Math.exp(-w * w * 9));
    const near = smooth(fork, mix(c - 0.3 * hl, c, straight), v);
    const far = 1 - smooth(c + 0.3 * hr, join, v);
    const open = near * mix(far, 1 - clamp((v - c) / Math.max(join - c, 0.01)), straight) * (1 + 0.06 * lit);
    const a = Math.PI * wind * v;
    const y = (oy * Math.cos(a) - oz * Math.sin(a)) * open + ly * radius;
    const z = (oy * Math.sin(a) + oz * Math.cos(a)) * open + lz * radius;
    let p = [scene.half * v, y, z];
    if (view.bend > 0.001) {
      const turn = view.bend * Math.PI;
      const r = scene.half / turn;
      const t = turn * v;
      p = [r * Math.sin(t) - Math.sin(t) * y, r * (Math.sin(turn) / turn - Math.cos(t)) + Math.cos(t) * y, z];
    }
    let [X, Y, Z] = p;
    [Y, Z] = [Math.cos(scene.pitch) * Y - Math.sin(scene.pitch) * Z, Math.sin(scene.pitch) * Y + Math.cos(scene.pitch) * Z];
    [X, Z] = [Math.cos(scene.yaw) * X - Math.sin(scene.yaw) * Z, Math.sin(scene.yaw) * X + Math.cos(scene.yaw) * Z];
    const k = (4.6 / (4.6 - 1.5 * Math.tanh(Z / 1.5))) * scene.scale;
    const cos = Math.cos(scene.tilt);
    const sin = Math.sin(scene.tilt);
    let px = scene.cx + (X * cos - Y * sin) * k;
    let py = scene.cy - (X * sin + Y * cos) * k;
    if (strand && (scene.touch || scene.tremble)) {
      const dx = px - scene.px, dy = py - scene.py;
      const distance = Math.hypot(dx, dy);
      const d2 = (distance / scene.reach) ** 2;
      const push = scene.touch * Math.exp(-2 * d2) * (0.55 + 0.9 * strand[3])
        * (0.7 + 0.5 * Z) * scene.reach * 0.42 / (distance + 6);
      const wave = scene.tremble * Math.exp(-0.5 * d2) * Math.sin(strand[3] * 40 + scene.time * 34) * 7;
      px += dx * push - sin * wave;
      py += dy * push + cos * wave;
    }
    return [px, py, Z, bell, shade];
  }

  // Labels sit clear of the strands: the highest or lowest point of a stretch of body.
  function rim([, g, from, to, side]) {
    let best = null;
    // Group -1 means the whole cable.
    for (let n = g < 0 ? 0 : g; n <= (g < 0 ? GROUPS - 1 : g); n++)
      for (let i = 0; i <= 12; i++)
        for (const edge of AROUND) {
          const at = locate(n, mix(from, to, i / 12), edge[0], edge[1]);
          if (!best || (best[1] - at[1]) * side > 0) best = at;
        }
    return best;
  }

  // The size and place at which one state fills its room, found from its silhouette.
  function fit(i, room, run) {
    blend(i);
    scene.yaw = view.yaw;
    scene.pitch = view.pitch;
    scene.cx = scene.cy = 0;
    let box;
    let low = 20;
    let high = room.height / 2;
    for (let n = 0; n < 9; n++) {
      scene.scale = n < 8 ? (low + high) / 2 : low;
      stretch(run);
      box = [Infinity, Infinity, -Infinity, -Infinity];
      for (let g = 0; g < GROUPS; g++)
        for (let v = -0.9; v < 0.95; v += 0.15)
          for (const edge of AROUND) {
            const [x, y] = locate(g, v, edge[0], edge[1]);
            box = [Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x), Math.max(box[3], y)];
          }
      if (box[2] - box[0] <= room.width && box[3] - box[1] <= room.height) low = scene.scale;
      else high = scene.scale;
    }
    return [low, (box[0] + box[2]) / 2, (box[1] + box[3]) / 2];
  }
  function stretch(run) {
    const along = Math.min(run / 2, scene.scale * 2.7) / scene.scale;
    scene.half = mix(along, Math.PI * RING, view.bend);
  }

  function measure() {
    const box = hero.getBoundingClientRect();
    const f = field.getBoundingClientRect();
    scene.width = box.width;
    scene.height = box.height;
    centre = [f.left - box.left + f.width / 2, f.top - box.top + f.height / 2];
    // Level in a wide room, leaning in a tall one so the cable still leaves by the
    // sides, and steep beside the text so it never runs behind the words.
    const beside = f.width < box.width * 0.75;
    const lean = clamp((1.55 - f.width / f.height) / 0.7);
    scene.tilt = beside ? -1.02 : -0.05 - 0.6 * lean;
    leaning = scene.tilt < -0.35;
    labelled = !beside && f.height > 250;
    run = beside ? f.height * 1.1 : (f.width / Math.cos(scene.tilt)) * mix(0.92, 0.84, lean);
    const margin = labelled ? 72 : 24;
    const room = { width: f.width - (beside ? 0 : 8), height: f.height - margin };
    scene.focus.fill(0);
    fits = STATES.map((_, i) => fit(i, room, run));
    limits = [f.top - box.top, f.bottom - box.top + (leaning ? 0 : 30)];
    scene.scale = fits[1][0];
    scene.reach = clamp(scene.scale * 0.62, 90, 190);
    const small = Math.min(box.width, box.height) < 560;
    scene.fine = small ? 0.9 : clamp(scene.scale / 250, 1, 1.25);
    scene.density = small ? 0.62 : 1;
    scene.dots = small ? 40 : 52;
    scene.steps = small ? 170 : 240;
    scene.dpr = Math.max(1, Math.min(devicePixelRatio || 1, small ? 2.5 : 2) * quality);
    ruleWidth = marker.parentElement.clientWidth;
    for (const t of tags) {
      t.w = t.el.offsetWidth;
      t.h = t.el.offsetHeight;
    }
  }

  function paint() {
    const p = clamp(progress.x, 0, LAST);
    blend(p);
    scene.yaw = view.yaw + yaw.x;
    scene.pitch = view.pitch + pitch.x;
    const at = Math.min(LAST - 1, Math.floor(p));
    const t = p - at;
    const [scale, dx, dy] = fits[at].map((x, i) => mix(x, fits[at + 1][i], t * t * (3 - 2 * t)));
    scene.scale = scale;
    scene.cx = centre[0] - dx;
    scene.cy = centre[1] - dy;
    stretch(run);
    const edge = (Math.hypot(scene.width, scene.height) / scene.scale / scene.half) * 1.3;
    scene.overrun = mix(Math.max(1, edge), 1, clamp(view.bend * 1.6));
    scene.touch = touch.x;
    focus.forEach((f, i) => (scene.focus[i] = f.x));
    draw?.(scene);
    marker.style.transform = `translateX(${(progress.x * 0.2 * ruleWidth).toFixed(2)}px)`;
    for (const t of tags) {
      const shown = draw && labelled ? clamp(1 - Math.abs(p - t.state) * 5) : 0;
      t.el.style.opacity = shown;
      if (!shown) continue;
      const spot = leaning ? t.tall : t.wide;
      const [x, y] = rim(spot);
      // Strands part around the pointer, so a label next to it steps aside as well.
      const away = Math.hypot(x - scene.px, y - scene.py) / scene.reach;
      const yielded = scene.touch * Math.exp(-away * away * 2) * scene.reach * 0.5 * spot[4];
      const left = clamp(x - t.w / 2, 16, scene.width - t.w - 16);
      const top = clamp((spot[4] > 0 ? y - t.h - 12 : y + 13) - yielded, limits[0], limits[1] - t.h);
      t.el.style.transform = `translate(${left.toFixed(1)}px, ${top.toFixed(1)}px)`;
    }
  }

  // The form moves while it has energy. Input adds some, and after a few quiet
  // seconds it comes to rest and the loop stops.
  function frame(now) {
    raf = 0;
    const gap = now - last;
    last = now;
    const dt = Math.min(0.032, gap / 1000);
    pace.to = now - active < 1700 || drag ? 1 : 0;
    let moving = false;
    // Two half steps keep the stiff springs stable on slow frames.
    for (let i = 0; i < 2; i++) {
      const h = dt / 2;
      moving = pull(progress, drag?.on ? 16 : speed, h, 0.86) || moving;
      moving = pull(yaw, 4, h) || moving;
      moving = pull(pitch, 4, h) || moving;
      moving = pull(touch, 9, h) || moving;
      moving = pull(pace, 3.6, h) || moving;
      for (const f of focus) moving = pull(f, 5, h) || moving;
    }
    scene.tremble *= Math.exp(-dt * 2.4);
    if (scene.tremble < 0.01) scene.tremble = 0;
    scene.time = (scene.time + dt) % 1000;
    scene.spin += dt * 0.5 * pace.x;
    scene.flow += dt * 1.6 * pace.x;
    paint();
    if (gap < 200) adapt(gap);
    if (seen && (moving || pace.to || pace.x > 0.012 || scene.tremble)) request();
  }
  function request() {
    if (raf || !seen || document.hidden) return;
    raf = requestAnimationFrame(frame);
  }
  function wake() {
    active = performance.now();
    if (calm.matches) return still();
    if (!raf) last = active - 16;
    request();
  }
  function still() {
    cancelAnimationFrame(raf);
    raf = 0;
    for (const s of [yaw, pitch, touch, ...focus]) s.x = s.to = s.v = 0;
    progress.x = step;
    progress.to = step;
    progress.v = 0;
    scene.tremble = 0;
    paint();
  }

  // Drop resolution, never frames, when a device cannot keep up.
  let slow = 0;
  function adapt(gap) {
    slow = clamp(slow + (gap > 26 ? 1 : -0.5), 0, 40);
    if (slow < 40 || quality < 0.6) return;
    quality *= 0.8;
    slow = 0;
    measure();
  }

  function choose(next) {
    next = clamp(Math.round(next), 0, LAST);
    step = next;
    radios[next].checked = true;
    notes.forEach((n, i) => n.classList.toggle("on", i === next));
    if (!drag?.on) progress.to = next;
  }
  radios.forEach((r, i) =>
    r.addEventListener("change", () => {
      speed = 3.6;
      scene.tremble = Math.max(scene.tremble, 0.35);
      choose(i);
      wake();
    }),
  );

  /* Pointer: strands part around it, the nearest body opens, the view leans. */
  function point(e) {
    const box = hero.getBoundingClientRect();
    const x = e.clientX - box.left;
    const y = e.clientY - box.top;
    if (touch.to) {
      const rate = Math.hypot(x - scene.px, y - scene.py) / 60;
      scene.tremble = Math.min(1, scene.tremble + rate * 0.12);
    }
    scene.px = x;
    scene.py = y;
    touch.to = 1;
    yaw.to = (x / scene.width - 0.5) * 0.5;
    pitch.to = (y / scene.height - 0.5) * 0.42;
    let near = -1;
    let best = scene.scale * 0.75;
    for (let g = 0; g < GROUPS; g++) {
      const [cx, cy] = locate(g, params[g * FIELDS + 2]);
      const d = Math.hypot(cx - x, cy - y);
      if (d < best) [best, near] = [d, g];
    }
    focus.forEach((f, g) => (f.to = near < 0 ? 0 : g === near ? 1 : -0.35));
    wake();
  }
  function leave() {
    touch.to = yaw.to = pitch.to = 0;
    for (const f of focus) f.to = 0;
    wake();
  }
  function release(e) {
    if (!drag || (e.type !== "blur" && e.pointerId !== drag.id)) return;
    // A touch on a radio can transfer its implicit capture to the whole rule.
    if (e.type === "lostpointercapture" && e.target !== drag.surface) return;
    const { id, on, rate, start, surface, rule } = drag;
    drag = null;
    surface.classList.remove("held");
    if (e.type !== "pointerup") {
      if (surface.hasPointerCapture(id)) surface.releasePointerCapture(id);
      // An interrupted gesture settles on the selected step without a flick.
      progress.v = 0;
      progress.to = step;
      leave();
      return;
    }
    if (on) {
      const thrown = clamp(rate * 0.18, -0.6, 0.6);
      // A deliberate flick moves at least one step.
      const goal = Math.abs(thrown) > 0.2 && Math.round(progress.to + thrown) === start ? start + Math.sign(thrown) : progress.to + thrown;
      choose(goal);
    } else if (!rule) scene.tremble = 1;
    if (e.pointerType === "touch") leave();
    else wake();
  }
  hero.addEventListener("pointermove", (e) => {
    if (!e.isPrimary || calm.matches) {
      if (!drag) return;
    }
    if (drag && e.pointerId === drag.id) {
      const dx = e.clientX - drag.x;
      if (!drag.on && Math.abs(dx) > 7) {
        drag.on = true;
        drag.x = e.clientX;
        drag.t = e.timeStamp;
        drag.surface.setPointerCapture(e.pointerId);
        drag.surface.classList.add("held");
        speed = 4.2;
      } else if (drag.on) {
        // The form follows a swipe. The marker follows the pointer.
        const unit = drag.rule ? ruleWidth * 0.2 : -clamp(scene.width * 0.3, 110, 300);
        const to = clamp(drag.from + dx / unit, -0.12, LAST + 0.12);
        const dt = Math.max(1, e.timeStamp - drag.t) / 1000;
        drag.rate = mix(drag.rate, (to - progress.to) / dt, 0.4);
        drag.t = e.timeStamp;
        progress.to = to;
        if (Math.round(clamp(to, 0, LAST)) !== step) choose(to);
      }
    }
    if (calm.matches) return wake();
    if (drag ? !drag.rule : e.pointerType !== "touch") point(e);
    else wake();
  });
  hero.addEventListener("pointerleave", () => drag || leave());
  const steps = $(".steps", hero);
  for (const surface of [canvas, steps])
    surface.addEventListener("pointerdown", (e) => {
      if (!e.isPrimary || e.button) return;
      const rule = surface === steps;
      drag = { id: e.pointerId, x: e.clientX, t: e.timeStamp, from: progress.to, start: step, rate: 0, on: false, surface, rule };
      if (!calm.matches && !rule) point(e);
    });
  addEventListener("pointerup", release);
  addEventListener("pointercancel", release);
  addEventListener("lostpointercapture", release);
  addEventListener("blur", release);

  let scrolled = scrollY;
  addEventListener(
    "scroll",
    () => {
      const by = clamp(scrollY - scrolled, -80, 80);
      scrolled = scrollY;
      if (calm.matches || !seen) return;
      scene.spin += by * 0.0022;
      wake();
    },
    { passive: true },
  );

  function start() {
    try {
      draw = createRenderer(canvas);
    } catch {
      draw = null;
    }
    hero.classList.toggle("flat", !draw);
  }
  function lost(e) {
    if (e.type === "webglcontextlost") e.preventDefault();
    draw = null;
    hero.classList.add("flat");
    paint();
  }
  function restored() {
    start();
    wake();
  }
  canvas.addEventListener("webglcontextlost", lost);
  canvas.addEventListener("webglcontextrestored", restored);
  canvas.addEventListener("contextlost", lost);
  canvas.addEventListener("contextrestored", restored);

  choose(step);
  root.classList.add("js");
  start();
  measure();
  if (calm.matches) still();
  else paint();
  canvas.classList.add("on");
  wake();
  const resized = new ResizeObserver(() => {
    measure();
    paint();
  });
  resized.observe(hero);
  resized.observe(field);
  document.fonts?.ready.then(() => {
    measure();
    paint();
  });
  new IntersectionObserver(([entry]) => {
    seen = entry.isIntersecting;
    if (seen) wake();
  }).observe(hero);
  document.addEventListener("visibilitychange", () => document.hidden || wake());
  calm.addEventListener("change", wake);

  /* ------------------------------------------------------------- install -- */
  const tabs = $$(".hosts [role=tab]");
  const pick = (tab, move) => {
    for (const t of tabs) {
      const on = t === tab;
      t.setAttribute("aria-selected", on);
      t.tabIndex = on ? 0 : -1;
      document.getElementById(t.getAttribute("aria-controls")).hidden = !on;
    }
    if (move) tab.focus();
  };
  for (const tab of tabs) {
    const panel = document.getElementById(tab.getAttribute("aria-controls"));
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tab.id);
    tab.addEventListener("click", () => pick(tab));
    tab.addEventListener("keydown", (e) => {
      const to = { ArrowRight: 1, ArrowLeft: -1, Home: -tabs.indexOf(tab), End: tabs.length - 1 - tabs.indexOf(tab) }[e.key];
      if (to === undefined) return;
      e.preventDefault();
      pick(tabs[(tabs.indexOf(tab) + to + tabs.length) % tabs.length], true);
    });
  }
  pick(tabs[0]);

  async function copy(text) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      const box = document.createElement("textarea");
      box.value = text;
      box.style.cssText = "position:fixed;top:0;opacity:0";
      document.body.append(box);
      box.select();
      const ok = document.execCommand("copy");
      box.remove();
      return ok;
    }
  }
  for (const button of $$(".copy")) {
    let timer;
    button.addEventListener("click", async () => {
      const lines = $$("code span", button.parentElement);
      const ok = await copy(lines.map((l) => l.textContent.trim()).join("\n"));
      button.focus({ preventScroll: true });
      button.textContent = ok ? "Copied" : "Select text";
      $("#status").textContent = ok ? "Commands copied" : "Copy failed. Select the commands instead.";
      clearTimeout(timer);
      timer = setTimeout(() => {
        button.textContent = "Copy";
        $("#status").textContent = "";
      }, 2200);
    });
  }

  /* -------------------------------------------------------------- skills -- */
  const dialog = $("#skills");
  const opener = $('[data-open="skills"]');
  opener.setAttribute("aria-haspopup", "dialog");
  const open = () => {
    if (dialog.open) return;
    dialog.showModal();
    $("#skills-title").focus({ preventScroll: true });
    dialog.scrollTop = 0;
  };
  opener.addEventListener("click", (e) => {
    e.preventDefault();
    open();
  });
  dialog.addEventListener("click", (e) => {
    if (e.target !== dialog) return;
    const box = dialog.getBoundingClientRect();
    if (e.clientX < box.left) dialog.close();
  });
  if (location.hash === "#skills") open();
})();
