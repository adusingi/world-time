// Cloudflare Pages Function — POST /api/share
//
// Body: { "m": "<meeting-link value>" }  (see src/shareLink.ts for the format)
// Reply: 200 { "id": "k3Fz9aQ", "path": "/s/k3Fz9aQ" }
//        400 { "error": "..." } when the value is missing or malformed.
import { isValidValue, saveLink } from "../_lib/shortLinks.js";

const json = (body, status = 200) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });

export const onRequestPost = async ({ request, env }) => {
  let body;
  try {
    body = await request.json();
  } catch {
    return json({ error: "Body must be JSON: {\"m\": \"...\"}" }, 400);
  }
  const value = body?.m;
  if (!isValidValue(value)) {
    return json({ error: "Field \"m\" is missing or not a meeting-link value" }, 400);
  }
  const id = await saveLink(env.SHARE_LINKS, value);
  return json({ id, path: `/s/${id}` });
};
