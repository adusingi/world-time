import { defineConfig, type HtmlTagDescriptor, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { workerProxy } from "./scripts/worker-proxy.ts";

// The planner waits for the Rust core (src/wasm/*.wasm) before its first
// render. Without a hint the browser would fetch the .wasm only after it has
// run the main script. This adds a <link rel="preload"> for it to the built
// index.html, so both download in parallel. The attributes match the fetch()
// that wasm-bindgen's init makes, so the browser reuses the preloaded
// response. A tiny inline script adds the link, so the /agents page (no core,
// see src/route.ts) does not download it; it runs in <head>, as early as a
// static link would be found.
function preloadWasm(): Plugin {
  let base = "/";
  return {
    name: "preload-wasm",
    apply: "build",
    configResolved(config) {
      base = config.base;
    },
    transformIndexHtml: {
      order: "post",
      handler(_html, ctx): HtmlTagDescriptor[] {
        const wasm = Object.keys(ctx.bundle ?? {}).filter((f) => f.endsWith(".wasm"));
        return wasm.map((file) => ({
          tag: "script",
          children:
            `if (!/^\\/agents\\/?$/.test(location.pathname)) {` +
            ` const l = document.createElement("link"); l.rel = "preload"; l.as = "fetch";` +
            ` l.type = "application/wasm"; l.crossOrigin = ""; l.href = ${JSON.stringify(`${base}${file}`)};` +
            ` document.head.appendChild(l); }`,
          injectTo: "head",
        }));
      },
    },
  };
}

const noWebgpu = fileURLToPath(new URL("./src/noWebgpu.ts", import.meta.url));

export default defineConfig({
  plugins: [react(), tailwindcss(), preloadWasm()],
  resolve: {
    // three-globe imports the WebGPU build of three.js for a layer this app
    // does not use. See src/noWebgpu.ts.
    alias: [
      { find: /^three\/webgpu$/, replacement: noWebgpu },
      { find: /^three\/tsl$/, replacement: noWebgpu },
    ],
  },
  build: {
    rollupOptions: {
      output: {
        // three.js gets its own chunk: it changes less often than the globe
        // code, so browsers keep it cached across releases.
        manualChunks(id) {
          if (id.includes("/node_modules/three/")) return "three";
        },
      },
    },
    // Two lazy chunks pass Vite's 500 kB default: `three` (about 640 kB
    // minified, 165 kB gzip: the three.js core and WebGL renderer) and
    // `GlobeView` (about 560 kB: three-globe, h3-js, d3). Neither can shrink
    // without dropping the globe. Both load only with the globe view, after
    // the first paint (src/WorldTime.tsx), so they do not delay the planner.
    // The initial chunk (about 255 kB) stays far below this limit.
    chunkSizeWarningLimit: 700,
  },
  // Allow access through Cloudflare quick tunnels (random *.trycloudflare.com
  // subdomain each run). The leading dot matches the domain and any subdomain.
  server: {
    allowedHosts: [".trycloudflare.com"],
    // The Worker's paths (run_worker_first in wrangler.jsonc: /api/*, /s/*,
    // /geo, /mcp, ...) go to `wrangler dev` on :8787 (WORKER_URL overrides).
    // Without a running Worker the app falls back as before. See
    // scripts/worker-proxy.ts and `pnpm dev:full`.
    proxy: workerProxy(fileURLToPath(new URL("./wrangler.jsonc", import.meta.url))),
  },
});
