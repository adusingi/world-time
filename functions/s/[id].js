// Cloudflare Pages Function — GET /s/:id
//
// Resolves a short share link and redirects to the full meeting link
// (/?m=<value>), which the app already knows how to open. An unknown id goes
// to the home page instead of an error page.
import { ID_PATTERN } from "../_lib/shortLinks.js";

export const onRequestGet = async ({ request, params, env }) => {
  const id = String(params.id);
  const value = ID_PATTERN.test(id) ? await env.SHARE_LINKS.get(id) : null;
  const target = new URL(value ? `/?m=${value}` : "/", request.url);
  // Stored links never change, so the redirect can be cached for a long time.
  return new Response(null, {
    status: 302,
    headers: {
      location: target.toString(),
      "cache-control": value ? "public, max-age=86400" : "no-store",
    },
  });
};
