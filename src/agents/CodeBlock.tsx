import { useEffect, useState } from "react";
import { copyText } from "../clipboard.ts";

// A code snippet with a copy button that never covers the text.
// - With a `title` (multi-line snippets): a header row with the title and the
//   button; the code below keeps its layout and scrolls sideways if needed.
// - Without (one line: a URL, a shell command): the button sits beside the
//   text, which wraps at spaces on narrow screens.
export function CodeBlock({ code, label, title }: { code: string; label: string; title?: string }) {
  const [state, setState] = useState<"idle" | "copied" | "failed">("idle");

  useEffect(() => {
    if (state === "idle") return;
    const t = window.setTimeout(() => setState("idle"), 1600);
    return () => window.clearTimeout(t);
  }, [state]);

  async function copy() {
    // The text is already known, so the promise is resolved; copyText still
    // takes the Safari-safe path.
    try {
      await copyText(Promise.resolve(code));
      setState("copied");
    } catch {
      setState("failed");
    }
  }

  const button = (
    <button
      type="button"
      onClick={copy}
      aria-label={`Copy ${label}`}
      className="shrink-0 rounded-lg border border-line bg-panel px-2.5 py-1 text-xs text-muted transition hover:border-accent/50 hover:text-accent focus-visible:outline-2 focus-visible:outline-accent"
    >
      <span aria-live="polite">{state === "copied" ? "Copied" : state === "failed" ? "Select it" : "Copy"}</span>
    </button>
  );
  const text = "font-mono-slab text-[13px] leading-relaxed text-fg";

  if (title) {
    return (
      <div className="mt-3 rounded-xl border border-line bg-panel-soft">
        <div className="flex items-center justify-between gap-3 border-b border-line py-2 pl-4 pr-2.5">
          <span className="text-xs text-muted">{title}</span>
          {button}
        </div>
        <pre className={`${text} overflow-x-auto px-4 py-3.5`}>
          <code>{code}</code>
        </pre>
      </div>
    );
  }
  return (
    <div className="mt-3 flex items-center gap-2 rounded-xl border border-line bg-panel-soft pr-2.5">
      <pre className={`${text} min-w-0 flex-1 whitespace-pre-wrap py-3.5 pl-4 [overflow-wrap:anywhere]`}>
        <code>{code}</code>
      </pre>
      {button}
    </div>
  );
}
