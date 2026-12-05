# Deployment & infrastructure — World Time
*Split out of `ARCHITECTURE.md` §6 on 2026-12-06. Steps to run: `docs/RUNBOOK.md`.*


- **Provider:** one Cloudflare Worker, `meeting-mobayilo`, with static assets
  (`wrangler.jsonc` at the root: `main` = `crates/meet-worker/build/index.js`,
  built by `worker-build --release`; assets `dist/`; `run_worker_first` for the
  Worker routes; compatibility date `2026-12-01`; observability on).
- **Build:** `pnpm build` → `pnpm wasm` (meet-wasm, `wasm-size` profile) → `tsc -b`
  → `vite build` → `dist/`; then wrangler runs `worker-build` (meet-worker,
  `release` profile, opt-level 3). Worker size: ~1.6 MiB, ~540 KiB gzip.
- **CI/CD (GitHub Actions):** `ci.yml` on pull requests and feature-branch pushes
  (fmt, clippy native + wasm32, `cargo test`, `pnpm build` with no warnings,
  `wrangler deploy --dry-run`). `deploy.yml` runs the same checks on `main` and
  `development`, then: `main` → `wrangler deploy` (production); `development` →
  `wrangler versions upload --preview-alias development` (a Version URL on
  workers.dev; production unchanged). Secrets: `CLOUDFLARE_API_TOKEN`,
  `CLOUDFLARE_ACCOUNT_ID`. Cloudflare's Workers Builds image has no Rust, so
  the build runs on GitHub.
- **Promotion flow:** feature branch → `development` (preview version) →
  fast-forward `main` (production deploy).
- **Domain:** meeting.mobayilo.com moves from the old Pages project to the Worker
  as a Custom Domain (owner cutover, `docs/RUNBOOK.md`). Until then production is
  still the Pages project's last deployment.
- **Monitoring/logging:** Workers Logs (`observability.enabled`, full sampling);
  `wrangler tail` for live logs. Version URLs are not in Workers Logs.
- **Rollback:** `wrangler rollback <version-id>` (code and assets; bindings stay).

> **Bundle (2026-12-06):** main JS ~84 KB gzip; the WASM core ~209 KB gzip,
> preloaded in parallel. The globe loads after the first paint as two lazy
> chunks: `three` (~163 KB gzip) and `GlobeView` (~181 KB gzip). An alias drops
> three.js's unused WebGPU build (`src/noWebgpu.ts`); the chunk warning limit is
> 700 kB, with the reason in `vite.config.ts`.
- **Usage metrics:** Workers Analytics Engine dataset `meeting_mobayilo_usage`
  (binding `USAGE`), created on the first write; read with the SQL API
  (`pnpm usage`, saved queries in `scripts/usage/queries/`). Fields:
  `ARCHITECTURE.md` §7.
- **MCP Registry:** `server.json` at the root, published by the owner with
  `mcp-publisher`; domain proof at `/.well-known/mcp-registry-auth` from the
  Worker secret `MCP_REGISTRY_AUTH` (`docs/RUNBOOK.md`, "After the cutover").

