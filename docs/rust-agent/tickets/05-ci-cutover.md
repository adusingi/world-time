---
type: Ticket
title: "05 — CI + production cutover to the Worker"
description: GitHub Actions for checks and deploys, preview on the Worker, then move meeting.mobayilo.com from Pages to the Worker with the owner.
ticket_type: chore
status: todo
blocked_by: [02, 04]
branch: chore/ci-cutover
timestamp: 2026-12-06T00:52:23+09:00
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

## Done when

- [ ] Production serves from the Worker; old short links resolve; the MCP endpoint works
      from a real agent client on https://meeting.mobayilo.com/mcp
- [ ] Rollback steps written in the RUNBOOK
