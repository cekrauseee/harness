import { execFileSync } from "node:child_process";
import { cpSync, existsSync, lstatSync, rmSync, watch } from "node:fs";
import { basename, dirname } from "node:path";

process.chdir(dirname(import.meta.dirname));
const brand = "../../packages/brand/assets";

function includeAsset(path) {
  const name = basename(path);
  if (name.startsWith(".") || name === "node_modules") return false;
  if (lstatSync(path).isSymbolicLink()) throw new Error(`Symlink in static assets: ${path}`);
  return true;
}

function build() {
  if (existsSync("public/brand")) {
    throw new Error("Move public/brand assets to packages/brand/assets");
  }
  rmSync("dist", { recursive: true, force: true });
  const options = { recursive: true, filter: includeAsset };
  cpSync("public", "dist", options);
  cpSync(brand, "dist/brand", options);
  execFileSync(process.execPath, ["art/build.mjs"], { stdio: "inherit" });
  console.log("Built apps/web/dist/index.html");
}

build();
if (process.argv.includes("--watch")) {
  console.log("Watching site, artwork and brand assets. Reload the page after each build.");
  let timer;
  for (const source of ["public", "art", brand]) {
    watch(source, { recursive: true }, () => {
      clearTimeout(timer);
      timer = setTimeout(build, 100);
    });
  }
}
