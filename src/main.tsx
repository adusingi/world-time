import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { initCore } from "./core.ts";
import { isAgentsPage } from "./route.ts";
import "./index.css";

const root = document.getElementById("root")!;

// The planner's first render already needs the Rust core (time maths, share
// links), so start it first. index.html preloads the .wasm in parallel with
// this script. The /agents page does not use the core (nor preload it).
(isAgentsPage() ? Promise.resolve() : initCore()).then(
  () => {
    createRoot(root).render(
      <StrictMode>
        <App />
      </StrictMode>,
    );
  },
  (err: unknown) => {
    console.error("world-time: the WASM core failed to load", err);
    root.textContent = "This page needs WebAssembly. Please reload, or try another browser.";
  },
);
