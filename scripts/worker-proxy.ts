// The Vite dev server proxy to the Rust Worker (`wrangler dev`, port 8787).
//
// In production the Worker answers the paths in `assets.run_worker_first` of
// wrangler.jsonc and the static assets answer everything else. This proxy
// reads that same list, so `pnpm dev` sends exactly those paths to the Worker
// and serves the rest itself with hot reload. One list, no copy to update.
//
// The Host header is kept (changeOrigin: false). The Worker builds absolute
// URLs from it, so a short link redirects to http://localhost:5173/?m=...
// and /llms.txt names the Vite origin.
//
// When the Worker is not running, a proxied request gets a quiet 502 and the
// terminal shows one hint. The app then works as before: share falls back to
// the long ?m= link and /geo to the browser time zone.
import { readFileSync } from "node:fs";
import type { IncomingMessage, ServerResponse } from "node:http";
import type { ProxyOptions } from "vite";

const DEFAULT_TARGET = "http://localhost:8787";

// JSON with comments (wrangler.jsonc) -> JSON. Drops // and /* */ comments
// outside strings; it does not accept trailing commas.
function stripJsonComments(text: string): string {
  let out = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === '"') {
      const start = i;
      for (i++; i < text.length && text[i] !== '"'; i++) if (text[i] === "\\") i++;
      out += text.slice(start, i + 1);
    } else if (c === "/" && text[i + 1] === "/") {
      while (i < text.length && text[i] !== "\n") i++;
      out += "\n";
    } else if (c === "/" && text[i + 1] === "*") {
      i = text.indexOf("*/", i + 2) + 1;
      if (i === 0) throw new Error("unterminated /* comment");
    } else {
      out += c;
    }
  }
  return out;
}

// `assets.run_worker_first` of wrangler.jsonc, for example ["/api/*", "/geo"].
export function workerRoutes(wranglerPath: string): string[] {
  const config = JSON.parse(stripJsonComments(readFileSync(wranglerPath, "utf8")));
  const routes: unknown = config?.assets?.run_worker_first;
  if (!Array.isArray(routes) || !routes.every((r) => typeof r === "string")) {
    throw new Error(`${wranglerPath}: assets.run_worker_first must be a list of paths`);
  }
  return routes;
}

// A run_worker_first pattern as a Vite proxy key. Vite treats a key that
// starts with "^" as a regular expression on the URL (path + query).
// "/api/*" -> ^/api/   and   "/geo" -> ^/geo(?:[?#]|$)
function proxyKey(pattern: string): string {
  const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  if (pattern.endsWith("/*")) return `^${escape(pattern.slice(0, -1))}`;
  if (pattern.includes("*")) throw new Error(`unsupported run_worker_first pattern: ${pattern}`);
  return `^${escape(pattern)}(?:[?#]|$)`;
}

type Log = (message: string) => void;

// ECONNREFUSED to localhost is an AggregateError (IPv6 + IPv4) with an empty
// message; its code says what happened.
function reason(err: Error): string {
  return (err as Error & { code?: string }).code || err.message || "unknown error";
}

// One proxy entry per Worker route. `target` defaults to WORKER_URL or :8787.
export function workerProxy(
  wranglerPath: string,
  target = process.env.WORKER_URL || DEFAULT_TARGET,
  log: Log = (m) => console.warn(m),
): Record<string, ProxyOptions> {
  let warned = false;
  const options: ProxyOptions = {
    target,
    changeOrigin: false,
    configure(proxy) {
      // Vite adds its own "error" listener after this hook, and that listener
      // prints a stack trace for every request. Handle errors here instead.
      const emit = proxy.emit.bind(proxy);
      proxy.emit = ((event: string, ...args: unknown[]) => {
        if (event !== "error") return emit(event, ...args);
        const [err, req, res] = args as [Error, IncomingMessage, ServerResponse | undefined];
        if (!warned) {
          warned = true;
          log(
            `[worker-proxy] ${req.url}: the Worker at ${target} is not reachable (${reason(err)}).\n` +
              "  Short share links and /geo need it: run `pnpm dev:full`, or `pnpm exec wrangler dev`\n" +
              "  in another terminal. Until then the app uses the long ?m= link.",
          );
        }
        if (res && "writeHead" in res && !res.headersSent) {
          res.writeHead(502, { "content-type": "text/plain" }).end("Worker not running");
        } else {
          (res as { destroy?: () => void } | undefined)?.destroy?.();
        }
        return true;
      }) as typeof proxy.emit;
      // Warn again if the Worker goes away after it has answered.
      proxy.on("proxyRes", () => {
        warned = false;
      });
    },
  };
  return Object.fromEntries(workerRoutes(wranglerPath).map((r) => [proxyKey(r), options]));
}
