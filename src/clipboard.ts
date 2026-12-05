// Copy text that is still being fetched, without losing the user's click.
//
// Safari only allows a clipboard write during the click that asked for it. A
// plain `await fetch(...)` then `writeText(...)` runs after that moment and is
// refused. A ClipboardItem built from a promise claims the clipboard now and
// fills it when the promise settles. Browsers without promise support in
// ClipboardItem take the plain path, which they allow after an await.
export async function copyText(text: Promise<string>): Promise<void> {
  if (typeof ClipboardItem !== "undefined" && navigator.clipboard?.write) {
    const blob = text.then((t) => new Blob([t], { type: "text/plain" }));
    try {
      await navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
      return;
    } catch {
      // Fall through: e.g. Firefox before 127 rejects a promise value.
    }
  }
  await navigator.clipboard.writeText(await text);
}
