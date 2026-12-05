---
type: Ticket
title: "07 — The meet CLI: local, offline, agent-friendly"
description: Move the tool registry into a shared crate and build a native CLI (meet) on it, so coding agents, scripts and people can plan meetings locally and offline, with releases through GitHub and Homebrew.
ticket_type: feature
status: todo
blocked_by: [05, 06]
branch: feat/cli
timestamp: 2026-12-06T08:29:07+09:00
---

# 07 — The `meet` CLI: local, offline, agent-friendly

Part of [the map](/docs/rust-agent/map.md). Starts only after the production cutover (ticket 05, owner) and ticket 06 (owner, 2026-12-06). Decision D7 (one tool registry) now covers
a fifth view: CLI commands.

## Why

MCP and UTCP are remote. The CLI runs the Rust core on the user's machine: no network for
time-zone maths and the meeting search, busy times never leave the machine, no rate limit.
Coding agents (Claude Code, Codex, terminal agents) call a good CLI cheaply: they read
`--help` only when they need it, instead of loading every tool schema.

## Scope

1. **Shared registry crate `crates/meet-tools`**: move the `Tool` trait, `TOOLS`, the
   schemas and the `Host` trait out of `meet-worker`. The Worker keeps its routes and its
   Workers `Host`; behaviour and the drift test stay the same.
2. **`crates/meet-cli`**, binary `meet`, with a native `Host`:
   - Friendly commands: `meet now <city|tz>...`, `meet convert <time> --from --to...`,
     `meet find --tz ... --duration --next-week|--from --to [--busy file.json]`,
     `meet cities <query>`, `meet share <city|tz>...`.
   - A generic `meet call <tool> --input <json|->` for every tool in `TOOLS`, and
     `meet tools [--json]` to list them with their schemas.
   - Offline first: a bundled city list (pick a source with a clear licence and record the
     attribution) for `cities` and for city names in other commands; Open-Meteo only when
     `--online` is set or nothing matches. `share` calls the production API
     (`--api-url` to override) and says so.
   - Agent-friendly (load the `cli-for-agents` skill): `--json` on every command, stable
     exit codes, errors that say how to fix the input, examples in every `--help`, stdin
     support, no prompts, no colour when not a TTY.
   - `meet utcp-manual` prints a UTCP manual with `cli` call templates for the local binary.
3. **Release**: a GitHub Actions workflow on tags `cli-v*` that builds macOS (arm64,
   x86_64), Linux (x86_64, arm64) and Windows binaries with checksums; a Homebrew formula
   for a `mobayilo/homebrew-tap` repo (evaluate `dist`/cargo-dist first). Creating the
   tap repo, tagging and publishing are owner steps.

## Done when

- [ ] `meet-tools` extracted; Worker tests and the drift test still pass
- [ ] Every command has tests (`assert_cmd`) and `--help` snapshots
- [ ] `meet find` gives the same slots as `POST /api/v1/meeting-times` for the same input
- [ ] Works with the network off (except `share` and `--online`)
- [ ] A coding agent can use it from `meet --help` alone (try it with Claude Code)
- [ ] Release workflow passes actionlint; owner release checklist in the RUNBOOK
- [ ] cargo gates, `pnpm build` with no warnings
