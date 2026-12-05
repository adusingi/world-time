import { lazy, Suspense } from "react";
import { WorldTime } from "./WorldTime.tsx";
import { isAgentsPage } from "./route.ts";

// The /agents page is its own small chunk: the planner does not load it, and
// it loads neither the WASM core nor the globe.
const AgentsPage = lazy(() => import("./agents/AgentsPage.tsx").then((m) => ({ default: m.AgentsPage })));

export function App() {
  if (isAgentsPage()) {
    return (
      <Suspense fallback={null}>
        <AgentsPage />
      </Suspense>
    );
  }
  return <WorldTime />;
}
