import { defineConfig, type HtmlTagDescriptor, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// The app waits for the Rust core (src/wasm/*.wasm) before its first render.
// Without a hint the browser would fetch the .wasm only after it has run the
// main script. This adds <link rel="preload"> for it to the built index.html,
// so both download in parallel. The attributes match the fetch() that
// wasm-bindgen's init makes, so the browser reuses the preloaded response.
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
          tag: "link",
          attrs: { rel: "preload", href: `${base}${file}`, as: "fetch", type: "application/wasm", crossorigin: "" },
          injectTo: "head",
        }));
      },
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), preloadWasm()],
  // Allow access through Cloudflare quick tunnels (random *.trycloudflare.com
  // subdomain each run). The leading dot matches the domain and any subdomain.
  server: {
    allowedHosts: [".trycloudflare.com"],
  },
});
