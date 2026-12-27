// B198. Keep both the Tauri output and the build tools away from the running app.
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const tauri = [
  join(root, "node_modules/@tauri-apps/cli/tauri.js"), "build", "--debug",
  "--no-bundle", "--", "--profile", "standalone-debug", "--locked",
];
const run = (file, args) => execFileSync(file, args, { cwd: root, stdio: "inherit" });

try {
  if (process.platform === "win32") {
    const tools = join(root, "src-tauri/target/debug-tools");
    run("cargo", ["build", "--release", "--bins", "--locked",
      "--manifest-path", "tools/debug-app/Cargo.toml", "--target-dir", tools]);
    run(join(tools, "release/inn-debug-build.exe"), [process.execPath, ...tauri]);
  } else {
    run(process.execPath, tauri);
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = error.status || 1;
}
