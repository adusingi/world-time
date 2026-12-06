# Cutover: Pages → Worker (owner, one time) — World Time
*Moved out of `docs/RUNBOOK.md` on 2026-12-06 (ticket 07), after the cutover was done.
Rollback stays in the RUNBOOK.*

> **Done on 2026-12-06** (record in `docs/rust-agent/tickets/05-ci-cutover.md`). Kept for
> reference. Lesson: Wrangler cannot replace the CNAME that Pages created (error 100117);
> delete it first (step 6b), with a `wrangler triggers deploy` retry loop already running,
> so the move takes seconds.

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
   (RUNBOOK, "Release"). Check that both Actions runs are green and that the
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
   RUNBOOK "Health Checks", `curl -sI $B/s/<canary id>`,
   `pnpm smoke:mcp $B`, `uv run scripts/agent-smoke/utcp_smoke.py $B`, and a
   real agent: `claude mcp add --transport http meeting-mobayilo $B/mcp`,
   then ask it for a meeting time.
8. **Keep the Pages project for 14 days** as the rollback target (do not
   delete it, its deployments or its KV binding). After 14 quiet days, delete
   the Pages project.
