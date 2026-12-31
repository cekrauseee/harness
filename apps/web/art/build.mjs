// Run by pnpm build:web after the static page has been copied to dist/.
import fs from "node:fs";
import { render, rng } from "./engrave.mjs";

const ROOT = new URL("../dist/", import.meta.url);
fs.mkdirSync(new URL("assets/", ROOT), { recursive: true });
const write = (name, text) => {
  fs.writeFileSync(new URL(name, ROOT), text);
  console.log(name, (text.length / 1024).toFixed(1) + " KB");
};
const INK = {
  paper: "#f1e9d8",
  ink: "#17190f",
  green: "#1d5a46",
  straw: "#dba936",
  thread: "#d5362b",
  threadDark: "#8d1b16",
};
const lerp = (a, b, t) => a + (b - a) * t,
  clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const smoothstep = (a, b, x) => {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
};

// Seeded field colors and textures. Keys such as 0R1 override a single parcel by row, side and index.
const fieldStyle = (picks) => (p, mid) => {
  const k = p.rand,
    { paper, ink, green, straw } = INK;
  let col = ink,
    fill = null,
    lo,
    hi;
  if (k[1] < 0.22) {
    lo = 0.06;
    hi = 0.46;
  } else if (k[1] < 0.45) {
    lo = 0.1;
    hi = 0.62;
  } else if (k[1] < 0.72) {
    lo = 0.22;
    hi = 0.78;
  } else {
    lo = 0.5;
    hi = 0.9;
  }
  if (k[2] < 0.2) {
    col = green;
    hi = Math.min(0.95, hi + 0.12);
    lo += 0.08;
  } else if (k[2] < 0.33) fill = straw;
  if (k[2] > 0.86 && mid[1] < 900) {
    fill = k[2] > 0.94 ? green : ink;
    col = paper;
    lo = 0.5;
    hi = 0.14;
  }
  const pick = picks[p.r + (p.side < 0 ? "L" : "R") + p.i];
  if (pick) ({ fill, col, lo, hi } = { fill, col, lo, hi, ...pick });
  const haze = 1 - 0.35 * smoothstep(700, 1700, mid[1]);
  const angle = [0, Math.PI / 2, Math.PI / 2, 0.55, -0.7, 0][Math.floor(k[0] * 6)];
  const tall = k[4] < 0.45;
  const trees =
    k[3] < 0.42
      ? {
          n: 3 + Math.floor(k[4] * 9),
          h: tall ? 17 : 10,
          kind: tall ? "p" : "r",
          side: k[3] < 0.14 && p.ua > 20 ? 1 : 0,
        }
      : null;
  return {
    angle,
    color: () => col,
    fill,
    trees,
    tone: (lit) => haze * lerp(hi, lo, clamp((lit - 0.1) / 0.86, 0, 1)),
  };
};

// The seam curves with depth. A bend shifts the foreground on narrow screens.
const path =
  (bend = 0) =>
  (z) => {
    const t = clamp((z - 98) / 486, 0, 1.4);
    return (
      smoothstep(0, 0.12, t) *
        (178 * Math.pow(t, 1.22) + 22 * Math.sin(t * 6.4 - 0.2) * (1 - smoothstep(0.75, 1.1, t))) -
      bend * (1 - smoothstep(66, 150, z))
    );
  };

