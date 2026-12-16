// B76. Rebuild the debug resource from the original INN mark and the open-folder badge.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const icons = join(root, "src-tauri/icons");
const out = join(root, "src-tauri/target/debug-icon");
mkdirSync(out, { recursive: true });

const logo = readFileSync(join(icons, "nottion.png")).toString("base64");
const folder = readFileSync(join(root, "public/invader_open.svg"), "utf8");
const shape = folder.match(/<g\b[\s\S]*<\/g>/)?.[0];
if (!shape || !folder.includes('viewBox="0 0 900.000000 660.000000"')) {
  throw new Error("Check the open-folder badge viewBox and paths.");
}

// Frame the red pixels with dark and light outlines so they stand out on either desktop.
const svg = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
                    width="1024" height="1024" viewBox="0 0 256 256">
  <image xlink:href="data:image/png;base64,${logo}" width="218" height="218"/>
  <defs><g id="badge">${shape.replace(/\s+(fill|stroke)="[^"]*"/g, "")}</g></defs>
  <g transform="translate(139 168) scale(.12)" stroke-linejoin="round">
    <use xlink:href="#badge" fill="white" stroke="white" stroke-width="1280"/>
    <use xlink:href="#badge" fill="#19191d" stroke="#19191d" stroke-width="850"/>
    <use xlink:href="#badge" fill="#ff2638"/>
  </g>
</svg>`;
const input = join(out, "debug.svg");
writeFileSync(input, svg);
execFileSync(process.execPath, [
  join(root, "node_modules/@tauri-apps/cli/tauri.js"), "icon", input, "-o", out,
], { cwd: root, stdio: "pipe" });
copyFileSync(join(out, "icon.ico"), join(icons, "debug.ico"));
