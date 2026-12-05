// Short share links — shared by POST /api/share and GET /s/:id.
//
// The KV namespace SHARE_LINKS maps a short id to a meeting link's `m` value
// (the wire format of src/shareLink.ts). The id is derived from the value
// itself (SHA-256, base62), so sharing the same cities twice returns the same
// link, a write never overwrites a different link, and links never expire.

// Longest `m` value we store. A 30-city link is about 2 KB; this leaves room.
export const MAX_VALUE_LENGTH = 4096;

// The `m` wire format only ever contains percent-encoded fields, digits, the
// "." and "-" of coordinates, and the "_" / "~" separators.
const VALUE_PATTERN = /^[A-Za-z0-9%._~-]+$/;

// Ids are base62; a fresh id is ID_LENGTH chars, longer only on a collision.
export const ID_PATTERN = /^[0-9A-Za-z]{6,16}$/;
const ID_LENGTH = 7;
const ID_MAX_LENGTH = 16;
const BASE62 = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

export function isValidValue(value) {
  return (
    typeof value === "string" &&
    value.length > 0 &&
    value.length <= MAX_VALUE_LENGTH &&
    VALUE_PATTERN.test(value)
  );
}

async function hashBase62(value) {
  const bytes = new Uint8Array(
    await crypto.subtle.digest("SHA-256", new TextEncoder().encode(value)),
  );
  let n = 0n;
  for (const b of bytes) n = (n << 8n) | BigInt(b);
  let out = "";
  while (out.length < ID_MAX_LENGTH) {
    out += BASE62[Number(n % 62n)];
    n /= 62n;
  }
  return out;
}

// Store `value` and return its short id. Idempotent: the same value always
// gets the same id. On the (very rare) case that the id prefix is taken by a
// different value, the id grows one char at a time.
export async function saveLink(kv, value) {
  const hash = await hashBase62(value);
  for (let len = ID_LENGTH; len <= ID_MAX_LENGTH; len++) {
    const id = hash.slice(0, len);
    const existing = await kv.get(id);
    if (existing === value) return id;
    if (existing === null) {
      await kv.put(id, value);
      return id;
    }
  }
  throw new Error("short-link id space exhausted");
}
