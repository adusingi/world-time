---
type: Ticket
title: "05 — CI + production cutover to the Worker"
description: GitHub Actions for checks and deploys, preview on the Worker, then move meeting.mobayilo.com from Pages to the Worker with the owner.
ticket_type: chore
status: done
blocked_by: [02, 04]
branch: chore/ci-cutover
timestamp: 2026-12-06T10:16:42+09:00
---

# 05 — CI + production cutover to the Worker

Part of [the map](/docs/rust-agent/map.md).

## Scope

- GitHub Actions: on PR/push run `cargo fmt/clippy/test` and `pnpm build`; on `main` deploy
  the Worker with `wrangler deploy` (API token as a repo secret; owner creates it).
- Root `wrangler.jsonc` becomes the Worker config; delete `functions/`.
- Update `ARCHITECTURE.md`, `README.md`, `docs/RUNBOOK.md`, `docs/PLANNING.md`, `docs/TASKS.md`.
- **Owner-gated steps** (the CTO asks before each): add the secret, push, move the custom
  domain from the Pages project to the Worker, switch off the Pages Git build.

## Local part (done on `chore/ci-cutover`)

- [x] `.github/workflows/ci.yml` (PRs, feature branches): fmt, clippy native + wasm32,
      `cargo test`, `pnpm build` (fails on a Vite warning), `wrangler deploy --dry-run`
- [x] `.github/workflows/deploy.yml`: the CI checks, then `main` → `wrangler deploy`,
      `development` → `wrangler versions upload --preview-alias development`; one
      concurrency group per branch, no cancel mid-deploy
- [x] Actions pinned to commit SHAs; shared `.github/actions/setup` (Rust 1.99.1 +
      wasm32, wasm-bindgen-cli 0.2.130, worker-build 0.9.0, pnpm, cargo + pnpm caches);
      `actionlint` clean
- [x] Root `wrangler.jsonc` = the Worker (`workers_dev` and `preview_urls` on, no
      `routes` yet); crate-local config, `functions/` and `js-ids.mjs` deleted; the
      old-id test stays
- [x] Vite chunk warning fixed (WebGPU build of three.js aliased away, `three` chunk,
      justified 700 kB limit)
- [x] `scripts/agent-smoke/mcp_sdk_smoke.mjs` (MCP TypeScript SDK v2): negotiates
      2026-07-28 (auto) and 2025-11-25 (legacy); no server bug found
- [x] ARCHITECTURE, README, RUNBOOK (numbered cutover + rollback), PLANNING, TASKS

## Done when

- [x] Production serves from the Worker; old short links resolve; the MCP endpoint works
      from a real agent client on https://meeting.mobayilo.com/mcp
- [x] Rollback steps written in the RUNBOOK

## Remaining (owner)

The RUNBOOK's "Cutover" steps 0–8: canary link, API token + secrets, confirm
the rate-limit `namespace_id`, first deploy on workers.dev + smoke tests, push,
stop the Pages Git build, move the domain, production smoke test, delete the
Pages project after 14 days.

## Outcome (2026-12-06, local)

- Worker name stays `meeting-mobayilo`: Cloudflare's Pages-to-Workers guide says
  the Worker name may equal the Pages project name (Workers live on workers.dev,
  Pages on pages.dev).
- `routes` are not in the config yet: the hostname still has the Pages CNAME, and a
  Worker Custom Domain cannot be created on a hostname with a CNAME. Step 6 adds them.
- Version URLs work for Workers with static assets (a version includes the assets);
  they are not shown in Workers Logs.
- Not verified: the workflows have not run on GitHub yet (no push).

## Cutover record (2026-12-06)

- Canary short link made on Pages before the move: `5JPHUPh`; it resolves on the Worker.
- First Worker deploy needed Analytics Engine enabled (owner, one click).
- Pages Git builds turned off by API (`production_deployments_enabled: false`,
  `preview_deployment_setting: none`).
- `wrangler deploy` with the custom domain was refused while the Pages CNAME existed
  (error 100117, "externally managed DNS records"); Wrangler cannot override it. The owner
  deleted the `meeting` CNAME at about 10:05:52 JST; a retry loop attached the domain at
  10:05:59. A probe every 2 s recorded no failed request during the move.
- The custom domain was then removed from the Pages project. GitHub secrets
  `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN` are set; the first CI runs on
  `development` (preview) and `main` (production) passed.
- Rollback target: the Pages project `meeting-mobayilo` (pages.dev only) is kept until
  2026-12-20, then deleted.
