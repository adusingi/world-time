// The full local stack in one terminal: the Rust Worker (`wrangler dev`,
// :8787) and the Vite dev server (:5173, hot reload). Vite proxies the
// Worker's paths (scripts/worker-proxy.ts), so open http://localhost:5173:
// short share links and /geo work there.
//
//   pnpm dev:full
//
// Steps: build the browser WASM once (scripts/build-wasm.mjs), make sure
// dist/ exists (wrangler dev serves its assets from it), start wrangler dev,
// wait until it answers, then start Vite. Output lines are prefixed with the
// process name. Ctrl-C stops both; if one stops, the other stops too.
import { spawn, execFileSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const bin = (name) => join(root, "node_modules", ".bin", name);
const port = process.env.WORKER_PORT || "8787";
const workerUrl = `http://localhost:${port}`;

const color = process.stdout.isTTY ? (code, s) => `\x1b[${code}m${s}\x1b[0m` : (_c, s) => s;
const say = (msg) => console.log(`${color(36, "[dev:full]")} ${msg}`);

// 1. The browser WASM (src/wasm/). Vite watches TS/React; Rust changes in
//    crates/meet-wasm need a restart, as with `pnpm dev`.
execFileSync(process.execPath, [join(root, "scripts", "build-wasm.mjs")], {
  cwd: root,
  stdio: "inherit",
});

// 2. wrangler dev refuses to start without the assets directory. Vite serves
//    the UI here, so a placeholder page is enough; `pnpm build` replaces it.
const dist = join(root, "dist");
if (!existsSync(dist)) {
  mkdirSync(dist);
  writeFileSync(
    join(dist, "index.html"),
    `<!doctype html><meta charset="utf-8"><title>World Time (dev)</title>\n` +
      `<p>Placeholder from pnpm dev:full. Open <a href="http://localhost:5173">` +
      `http://localhost:5173</a>, or run <code>pnpm build</code> to serve the built app here.</p>\n`,
  );
  say("dist/ was missing: wrote a placeholder page (pnpm build replaces it)");
}

// 3. Child processes with prefixed, line-buffered output.
const children = new Set();
let stopping = false;

function start(name, code, cmd, args, env = {}) {
  const child = spawn(cmd, args, {
    cwd: root,
    stdio: ["ignore", "pipe", "pipe"],
    env: { ...process.env, FORCE_COLOR: "1", ...env },
  });
  const prefix = color(code, `[${name}]`.padEnd(8));
  for (const [stream, out] of [[child.stdout, process.stdout], [child.stderr, process.stderr]]) {
    let rest = "";
    stream.setEncoding("utf8");
    stream.on("data", (chunk) => {
      const lines = (rest + chunk).split(/\r?\n/);
      rest = lines.pop();
      for (const line of lines) out.write(`${prefix} ${line}\n`);
    });
    stream.on("end", () => rest && out.write(`${prefix} ${rest}\n`));
  }
  child.on("exit", (code, signal) => {
    children.delete(child);
    if (!stopping) {
      say(`${name} stopped (${signal ?? `exit ${code}`}); stopping the rest`);
      stop(code ?? 1);
    } else if (children.size === 0) {
      process.exit(process.exitCode ?? 0);
    }
  });
  children.add(child);
  return child;
}

function stop(code = 0) {
  if (stopping) return;
  stopping = true;
  process.exitCode = code;
  if (children.size === 0) process.exit(code);
  for (const child of children) child.kill("SIGTERM");
  // A child that ignores SIGTERM must not keep the terminal busy.
  setTimeout(() => {
    for (const child of children) child.kill("SIGKILL");
    process.exit(code);
  }, 5000).unref();
}

process.on("SIGINT", () => stop(0));
process.on("SIGTERM", () => stop(0));

// The first run compiles the Worker (worker-build --release), so this can
// take a few minutes. Vite starts once the Worker answers.
async function waitForWorker() {
  for (;;) {
    if (stopping) return false;
    try {
      await fetch(`${workerUrl}/llms.txt`);
      return true;
    } catch {
      await new Promise((r) => setTimeout(r, 500));
    }
  }
}

start("worker", 35, bin("wrangler"), ["dev", "--port", port]);
say(`waiting for the Worker on ${workerUrl} (the first build takes a while)...`);
if (await waitForWorker()) {
  start("vite", 32, bin("vite"), [], { WORKER_URL: workerUrl });
  say("Worker is up; starting Vite: open http://localhost:5173");
}
