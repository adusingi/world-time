---
type: Ticket
title: "07 — The meet CLI: local, offline, agent-friendly"
description: Move the tool registry into a shared crate and build a native CLI (meet) on it, so coding agents, scripts and people can plan meetings locally and offline, with releases through GitHub and Homebrew.
ticket_type: feature
status: done
blocked_by: [05, 06]
branch: feat/cli
timestamp: 2026-12-06T15:04:33+09:00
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
   for the `adusingi/homebrew-tap` repo (evaluate `dist`/cargo-dist first). Creating the
   tap repo, tagging and publishing are owner steps.

## Done when

- [x] `meet-tools` extracted; Worker tests and the drift test still pass
- [x] Every command has tests (`assert_cmd`) and `--help` snapshots
- [x] `meet find` gives the same slots as `POST /api/v1/meeting-times` for the same input
- [x] Works with the network off (except `share` and `--online`)
- [x] A coding agent can use it from `meet --help` alone (try it with Claude Code)
- [x] Release workflow passes actionlint; owner release checklist in the RUNBOOK
- [x] cargo gates, `pnpm build` with no warnings
- [x] First release `meet-cli-v0.1.0` (2026-12-06): 5 targets + installers on GitHub Releases; formula in `adusingi/homebrew-tap` (copied by hand); `brew install adusingi/tap/meet` tested
- [x] Owner: add `HOMEBREW_TAP_TOKEN` (fine-grained, Contents read/write on `adusingi/homebrew-tap` only), then `publish-jobs = ["homebrew"]` + `dist generate` so releases update the tap by themselves
  (RUNBOOK, "Releasing the CLI")

## Result (2026-12-06, `feat/cli`)

- **Registry crate.** `crates/meet-tools`: `Tool`, `ToolDef`, `TOOLS`, the five tools, the
  `Host` trait (clock, origin, KV, cached GET), `ApiError`, short links. No Workers, wasm or
  HTTP-client dependency. The Worker re-exports it and keeps its own `Host: meet_tools::Host`
  (rate limit, metrics, vars). Proof: 19 router outputs (UTCP, OpenAPI, llms.txt, card, MCP
  `tools/list` and `tools/call` and REST for every tool, errors) dumped before and after the
  move are byte-identical.
- **CLI.** `meet now | convert | find | cities | share | call | tools | utcp-manual | about`.
  `--json` gives the API's `data` with the same key order; exit codes 0-5 in `meet --help`;
  stdin for `--input -` and `--busy -`; colour only on a TTY. Release binary about 6.0 MB
  stripped (2.6 MB `tar.xz`).
- **Cities.** GeoNames `cities15000` (CC BY 4.0), 34,268 cities, 877 KB gzipped in the binary;
  attribution in the README, `meet --version` and `meet about`. Exact name > alias > prefix;
  a qualifier (`Paris, TX`); the most populous wins at 5x, else exit 4 with candidates.
- **Parity.** A test runs `meet find --json` and the registry call for the same input
  (byte-equal). Checked once by hand against production: Tokyo, Paris, New York and Kigali,
  45 min, 2026-12-07..11, the same 10 slots byte-for-byte.
- **UTCP.** `meet utcp-manual`: one `cli` tool per registry tool, one string input `input`
  (the tool input as JSON, `contentSchema`), because UTCP passes arguments as text.
  `scripts/agent-smoke/utcp_cli_smoke.py` (python-utcp 1.2 + utcp-cli 1.1) passes; CI runs it.
- **Release.** cargo-dist 0.34, `.github/workflows/meet-cli-release.yml` (generated, actions
  SHA-pinned through `dist-workspace.toml`). Tags are `meet-cli-v*`, not `cli-v*`: dist reads
  the package name from the tag and rejects `cli-v0.1.0`. 5 targets, sha256, shell and
  PowerShell installers, formula `meet` for `adusingi/homebrew-tap`. CI builds and tests the
  CLI on Linux, macOS and Windows (pull requests only; deploys are unchanged).
- **Agent trial.** `claude -p "Use the meet CLI (run meet --help) to find a 30-minute slot next
  week for Tokyo, Paris and New York"` with only `meet` on PATH: it found the answer in 4
  calls. It had to read `meet find --help` to learn that no 09-17 slot fits all three; the
  text output now says so and names `--work-hours 07:00-22:00`, and a second run used it at
  once (12:00-13:30 UTC, Monday to Friday).
- Prod fixes on the same branch: `HEAD` like `GET` without a body on every Worker route;
  a real `/favicon.ico`.
