// Builds crates/meet-wasm for the browser and writes the JS glue, the .wasm
// and the TypeScript types to src/wasm/ (gitignored). `pnpm dev` and
// `pnpm build` run it first.
//
//   pnpm wasm
//
// Prerequisites (see README.md): the wasm32-unknown-unknown Rust target and
// wasm-bindgen-cli at exactly the version of the wasm-bindgen crate in
// Cargo.lock. The script checks both and says how to install them.
import { execFileSync } from "node:child_process";
import { readFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const outDir = join(root, "src", "wasm");
const target = "wasm32-unknown-unknown";
// The size-optimised profile of the root Cargo.toml (the Worker uses `release`).
const profile = "wasm-size";

function fail(message) {
  console.error(`build-wasm: ${message}`);
  process.exit(1);
}

function run(cmd, args) {
  execFileSync(cmd, args, { cwd: root, stdio: "inherit" });
}

function output(cmd, args) {
  try {
    return execFileSync(cmd, args, { cwd: root, encoding: "utf8" });
  } catch {
    return null;
  }
}

// The wasm-bindgen version that Cargo.lock pins.
function lockedBindgenVersion() {
  const lock = readFileSync(join(root, "Cargo.lock"), "utf8");
  const m = lock.match(/name = "wasm-bindgen"\nversion = "([^"]+)"/);
  if (!m) fail('no "wasm-bindgen" package in Cargo.lock');
  return m[1];
}

const version = lockedBindgenVersion();
const installed = output("wasm-bindgen", ["--version"])?.trim().split(" ")[1];
if (installed !== version) {
  fail(
    `wasm-bindgen-cli ${version} is required (found ${installed ?? "none"}).\n` +
      `  cargo install wasm-bindgen-cli --version ${version} --locked`,
  );
}
if (!output("rustup", ["target", "list", "--installed"])?.split("\n").includes(target)) {
  fail(`the Rust target ${target} is missing.\n  rustup target add ${target}`);
}

run("cargo", ["build", "--locked", "-p", "meet-wasm", "--target", target, "--profile", profile]);
rmSync(outDir, { recursive: true, force: true });
// The profile strips only debug info (wasm-bindgen needs the
// target_features section). wasm-bindgen drops the function names here. wasm-opt -Oz was tried
// and saved under 0.1 % gzipped, so it is not part of the build.
run("wasm-bindgen", [
  "--target",
  "web",
  "--remove-name-section",
  "--remove-producers-section",
  "--out-dir",
  outDir,
  join(root, "target", target, profile, "meet_wasm.wasm"),
]);