const LAND = {
  seed: 9,
  W: 1600,
  Hh: 900,
  f: 1500,
  cx: 800,
  hy: 330,
  cam: 36,
  z0: 80,
  z1: 1900,
  ...INK,
  q: 2,
  // Each hill gives the elevation, center (x, z) and spread along both axes.
  hills: [
    [104, 205, 580, 190, 210],
    [30, -360, 800, 260, 210],
    [24, -90, 360, 150, 100],
    [34, 40, 1300, 420, 260],
    [52, -700, 1500, 420, 260],
    [-12, 40, 230, 150, 60],
    [14, 260, 250, 90, 60],
  ],
  roll: 6,
  seam: path(),
  light: [-0.66, 0.58, 0.36],
  lod: [90, 640],
  rows: [78, 112, 150, 196, 250, 312, 382, 460, 548, 650, 780, 960, 1250, 1700],
  tilt: [0.05, -0.1, 0.16, -0.1, 0.14, -0.16, 0.12, -0.12, 0.1, -0.1, 0.08, -0.06, 0.05, 0],
  pw: [60, 130],
  gap: 5.5,
  margin: 1.7,
  space: [8.4, 3.1],
  dash: [21, 6.4],
  slant: 0.34,
  minw: 0.5,
  cloud: (x, z) => -0.15 * Math.sin(x / 110 + z / 150 + 0.8) + 0.04,
  seamZ: [70, 640],
  stitch: 12,
  stitchPow: 0.42,
  fill: 0.62,
  seamW: 1.7,
  seamWPow: 0.3,
  threadW: 1.12,
  threadPow: 0.22,
  slit: 0.22,
  style: fieldStyle({
    "0R0": { fill: INK.straw, col: INK.ink, lo: 0.2, hi: 0.5 },
    "0R1": { fill: null, col: INK.green, lo: 0.2, hi: 0.6 },
    "0L1": { fill: INK.green, col: INK.paper, lo: 0.4, hi: 0.16 },
  }),
};

write("assets/land-wide.svg", render(LAND).svg);
write(
  "assets/land-narrow.svg",
  render({
    ...LAND,
    W: 800,
    Hh: 1040,
    cx: 240,
    hy: 360,
    z0: 62,
    space: [12, 4.6],
    dash: [28, 9],
    lod: [80, 640],
    seamZ: [56, 640],
    minw: 0.8,
    reach: 1,
    seam: path(7),
    style: fieldStyle({
      "0R0": { fill: INK.straw, col: INK.ink, lo: 0.2, hi: 0.5 },
      "4L1": { fill: INK.green, col: INK.paper, lo: 0.45, hi: 0.14 },
      "6R0": { fill: INK.green, col: INK.paper, lo: 0.45, hi: 0.14 },
    }),
  }).svg,
);

// The vertical seam in the page layout repeats this single stitch.
{
  const [ax, ay, bx, by, w] = [17, 75, 79, 25, 19];
  const l = Math.hypot(bx - ax, by - ay),
    ux = (bx - ax) / l,
    uy = (by - ay) / l;
  let ply = "";
  for (let i = 0; i < 9; i++) {
    const t = (i + 0.5) / 9,
      x = lerp(ax, bx, t),
      y = lerp(ay, by, t),
      h = w * 0.37,
      s = w * 0.3,
      f = (n) => +n.toFixed(1);
    ply += `M${f(x + uy * h - ux * s)} ${f(y - ux * h - uy * s)}Q${f(x + uy * h * 0.1 + ux * s * 0.1)} ${f(y - ux * h * 0.1 + uy * s * 0.1)} ${f(x - uy * h + ux * s)} ${f(y + ux * h + uy * s)}`;
  }
  write(
    "assets/seam.svg",
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 100" preserveAspectRatio="none" fill="none" stroke-linecap="round">` +
      `<path stroke="${INK.ink}" stroke-width="3" stroke-linecap="butt" d="M48 0V100"/>` +
      `<g fill="${INK.ink}">` +
      `<ellipse cx="${ax}" cy="${ay}" rx="14" ry="11.500"/>` +
      `<ellipse cx="${bx}" cy="${by}" rx="14" ry="11.500"/>` +
      `</g>` +
      `<path stroke="${INK.ink}" stroke-width="17" d="M${ax + 2} ${ay + 5}L${bx + 2} ${by + 5}"/>` +
      `<path stroke="${INK.thread}" stroke-width="${w}" d="M${ax} ${ay}L${bx} ${by}"/>` +
      `<path stroke="${INK.threadDark}" stroke-width="1.300" d="${ply}"/>` +
      `</svg>`,
  );
}

