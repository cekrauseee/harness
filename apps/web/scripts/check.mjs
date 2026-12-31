import { execFileSync } from "node:child_process";
import { globSync, readFileSync, statSync } from "node:fs";
import { dirname } from "node:path";
import { pathToFileURL } from "node:url";

process.chdir(dirname(import.meta.dirname));
const root = pathToFileURL("dist/");

// Resolve local references as a browser would when opening the site from disk.
function checkAsset(source, reference) {
  const ref = reference.trim();
  if (!ref || /^(?:#|https?:|\/\/|data:|mailto:|tel:)/i.test(ref)) return;
  const url = new URL(ref, pathToFileURL(source));
  const stat = url.href.startsWith(root.href) ? statSync(url, { throwIfNoEntry: false }) : null;
  if (!stat?.isFile() || !stat.size) {
    throw new Error(`${source}: expected a non-empty file inside dist for ${ref}`);
  }
}

for (const file of ["index.html", "fonts/OFL-dmmono.txt", "fonts/OFL-schibstedgrotesk.txt"]) {
  checkAsset("dist/", file);
}

for (const file of globSync("dist/**/*.html")) {
  const html = readFileSync(file, "utf8").replace(/<!--[\s\S]*?-->/g, "");
  const ids = new Set([...html.matchAll(/\sid\s*=\s*(["'])(.*?)\1/gi)].map((match) => match[2]));
  const targets = /\s(href|aria-describedby|aria-controls|aria-labelledby)\s*=\s*(["'])(.*?)\2/gis;
  for (const [, name, , value] of html.matchAll(targets)) {
    const link = name.toLowerCase() === "href";
    if (link && !value.startsWith("#")) continue;
    const refs = link ? [decodeURIComponent(value.slice(1))] : value.split(/\s+/);
    for (const id of refs) {
      if (id && !ids.has(id)) throw new Error(`${file}: ${name} references missing ID "${id}"`);
    }
  }
  const attributes = /\s(src|href|poster|srcset)\s*=\s*(["'])(.*?)\2/gis;
  for (const [, name, , value] of html.matchAll(attributes)) {
    if (name.toLowerCase() === "srcset") {
      // A data URL can contain commas before its density descriptor.
      for (const [, url] of value.matchAll(/(?:^|,)\s*(data:\S+|[^,\s]+)/gi)) checkAsset(file, url);
    } else {
      checkAsset(file, value);
    }
  }
}

for (const file of globSync("dist/**/*.css")) {
  const css = readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  const references = /(?:\burl\(\s*|@import\s+(?=["']))(?:(["'])(.*?)\1|([^\s)]+))/gi;
  for (const [, , quoted, bare] of css.matchAll(references)) checkAsset(file, quoted ?? bare);
}

for (const path of globSync("dist/**/*.{js,mjs}")) {
  execFileSync(process.execPath, ["--check", path], { stdio: "inherit" });
}
