// Landscape engraver. Projects a rolling, sewn landscape and prints it with stitch marks only.
// Deterministic for a given seed. No dependencies.
// Both compositions depend on the order of calls to the random generator.
export function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const lerp = (a, b, t) => a + (b - a) * t,
  clamp = (x, a, b) => Math.max(a, Math.min(b, x)),
  smoothstep = (a, b, x) => {
    const t = clamp((x - a) / (b - a), 0, 1);
    return t * t * (3 - 2 * t);
  };

// Project terrain points (x, z) onto the page. Local coordinates (u, v) follow the seam.
export function render(P) {
  const R = rng(P.seed),
    { W, Hh, f, cx, hy, cam } = P,
    INK = P.ink,
    PAPER = P.paper;
  const g = (x, z, a, mx, mz, sx, sz) =>
    a * Math.exp(-(((x - mx) / sx) ** 2) - ((z - mz) / sz) ** 2);
  const h = (x, z) =>
    P.hills.reduce((s, q) => s + g(x, z, ...q), 0) +
    P.roll *
      (Math.sin(x / 61 + 1.3 + z / 140) * Math.sin(z / 73 + 0.4) +
        0.45 * Math.sin(x / 29 + z / 47)) *
      smoothstep(60, 260, z);
  const S = P.seam;
  const uv = (u, v) => [u + S(v), v];
  const proj = (x, z) => [cx + (f * x) / z, hy - (f * (h(x, z) - cam)) / z];

  // Store each column’s visible skyline from near to far, sampling more often near the camera.
  const Z0 = P.z0,
    Z1 = P.z1,
    NZ = 1400,
    NC = Math.ceil(W / 2) + 2,
    zk = (k) => Z0 * Math.pow(Z1 / Z0, k / (NZ - 1)),
    kz = (z) => (Math.log(z / Z0) / Math.log(Z1 / Z0)) * (NZ - 1);
  const buf = new Float32Array(NC * NZ);
  for (let c = 0; c < NC; c++) {
    const t = (c * 2 - cx) / f;
    let m = 1e9;
    for (let k = 0; k < NZ; k++) {
      const z = zk(k);
      m = Math.min(m, hy - (f * (h(t * z, z) - cam)) / z);
      buf[c * NZ + k] = m;
    }
  }
  const vis = (px, py, z) => {
    if (px < -20 || px > W + 20 || py > Hh + 30) return false;
    const c = clamp(Math.round(px / 2), 0, NC - 1),
      k = Math.floor(kz(z)) - 6;
    if (k < 0) return true;
    return py <= buf[c * NZ + Math.min(k, NZ - 1)] + 0.7;
  };

  // Estimate the surface normal from neighboring heights to shade the stitches.
  const lx = P.light;
  const shade = (x, z) => {
    const e = 1.5,
      dx = (h(x + e, z) - h(x - e, z)) / (2 * e),
      dz = (h(x, z + e) - h(x, z - e)) / (2 * e);
    const n = Math.hypot(dx, 1, dz);
    return (-dx * lx[0] + lx[1] - dz * lx[2]) / n;
  };
  const near = (z) => 1 - smoothstep(Math.log(P.lod[0]), Math.log(P.lod[1]), Math.log(z));

  // Group strokes by color and width so each group needs only one SVG path.
  const WC = [];
  for (let w = 0.45; w < 30; w *= 1.22) WC.push(w);
  const cls = (w) => {
    let b = 0;
    for (let i = 0; i < WC.length; i++) if (WC[i] <= w * 1.1) b = i;
    return b;
  };
  const Q = P.q || 4;
  let nMarks = 0;
  const F = (n) => Math.round(n * Q);
  const layer = () => ({ m: new Map() });
  const add = (L, col, w, x1, y1, x2, y2) => {
    const k = col + "|" + cls(w);
    let a = L.m.get(k);
    if (!a) L.m.set(k, (a = []));
    a.push([F(x1), F(y1), F(x2), F(y2)]);
    nMarks++;
  };
  const num = (a, b) => a + (b < 0 ? "" + b : " " + b);
  const dump = (L) => {
    let s = "";
    for (const [k, a] of L.m) {
      const [col, w] = k.split("|");
      let d = "",
        px = 0,
        py = 0;
      for (const [x1, y1, x2, y2] of a) {
        if (x1 === x2 && y1 === y2) continue;
        d += (d ? "m" : "M") + num(x1 - px, y1 - py) + "l" + num(x2 - x1, y2 - y1);
        px = x2;
        py = y2;
      }
      if (d) s += `<path stroke="${col}" stroke-width="${+(WC[w] * Q).toFixed(1)}" d="${d}"/>`;
    }
    return s;
  };

  // Lay out a gap along the seam, then add parcels on both sides of it.
  const parcels = [];
  for (let r = 0; r < P.rows.length - 1; r++) {
    const v0 = P.rows[r],
      v1 = P.rows[r + 1],
      t0 = P.tilt[r],
      t1 = P.tilt[r + 1];
    {
      const ua = P.gap * (v0 / 200 + 0.35);
      parcels.push({
        gapStrip: true,
        c: [
          [-ua * 1.02, v0],
          [ua * 1.02, v0],
          [ua * 1.02, v1 * 1.02],
          [-ua * 1.02, v1 * 1.02],
        ],
        r,
        side: 0,
        ua: 0,
        ub: ua,
        rand: [0, 0, 0, 0, 0],
      });
    }
    for (const side of [-1, 1]) {
      let u = P.gap * (v0 / 200 + 0.35);
      const uMax = (((P.reach || 0.62) * W) / f) * v1 + 120;
      let guard = 0;
      while (u < uMax && guard++ < 30) {
        const i = guard - 1;
        const w = lerp(P.pw[0], P.pw[1], R()) * Math.pow(v0 / 200, 0.62);
        const ua = u,
          ub = u + w;
        u = ub;
        const j = () => 1 + (R() - 0.5) * 0.16;
        const c = [
          [side * ua, v0 + t0 * side * ua],
          [side * ub * (ua === u ? 1 : j()), v0 + t0 * side * ub],
          [side * ub, v1 + t1 * side * ub],
          [side * ua, v1 + t1 * side * ua],
        ];
        parcels.push({ c, r, side, i, ua, ub, rand: [R(), R(), R(), R(), R()] });
      }
    }
  }

  // Interpolate the corners of each parcel in local coordinates before applying the seam.
  const bil = (c, s, t) => {
    const a = (1 - s) * (1 - t),
      b = s * (1 - t),
      d = s * t,
      e = (1 - s) * t;
    return [
      a * c[0][0] + b * c[1][0] + d * c[2][0] + e * c[3][0],
      a * c[0][1] + b * c[1][1] + d * c[2][1] + e * c[3][1],
    ];
  };
  const world = (p, s, t) => {
    const [u, v] = bil(p.c, s, t);
    return uv(u, Math.max(v, Z0 * 0.6));
  };
  parcels.sort(
    (a, b) =>
      b.c[0][1] +
      b.c[1][1] +
      b.c[2][1] +
      b.c[3][1] -
      (a.c[0][1] + a.c[1][1] + a.c[2][1] + a.c[3][1]),
  );
  let out = "";
  const treeAt = (L0, x, z, hgt, kind) => {
    const L = layer();
    L0.trees = L0.trees || [];
    const [bx, by] = proj(x, z);
    if (!vis(bx, by, z)) return;
    const k = f / z,
      H = hgt * k;
    if (H < 3 || bx < -40 || bx > W + 40) return;
    const w = kind === "p" ? H * 0.2 : H * 0.42;
    const step = Math.max(1.7, H / 18);
    // Mask the field behind each crown before drawing its marks.
    const cyy = kind === "p" ? by - H * 0.52 : by - H * 0.58,
      ry = kind === "p" ? H * 0.5 : H * 0.42;
    L.ex = `<ellipse cx="${F(bx)}" cy="${F(cyy)}" rx="${F(w + 0.8)}" ry="${F(ry + 0.8)}" fill="${PAPER}"/>`;
    for (let y = -ry; y < ry; y += step) {
      const half = w * Math.sqrt(1 - (y / ry) ** 2);
      const seg = Math.max(2, step * 1.3);
      for (let xx = -half + R() * seg * 0.5; xx < half; xx += seg) {
        const lit = clamp(0.5 - (xx / w) * 0.55 + (y / ry) * -0.35 + (R() - 0.5) * 0.35, 0, 1);
        const cov = lerp(0.98, 0.24, lit);
        const x0 = bx + xx,
          y0 = cyy + y;
        add(L, P.tree || INK, step * cov, x0, y0, x0 + seg * 0.6, y0 - step * 0.35);
      }
    }
    if (kind !== "p") add(L, INK, Math.max(0.6, H * 0.035), bx, by, bx, cyy + ry * 0.7);
    // cast shadow
    const sl = H * 1.1;
    for (let i = 0; i < 3; i++)
      add(
        L,
        INK,
        step * 0.6,
        bx + i * step * 0.8,
        by + i * step * 0.55,
        bx + sl * (1 - i * 0.22),
        by + sl * 0.1 + i * step * 0.55,
      );
    L0.trees.push([z, L]);
  };

  // Draw the parcels back to front, tracing their edges along the terrain.
  for (const p of parcels) {
    const mid = world(p, 0.5, 0.5);
    const st = p.gapStrip ? {} : P.style(p, mid, R);
    const L = layer();
    const pts = [];
    const N = 14;
    for (let i = 0; i < N; i++) pts.push([i / N, 0]);
    for (let i = 0; i < N; i++) pts.push([1, i / N]);
    for (let i = 0; i < N; i++) pts.push([1 - i / N, 1]);
    for (let i = 0; i < N; i++) pts.push([0, 1 - i / N]);
    const pp = pts.map(([s, t]) => {
      const [x, z] = world(p, s, t);
      return proj(x, z);
    });
    if (
      pp.every((q) => q[0] < -30) ||
      pp.every((q) => q[0] > W + 30) ||
      pp.every((q) => q[1] > Hh + 30)
    )
      continue;
    const poly = (q) => {
      let d = "",
        px = 0,
        py = 0;
      q.forEach(([x, y], i) => {
        x = F(clamp(x, -300, W + 300));
        y = F(clamp(y, -50, Hh + 200));
        d += (i ? "l" : "M") + num(x - px, y - py);
        px = x;
        py = y;
      });
      return d + "z";
    };
    out += `<path stroke="${PAPER}" stroke-width="${1.4 * Q}" fill="${PAPER}" d="${poly(pp)}"/>`; // the stroke hides hairlines between neighbours
    if (p.gapStrip) continue;
    const near01 = near(mid[1]);
    const ms = P.margin / Math.max(20, p.ub - p.ua),
      mt = P.margin / Math.max(20, Math.abs(p.c[3][1] - p.c[0][1]));
    if (st.fill) {
      const q = pts
        .map(([s, t]) => [lerp(ms, 1 - ms, s), lerp(mt, 1 - mt, t)])
        .map(([s, t]) => {
          const [x, z] = world(p, s, t);
          return proj(x, z);
        });
      out += `<path stroke="none" fill="${st.fill}" d="${poly(q)}"/>`;
    }

    // Project the corners onto the furrow normal to find the full span of rows.
    const th = st.angle,
      ca = Math.cos(th),
      sa = Math.sin(th); // direction (ca,sa) in (s,t); normal (-sa,ca)
    const cn = [
      [0, 0],
      [1, 0],
      [1, 1],
      [0, 1],
    ].map(([s, t]) => -sa * s + ca * t);
    const n0 = Math.min(...cn),
      n1 = Math.max(...cn);
    // Sample projected spacing across the field to keep the furrows legible in perspective.
    const P0 = (s, t) => {
      const [x, z] = world(p, s, t);
      return [...proj(x, z), x, z];
    };
    const perp = (s, t, d) => {
      const a = P0(s, t),
        b = P0(s + ca * 0.01, t + sa * 0.01),
        c = P0(s - sa * d, t + ca * d);
      const dx = b[0] - a[0],
        dy = b[1] - a[1],
        l = Math.hypot(dx, dy) || 1;
      return Math.abs((c[0] - a[0]) * dy - (c[1] - a[1]) * dx) / l;
    };
    let acc = 0,
      cnt = 0;
    for (const s of [0.25, 0.5, 0.75])
      for (const t of [0.2, 0.45, 0.7]) {
        acc += perp(s, t, 0.01);
        cnt++;
      }
    const per = acc / cnt / 0.01;
    const tgt = lerp(P.space[1], P.space[0], near01) * (st.space || 1);
    const n = clamp(Math.round(((n1 - n0) * per) / tgt), 2, 170);
    for (let i = 0; i < n; i++) {
      const c = lerp(n0, n1, (i + 0.5) / n); // line: point = c*normal + q*dir
      let q0 = -1e9,
        q1 = 1e9;
      const bs = -sa * c,
        bt = ca * c;
      for (const [b, d, lo, hi] of [
        [bs, ca, ms, 1 - ms],
        [bt, sa, mt, 1 - mt],
      ]) {
        if (Math.abs(d) < 1e-6) {
          if (b < lo || b > hi) {
            q0 = 1;
            q1 = 0;
          }
        } else {
          let a = (lo - b) / d,
            e = (hi - b) / d;
          if (a > e) [a, e] = [e, a];
          q0 = Math.max(q0, a);
          q1 = Math.min(q1, e);
        }
      }
      if (q1 - q0 < 0.01) continue;
      // Measure distance along the projected row to place the stitches at screen intervals.
      const NS = 90;
      let prev = null,
        al = 0;
      const path = [];
      for (let k = 0; k <= NS; k++) {
        const q = lerp(q0, q1, k / NS),
          s = bs + ca * q,
          t = bt + sa * q;
        const a = P0(s, t);
        if (prev) al += Math.hypot(a[0] - prev[0], a[1] - prev[1]);
        path.push([al, a, s, t]);
        prev = a;
      }
      const at = (l) => {
        let lo = 1,
          hi = NS;
        while (lo < hi) {
          const md = (lo + hi) >> 1;
          if (path[md][0] < l) lo = md + 1;
          else hi = md;
        }
        const A = path[lo - 1],
          B = path[lo],
          e = (l - A[0]) / (B[0] - A[0] || 1);
        return {
          x: lerp(A[1][0], B[1][0], e),
          y: lerp(A[1][1], B[1][1], e),
          wx: lerp(A[1][2], B[1][2], e),
          wz: lerp(A[1][3], B[1][3], e),
          s: lerp(A[2], B[2], e),
          t: lerp(A[3], B[3], e),
        };
      };
      let l = R() * 4;
      const base = lerp(P.dash[1], P.dash[0], near01) * (st.dash || 1);
      let guard = 0;
      while (l < al && guard++ < 600) {
        const m0 = at(l);
        const D = base * (0.8 + R() * 0.45);
        const e = Math.min(al, l + D);
        if (e - l < D * 0.35) break;
        const b = at(e),
          mm = at((l + e) / 2);
        if (vis(mm.x, mm.y, mm.wz)) {
          const lit = clamp(shade(mm.wx, mm.wz) + P.cloud(mm.wx, mm.wz), 0, 1);
          let cov = st.tone(lit, mm);
          cov *= 0.93 + R() * 0.14;
          const sp = (n1 - n0) / n;
          const w = Math.min(
            Math.max(P.minw || 0.5, perp(mm.s, mm.t, sp) * cov),
            (e - l) * (P.fat || 0.36),
          );
          const gap = Math.min(base * 0.34, 1.2 + w * 0.95);
          // slant like a sewn stitch
          const dx = b.x - m0.x,
            dy = b.y - m0.y;
          const sl = P.slant * (st.slant ?? 1) * Math.min(1, (w / (Math.hypot(dx, dy) || 1)) * 1.6);
          const nx = -dy * sl,
            ny = dx * sl;
          const inset = Math.min(0.32, (w * 0.42) / (Math.hypot(dx, dy) || 1));
          add(
            L,
            st.color(lit, mm),
            w,
            m0.x + dx * inset - nx * 0.5,
            m0.y + dy * inset - ny * 0.5,
            b.x - dx * inset + nx * 0.5,
            b.y - dy * inset + ny * 0.5,
          );
          l = e + gap;
        } else l = e + 2;
      }
    }
    // hedgerow trees along the far edge
    if (st.trees) {
      const T = st.trees;
      for (let i = 0; i < T.n; i++) {
        const s = lerp(0.04, 0.96, (i + 0.5 + (R() - 0.5) * 0.5) / T.n);
        const [x, z] = T.side ? world(p, T.side === 2 ? 0.985 : 0.015, s) : world(p, s, 0.985);
        if (Math.abs(x - S(z)) < P.gap * (z / 200 + 0.35) + T.h * (P.clear || 1.2)) continue;
        treeAt(L, x, z, T.h * (0.7 + R() * 0.55), T.kind);
      }
    }
    // Draw trees over the field, starting with the most distant trees.
    out += dump(L);
    if (L.trees) for (const [, T] of L.trees.sort((a, b) => b[0] - a[0])) out += T.ex + dump(T);
  }

  // Draw the visible runs of the seam, then sew stitches over them from far to near.
  let seam = "";
  {
    const X = (n) => +(n * Q).toFixed(0);
    const tan = (v) => {
      const e = 2,
        d = (S(v + e) - S(v - e)) / (2 * e),
        l = Math.hypot(d, 1);
      return [d / l, 1 / l];
    };
    const slit = [];
    for (let z = P.seamZ[0] * 0.9; z < P.seamZ[1]; z *= 1.012) {
      const [x, zz] = uv(0, z);
      const q = proj(x, zz);
      if (vis(q[0], q[1], z)) slit.push([z, q]);
    }
    let run = [];
    const flush = () => {
      if (run.length > 1) {
        for (let i = 0; i < run.length - 1; i += 6) {
          const seg = run.slice(i, i + 7);
          seam =
            `<path stroke="${INK}" stroke-width="${X(Math.max(0.6, (f / seg[0][0]) * P.slit))}" d="M${seg.map((q) => X(q[1][0]) + " " + X(q[1][1])).join("L")}"/>` +
            seam;
        }
      }
      run = [];
    };
    let last = 0;
    for (const q of slit) {
      if (last && q[0] / last > 1.03) flush();
      run.push(q);
      last = q[0];
    }
    flush();
    let z = P.seamZ[0];
    const st = [];
    while (z < P.seamZ[1]) {
      const len = P.stitch * Math.pow(z / P.seamZ[0], P.stitchPow);
      const [, tz] = tan(z);
      st.push([z, z + len * tz]);
      z += len * tz;
    }
    st.reverse();
    for (const [a, b] of st) {
      const m = (a + b) / 2,
        [tx, tz] = tan(m),
        wd = P.seamW * Math.pow(m / P.seamZ[0], P.seamWPow || 0);
      const L2 = (((b - a) / tz) * P.fill) / 2;
      const cX = S(m);
      // seam-local axes: tangent (tx,tz), normal (tz,-tx)
      const p1 = [cX - tx * L2 - tz * wd, m - tz * L2 + tx * wd],
        p2 = [cX + tx * L2 + tz * wd, m + tz * L2 - tx * wd];
      const A = proj(...p1),
        B = proj(...p2);
      if (!vis((A[0] + B[0]) / 2, (A[1] + B[1]) / 2, m)) continue;
      const len = Math.hypot(B[0] - A[0], B[1] - A[1]);
      const w = clamp((f / m) * P.threadW * Math.pow(m / P.seamZ[0], P.threadPow || 0), 1.6, 80);
      const ang = Math.atan2(B[1] - A[1], B[0] - A[0]);
      if (w > 3) {
        for (const E of [A, B])
          seam += `<ellipse cx="${X(E[0])}" cy="${X(E[1])}" rx="${X(w * 0.8)}" ry="${X(w * 0.6)}" fill="${INK}"/>`;
        seam += `<path stroke="${INK}" stroke-width="${X(w * 0.86)}" d="M${X(A[0] + w * 0.12)} ${X(A[1] + w * 0.26)}L${X(B[0] + w * 0.12)} ${X(B[1] + w * 0.26)}"/>`;
      }
      seam += `<path stroke="${P.thread}" stroke-width="${X(w)}" d="M${X(A[0])} ${X(A[1])}L${X(B[0])} ${X(B[1])}"/>`;
      if (w > 5) {
        const n = Math.max(3, Math.round(len / (w * 0.5)));
        let d = "";
        const ux = Math.cos(ang),
          uy = Math.sin(ang);
        for (let i = 0; i < n; i++) {
          const t = (i + 0.5) / n,
            cxp = lerp(A[0], B[0], t),
            cyp = lerp(A[1], B[1], t),
            h1 = w * 0.36,
            s1 = w * 0.3;
          d += `M${X(cxp + uy * h1 - ux * s1)} ${X(cyp - ux * h1 - uy * s1)}Q${X(cxp + uy * h1 * 0.1 + ux * s1 * 0.1)} ${X(cyp - ux * h1 * 0.1 + uy * s1 * 0.1)} ${X(cxp - uy * h1 + ux * s1)} ${X(cyp + ux * h1 + uy * s1)}`;
        }
        seam += `<path stroke="${P.threadDark}" stroke-width="${X(Math.max(0.6, w * 0.06))}" d="${d}"/>`;
      }
    }
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W * Q} ${Hh * Q}" fill="none" stroke-linecap="round">${out}${seam}</svg>`;
  return { svg, nMarks, parcels: parcels.length, proj, h, uv, vis };
}
