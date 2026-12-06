# RUNBOOK — World Time
*Last updated: 2026-12-06*

> One Cloudflare Worker in Rust (`crates/meet-worker`, config `wrangler.jsonc`)
> serves the Vite app from `dist/`, `/geo`, short share links (KV), the REST API
> and the agent endpoints. GitHub Actions builds and deploys it. No database;
> one Worker secret (`MCP_REGISTRY_AUTH`, a public key, optional). Until the cutover below, production is still the old Pages
> project `meeting-mobayilo`.

---

## Ports at a Glance

| Service | Port | URL |
|---|---|---|
| Vite dev server (hot reload; proxies Worker paths to :8787) | 5173 | http://localhost:5173 |
| `wrangler dev` (Worker + `dist/`) | 8787 | http://localhost:8787 |
| Vite preview (built app, no Worker) | 4173 | http://localhost:4173 |

---

## First-Time Setup

```bash
corepack enable                       # pinned pnpm (11.7.0)
pnpm install                          # Node >= 20
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # = Cargo.lock
cargo install worker-build --version 0.9.0 --locked
```

No `.env` files or secrets are needed locally. `wrangler dev` keeps local KV
and rate-limit state in `.wrangler/` (gitignored).

---

## Daily Development

```bash
pnpm dev:full               # Worker + Vite in one terminal; open :5173; Ctrl-C stops both
pnpm dev                    # UI with hot reload; uses a running Worker, else long links, no /geo
pnpm build                  # pnpm wasm + tsc -b + vite build -> dist/
pnpm exec wrangler dev      # Worker + dist/ on :8787; rebuilds when Rust sources change
```

How the local stack fits together:

- Vite (`vite.config.ts`, `scripts/worker-proxy.ts`) proxies the paths in
  `assets.run_worker_first` of `wrangler.jsonc` to `WORKER_URL` (default
  `http://localhost:8787`). Add a Worker route there and the proxy follows.
- The Host header is kept, so the Worker builds URLs on :5173: "Share plan"
  copies `http://localhost:5173/s/<id>`, and `/s/<id>` redirects to
  `http://localhost:5173/?m=...`. Local short links live in `.wrangler/` KV.
- Without a Worker, proxied paths answer 502 and Vite prints one hint; the app
  falls back to the long link and the browser time zone.
- `pnpm dev:full` (`scripts/dev-full.mjs`) writes a placeholder `dist/index.html`
  if `dist/` is missing (wrangler needs the folder). Rust changes in
  `crates/meet-worker` rebuild the Worker; changes in `crates/meet-wasm` need a
  restart, as with `pnpm dev`.

Share the dev server through a quick tunnel: `cloudflared tunnel --url
http://localhost:5173` (`vite.config.ts` allows `*.trycloudflare.com`).

### Checks (the same as CI)

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p meet-worker -p meet-wasm --target wasm32-unknown-unknown --all-targets -- -D warnings
cargo test --workspace
pnpm build                                  # must print no "(!)" warning
pnpm exec wrangler deploy --dry-run --outdir /tmp/meet-worker
```

### Agent smoke tests (against `wrangler dev` or production)

```bash
pnpm smoke:mcp http://localhost:8787                            # MCP TypeScript SDK v2
uv run scripts/agent-smoke/utcp_smoke.py http://localhost:8787  # python-utcp
```

---

## CI and Deploy (GitHub Actions)

| Event | Workflow | What runs |
|---|---|---|
| Pull request, push to a feature branch | `ci.yml` | fmt, clippy (native + wasm32), test, `pnpm build` (no warnings), `wrangler deploy --dry-run` |
| Push to `development` | `deploy.yml` | the CI checks, then `wrangler versions upload --preview-alias development` |
| Push to `main` | `deploy.yml` | the CI checks, then `wrangler deploy` (production) |

- The preview is a **Version URL**: `https://development-meeting-mobayilo.<subdomain>.workers.dev`.
  It does not change production. It uses the production bindings (the same KV
  namespace; ids are content hashes, so a preview cannot overwrite a link).
- Secrets: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID` (repository secrets).
- Tool versions are pinned in `.github/actions/setup/action.yml` (Rust 1.99.1,
  wasm-bindgen-cli 0.2.130, worker-build 0.9.0, Node 22). Bump them together
  with your local tools.
- Workers Builds (Cloudflare's own CI) is not used: its image has no Rust.

### Release

```bash
git push origin development                 # checks + preview version
git switch main && git merge --ff-only development
git push origin main                        # checks + production deploy (~5-10 min)
```

### Manual deploy (from a logged-in machine)

```bash
pnpm exec wrangler login
pnpm run deploy                             # = pnpm build && wrangler deploy
```

Use `pnpm run deploy`, not `pnpm deploy` (a pnpm built-in).

---

## Cutover: Pages → Worker (owner, one time)

> **Done on 2026-12-06** (record in `docs/rust-agent/tickets/05-ci-cutover.md`). Kept for
> reference and for the rollback below. Lesson: Wrangler cannot replace the CNAME that Pages
> created (error 100117); delete it first (step 6b), with a `wrangler triggers deploy` retry
> loop already running, so the move takes seconds.

Do the steps in this order. Each step is safe to stop after. Until step 6,
https://meeting.mobayilo.com is still served by the Pages project.

0. **Canary link.** Create a short link on the current production and note the id:
   `curl -s -X POST https://meeting.mobayilo.com/api/share -d '{"m":"Paris_France_Europe%2FParis_48.86_2.35"}'`
   → `{"id":"<id>",…}`. Step 7 checks that this old link still resolves.
