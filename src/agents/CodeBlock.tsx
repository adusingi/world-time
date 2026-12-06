import { useEffect, useState } from "react";
import { copyText } from "../clipboard.ts";

// A code snippet with a copy button that never covers the text.
// - With a `title` (multi-line snippets): a header row with the title and the
//   button; the code below keeps its layout and scrolls sideways if needed.
//   With `wrap` (a list of one-line commands), each line wraps instead, with
//   a hanging indent so a wrapped command still reads as one, and only
//   between words.
// - Without (one line: a URL, a shell command): the button sits beside the
//   text, which wraps at spaces on narrow screens. A `caption` (one-liners
//   only) names it above the box.
type Props = { code: string; label: string; title?: string; caption?: string; wrap?: boolean };

export function CodeBlock({ code, label, title, caption, wrap }: Props) {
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
        {wrap ? (
          <pre className={`${text} overflow-x-auto whitespace-pre-wrap px-4 py-3.5`}>
            <code>
              {code.split("\n").map((l, i) => (
                <span key={i} className="block pl-[2ch] -indent-[2ch]">
                  {/* Break only between words, never inside a flag like --to. */}
                  {l.split(" ").map((word, j) => (
                    <span key={j}>
                      {j > 0 && " "}
                      <span className="whitespace-nowrap">{word}</span>
                    </span>
                  ))}
                </span>
              ))}
            </code>
          </pre>
        ) : (
          <pre className={`${text} overflow-x-auto px-4 py-3.5`}>
            <code>{code}</code>
          </pre>
        )}
      </div>
    );
  }
  const line = (
    <div className={`${caption ? "mt-1.5" : "mt-3"} flex items-center gap-2 rounded-xl border border-line bg-panel-soft pr-2.5`}>
      <pre className={`${text} min-w-0 flex-1 whitespace-pre-wrap py-3.5 pl-4 [overflow-wrap:anywhere]`}>
        <code>{code}</code>
      </pre>
      {button}
    </div>
  );
  if (!caption) return line;
  return (
    <div className="mt-4">
      <p className="text-xs text-muted">{caption}</p>
      {line}
    </div>
  );
}