// Inline the top-down field map so each field and knot can link to its note.
{
  const R = rng(21),
    W = 800,
    H = 900,
    G = 62,
    S = (y) => 400 + 44 * Math.sin((y / 900) * 7.2 + 0.5);
  const n = (v) => Math.round(v);
  // side, top (outer, inner), bottom (outer, inner)
  const F = {
    "": [
      [-1, -20, -20, 96, 124],
      [1, -20, -20, 150, 170],
    ],
    cause: [-1, 118, 146, 418, 386],
    dispute: [1, 196, 188, 366, 384],
    fix: [1, 430, 448, 650, 630],
    review: [-1, 444, 412, 664, 690],
    deliver: [1, 726, 708, 920, 920],
    next: [-1, 690, 716, 920, 920],
  };
  const at = ([side, o0, i0, o1, i1], s, t) => {
    // s: 0 outer edge, 1 seam edge
    const outer = side < 0 ? -20 : W + 20;
    const y = lerp(lerp(o0, o1, t), lerp(i0, i1, t), s);
    const inner = S(y) + side * G;
    return [lerp(outer, inner, s), y];
  };
  const poly = (f) => {
    const p = [];
    for (let i = 0; i <= 12; i++) p.push(at(f, i / 12, 0));
    for (let i = 1; i <= 12; i++) p.push(at(f, 1, i / 12));
    for (let i = 1; i <= 12; i++) p.push(at(f, 1 - i / 12, 1));
    return "M" + p.map(([x, y]) => n(x) + " " + n(y)).join("L") + "Z";
  };
  const label = {
    cause: [34, 382],
    dispute: [766, 240, "end"],
    fix: [766, 618, "end"],
    review: [34, 494],
    deliver: [766, 870, "end"],
    next: [34, 870],
  };
  const text = {
    agree: "Agree",
    size: "Size it",
    cause: "Cause",
    dispute: "Dispute",
    steer: "Steer",
    fix: "Fix",
    review: "Review",
    accept: "Accept",
    deliver: "Deliver",
    next: "Next time",
  };

  // Clip the rows of marks to each field and leave clear space around labels.
  const furrows = (f, id, [s0, s1, t0, t1], ang, { gap = 9, dash = 17, seed = false } = {}) => {
    const L = label[id],
      tw = L ? text[id].length * 21 + 18 : 0;
    let d = "",
      px = 0,
      py = 0;
    const ca = Math.cos(ang),
      sa = Math.sin(ang);
    const inside = (s, t) => s > s0 && s < s1 && t > t0 && t < t1;
    const [, o0, i0, o1, i1] = f,
      wide = Math.abs(at(f, 1, 0.5)[0] - at(f, 0, 0.5)[0]),
      high = (o1 + i1 - (o0 + i0)) / 2;
    const reach = Math.hypot(wide, high) * 0.62;
    for (let r = -reach; r < reach; r += gap) {
      let q = -reach + R() * dash;
      while (q < reach) {
        const len = seed ? 1 : dash * (0.75 + R() * 0.5);
        const P = (e) => {
          const a = (q + e) * ca - r * sa,
            b = (q + e) * sa + r * ca;
          return [0.5 + a / wide, 0.5 + b / high];
        };
        const A = P(0),
          B = P(len);
        q += len + (seed ? gap * 1.5 : 7);
        if (!inside(...A) || !inside(...B)) continue;
        const a = at(f, ...A),
          b = at(f, ...B);
        if ((a[0] < -8 && b[0] < -8) || (a[0] > W + 8 && b[0] > W + 8) || a[1] > H + 8) continue;
        if (!id && a[0] > S(a[1]) && Math.min(a[0], b[0]) < 620 && a[1] > 24) continue;
        if (L) {
          const x0 = L[2] ? L[0] - tw : L[0] - 10,
            x1 = L[2] ? L[0] + 10 : L[0] + tw;
          if ([a, b].some(([x, y]) => x > x0 && x < x1 && y > L[1] - 38 && y < L[1] + 14)) continue;
        }
        const [x1, y1, x2, y2] = [...a, ...b].map(n);
        d += (d ? "m" : "M") + (x1 - px) + " " + (y1 - py) + "l" + (x2 - x1) + " " + (y2 - y1);
        px = x2;
        py = y2;
      }
    }
    return d.replace(/ -/g, "-");
  };

  // Each region gives horizontal and vertical bounds, angle and optional stitch settings.
  const all = [0.02, 0.98, 0.03, 0.97];
  const plan = {
    cause: [
      [[0.02, 0.98, 0.03, 0.485], 0.12],
      [[0.02, 0.98, 0.515, 0.97], Math.PI / 2 + 0.1],
    ],
    dispute: [
      [[0.02, 0.488, 0.04, 0.96], 0.7],
      [[0.512, 0.98, 0.04, 0.96], -0.7],
    ],
    fix: [[all, 0]],
    review: [[all, Math.PI / 2, { gap: 9.5 }]],
    deliver: [
      [[0.02, 0.98, 0.03, 0.32], 0],
      [[0.02, 0.98, 0.345, 0.64], 1.1],
      [[0.02, 0.98, 0.665, 0.97], 0],
    ],
    next: [[all, 0.5, { seed: true, gap: 12.5 }]],
  };

  const field = (id) =>
    `<a class="field" href="#${id}" data-place="${id}">` +
    `<path class="ground" d="${poly(F[id])}"/>` +
    `<path class="marks" d="${plan[id].map(([box, a, o]) => furrows(F[id], id, box, a, o)).join("")}"/>` +
    `<text x="${label[id][0]}" y="${label[id][1]}"${label[id][2] ? ' text-anchor="end"' : ""}>${text[id]}</text>` +
    `</a>`;
  const Y = { agree: 62, size: 148, steer: 414, accept: 676 };
  let stitches = "";
  for (let y = 8; y < H + 20; y += 31) {
    if (Object.values(Y).some((k) => Math.abs(k - y) < 25)) continue;
    stitches += `M${n(S(y + 9) - 9)} ${y + 9}L${n(S(y - 9) + 9)} ${y - 9}`;
  }
  let slit = "M";
  for (let y = 0; y <= H; y += 30) slit += (y ? "L" : "") + n(S(y)) + " " + y;
  const knot = (id) => {
    const x = n(S(Y[id])),
      y = Y[id];
    return (
      `<a class="knot" href="#${id}" data-place="${id}">` +
      `<circle class="hit" cx="${x}" cy="${y}" r="40"/>` +
      `<circle class="ring" cx="${x}" cy="${y}" r="21"/>` +
      `<circle class="dot" cx="${x}" cy="${y}" r="12"/>` +
      `<text x="${x + 34}" y="${y + 12}">${text[id]}</text>` +
      `</a>`
    );
  };

  // DOM order also determines keyboard navigation through the map.
  const order = [
    "agree",
    "size",
    "cause",
    "dispute",
    "steer",
    "fix",
    "review",
    "accept",
    "deliver",
    "next",
  ];
  const land = F[""].map((f, i) => furrows(f, "", all, i ? 0 : 1.35)).join("");
  const svg =
    `<svg class="map" viewBox="0 0 ${W} ${H}" role="group" aria-label="Map of the example. Fields are assignments; knots on the thread are decisions.">` +
    `<path class="common" d="${land}"/>` +
    `<path class="slit" d="${slit}"/>` +
    `<path class="thread" d="${stitches}"/>` +
    `${order.map((id) => (Y[id] ? knot(id) : field(id))).join("")}</svg>`;

  const html = fs.readFileSync(new URL("../public/index.html", import.meta.url), "utf8");
  const marker = "<!-- map:end -->";
  if (html.split(marker).length !== 2)
    throw new Error("Expected one field map marker in public/index.html");
  write("index.html", html.replace(marker, svg + "\n" + marker));
  console.log("map", (svg.length / 1024).toFixed(1) + " KB");
}