1. **API token + secrets.** Cloudflare dashboard → My Profile → API Tokens →
   template **"Edit Cloudflare Workers"**; account = this account, zone =
   `mobayilo.com` (it includes Workers Scripts, KV and Workers Routes edit).
   Then add the repository secrets:
   `gh secret set CLOUDFLARE_API_TOKEN` and `gh secret set CLOUDFLARE_ACCOUNT_ID`.
2. **Rate-limit namespace id.** `wrangler.jsonc` → `ratelimits[0].namespace_id`
   is `"1001"`. It is a number the account picks; nothing is created in the
   dashboard. Two bindings with the same id share counters, also across
   Workers. Check that no other Worker in the account uses `1001` (search the
   other repos' wrangler configs); otherwise pick a free number and commit it.
3. **First Worker deploy on workers.dev.** From a logged-in machine on
   `development` (with this work merged): `pnpm run deploy`. The config has no
   `routes`, so the Worker gets only `https://meeting-mobayilo.<subdomain>.workers.dev`.
   The name equals the Pages project name; Cloudflare allows this (the Pages
   migration guide says the Worker name "can be the same as your existing
   Pages project name"), and keeping it keeps the Version URL alias and logs
   readable. Smoke test it (`W=` that URL):
   `pnpm smoke:mcp $W`, `uv run scripts/agent-smoke/utcp_smoke.py $W`,
   `curl -sI $W/s/<canary id>` (302 to `/?m=Paris…`: the KV is shared),
   and open `$W/` in a browser (dial, globe, "Share plan").
4. **Push.** `git push origin development`, then fast-forward `main` and push it
   (see Release). Check that both Actions runs are green and that the
   development Version URL loads. The pushes also start Pages Git builds;
   they fail (no Rust in the Pages image), and a failed build does not
   change the live Pages deployment.
5. **Stop the Pages Git build.** Pages project `meeting-mobayilo` → Settings →
   Build → Branch control: turn off "Enable automatic production branch
   deployments" and set preview branches to "None".
6. **Move the custom domain** (a short interruption, about a minute).
   a. Add to `wrangler.jsonc` (and commit it on `development`):
      ```jsonc
      "routes": [{ "pattern": "meeting.mobayilo.com", "custom_domain": true }],
      "workers_dev": false,
      ```
      Keep `"preview_urls": true`. Wrangler treats the config as the source
      of truth: a later deploy without `routes` removes the domain again.
   b. DNS for `mobayilo.com`: delete the `meeting` CNAME (→ `meeting-mobayilo.pages.dev`).
   c. Pages project → Custom domains → remove `meeting.mobayilo.com`.
   d. At once, from the machine: `pnpm run deploy`. Wrangler creates the
      Custom Domain (DNS record + certificate).
   e. Push the commit from (a) to `development` and `main`, so CI deploys
      the same config.
7. **Smoke test production.** `B=https://meeting.mobayilo.com`:
   [Health checks](#health-checks), `curl -sI $B/s/<canary id>`,
   `pnpm smoke:mcp $B`, `uv run scripts/agent-smoke/utcp_smoke.py $B`, and a
   real agent: `claude mcp add --transport http meeting-mobayilo $B/mcp`,
   then ask it for a meeting time.
8. **Keep the Pages project for 14 days** as the rollback target (do not
   delete it, its deployments or its KV binding). After 14 quiet days, delete
   the Pages project.

### Rollback

- **A bad Worker release** (domain on the Worker):
  `pnpm exec wrangler deployments list`, then
  `pnpm exec wrangler rollback <version-id> --message "why"`. Always give the
  version id: development uploads versions too, so "the previous version" may
  be a preview. A rollback restores code and assets; bindings stay. Then
  revert the bad commit on `main`, or the next deploy brings it back.
- **Back to Pages** (within the 14 days): remove `routes` from
  `wrangler.jsonc` (set `workers_dev` back to `true`) and `pnpm run deploy`,
  or remove the domain under Worker → Settings → Domains & Routes; then Pages
  project → Custom domains → add `meeting.mobayilo.com` again (Pages creates
  the CNAME). The last Pages deployment is served as before, and short links
  made on the Worker still resolve there (same KV namespace, same ids).
  Commit the config change, so CI does not re-add the domain.

---

## After the cutover: distribution and metrics (owner, ticket 06)

Do these after cutover step 8. Every step publishes or creates something, so
only the owner does them. Keep keys and tokens in the password manager, never in git.

1. **Analytics Engine.** Nothing to create: the first data point creates the
   dataset `meeting_mobayilo_usage`. If a deploy fails on the `USAGE` binding,
   enable Analytics Engine once in the dashboard (Storage & databases →
   Analytics Engine) and deploy again. Check after a few calls (step 2).
2. **Read token for queries.** My Profile → API Tokens → Create Custom Token:
   permission *Account → Account Analytics → Read*, this account only. Then
   `export CLOUDFLARE_ACCOUNT_ID=… CLOUDFLARE_ANALYTICS_TOKEN=…` and
   `pnpm usage calls-per-day` (`pnpm usage` lists all saved queries).
3. **Registry key + DNS proof** (done 2026-12-06). The Ed25519 key is at
   `~/.config/mobayilo/mcp-registry/mobayilo-com-ed25519.pem` (mode 600; keep a copy
   in the password manager, never in git). OpenSSL 3+ is needed (LibreSSL cannot do
   Ed25519). The TXT record on `mobayilo.com` (name `@`) holds the public key:
   ```bash
   K=~/.config/mobayilo/mcp-registry/mobayilo-com-ed25519.pem
   echo "v=MCPv1; k=ed25519; p=$(openssl pkey -in $K -pubout -outform DER | tail -c 32 | base64)"
   dig +short TXT mobayilo.com | grep MCPv1          # must match
   ```
   It grants `com.mobayilo/*`: every Mobayilo product can publish with the same key.
4. **Publish to the MCP Registry.** `brew install mcp-publisher`, then:
   ```bash
   pnpm registry:validate
   mcp-publisher login dns --domain mobayilo.com \
     --private-key "$(openssl pkey -in $K -noout -text | sed -n '/priv:/,/pub:/p' | sed '1d;$d' | tr -d ' :\n')"
   mcp-publisher publish
   curl -s 'https://registry.modelcontextprotocol.io/v0/servers?search=com.mobayilo'
   ```
   The login token expires after a while; log in again before each publish. For a
   new release, raise `version` in `server.json` and in `crates/meet-worker/Cargo.toml`
   together (a test checks they match), deploy, then publish again.
5. **Directory submissions.** Texts and links: `docs/marketing/listings.md`
   (Smithery, PulseMCP, mcp.so, Glama, the UTCP list). Most directories also
   read the official registry, so do step 4 first.
6. **Launch posts.** `docs/marketing/` (index: `docs/marketing/index.md`):
   article, Show HN, Product Hunt, 30-second demo script. Before posting, run
   the [Health checks](#health-checks) and connect one real client from
   https://meeting.mobayilo.com/agents.

---

## Health Checks

```bash
B=https://meeting.mobayilo.com
curl -sI $B/ | head -1                              # 200
curl -s -o /dev/null -w '%{http_code}\n' $B/some/deep/link   # 200 (SPA fallback)
curl -s $B/geo                                      # {"city":…,"timezone":…}
curl -s -X POST $B/api/share -d '{"m":"Paris_France_Europe%2FParis_48.86_2.35"}'
curl -sI $B/s/<id> | grep -i location              # /?m=Paris…
curl -s "$B/api/v1/time?tz=Asia/Tokyo"             # {"success":true,…}
curl -s $B/llms.txt | head -3
curl -s $B/utcp | head -c 120; echo
curl -s $B/.well-known/agent-card.json | head -c 120; echo
curl -s -o /dev/null -w '%{http_code}\n' $B/agents   # 200 (Use with your AI)
pnpm exec wrangler tail meeting-mobayilo            # live logs (Workers Logs in the dashboard)
```

---

## Common Troubleshooting

### `wrangler dev` hangs, "Critical error … observability::active_span"
The local runtime is too old for workers-rs 0.9. Use wrangler ≥ 4.171
(`pnpm install` gives the pinned one) and run it with `pnpm exec`.

### `pnpm dev`: "[worker-proxy] … the Worker … is not reachable"
Expected when only Vite runs. Use `pnpm dev:full`, or start
`pnpm exec wrangler dev` in another terminal. Port 8787 taken: run
`WORKER_PORT=8788 pnpm dev:full`.

### `pnpm wasm`: "wasm-bindgen-cli X is required"
Install the version it prints (it must equal the crate in `Cargo.lock`).

### pnpm install tries to build sharp
`pnpm-workspace.yaml` denies sharp's build script on purpose (Homebrew vips
triggers a broken source build). Keep that file.

### Deploy job: "Set the CLOUDFLARE_API_TOKEN … secrets"
The repository secrets are missing (cutover step 1).

### `429 rate_limited` while testing
60 calls per minute per IP and location for `/api/v1` and `/mcp`. Wait a minute.

### City search or weather not loading
They call Open-Meteo from the browser. Check the network and the console; the
clock, dial and globe still work offline.

### Globe is blank
WebGL must be on, and `public/countries-110m.geojson` must be present.
