import { execFileSync } from "node:child_process";
import { globSync, readFileSync, statSync } from "node:fs";
import { dirname } from "node:path";

process.chdir(dirname(import.meta.dirname));

const required = [
  "site.css", "site.js",
  "brand/mark.svg", "brand/lockup.svg", "brand/icon.svg", "brand/icon-180.png",
  "assets/land-wide.svg", "assets/land-narrow.svg", "assets/seam.svg",
  "fonts/brygada-1918.woff2", "fonts/dm-mono.woff2", "fonts/schibsted-grotesk.woff2",
  "fonts/OFL-brygada1918.txt", "fonts/OFL-dmmono.txt", "fonts/OFL-schibstedgrotesk.txt",
];

for (const file of required) {
  const path = `dist/${file}`;
  const stat = statSync(path);
  if (!stat.isFile() || !stat.size) throw new Error(`Expected a non-empty file at ${path}`);
}

const html = readFileSync("dist/index.html", "utf8");
const maps = [...html.matchAll(/<svg class="map"[^>]*>[\s\S]*?<\/svg>/g)];
if (maps.length !== 1) {
  throw new Error("Expected one inline field map in dist/index.html");
}
const links = [...maps[0][0].matchAll(/href="#([^"]+)"/g)];
if (!links.length) throw new Error("The field map has no links to example notes");
const notes = new Set([...html.matchAll(/<article\b[^>]*\sid="([^"]+)"/g)].map(([, id]) => id));
for (const [, id] of links) {
  if (!notes.has(id)) throw new Error(`Field map links to a missing example note: #${id}`);
}

for (const path of globSync("dist/**/*.{js,mjs}")) {
  execFileSync(process.execPath, ["--check", path], { stdio: "inherit" });
}
