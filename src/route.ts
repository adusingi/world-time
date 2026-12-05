// The app's pages. The planner is "/" (and any unknown path, as before);
// "/agents" is the "Use with your AI" page. The Worker serves index.html for
// both (SPA fallback), and so does `pnpm dev`.
export const AGENTS_PATH = "/agents";

export function isAgentsPage(pathname = window.location.pathname): boolean {
  return pathname === AGENTS_PATH || pathname === `${AGENTS_PATH}/`;
}
