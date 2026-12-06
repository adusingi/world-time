import { useEffect, useState, type ReactNode } from "react";
import { copyText } from "../clipboard.ts";

// A code snippet with a copy button that never covers the text.
// - With a `title`: a header row with the title and the button. The code
//   below keeps its layout and scrolls sideways if needed (programs, JSON).
//   With `wrap` (one or more one-line commands), each command wraps instead.
// - Without (one line: a URL, a shell command): the button sits beside the
//   text, which wraps.
// Wrapped commands break only between words and after a "/" in a URL, never
// after a "-" (world-time, --to) or inside a word; a token still wider than
// the box scrolls sideways. A wrapped line gets a hanging indent, so it still
// reads as one command. The breaks add no characters: selecting the text by
// hand gives exactly the command.
type Props = { code: string; label: string; title?: string; wrap?: boolean };

export function CodeBlock({ code, label, title, wrap }: Props) {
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
        <pre className={`${text} overflow-x-auto px-4 py-3.5 ${wrap ? "whitespace-pre-wrap" : ""}`}>
          <code>{wrap ? <Wrapped code={code} /> : code}</code>
        </pre>
      </div>
    );
  }
  return (
    <div className="mt-3 flex items-center gap-2 rounded-xl border border-line bg-panel-soft pr-2.5">
      <pre className={`${text} min-w-0 flex-1 overflow-x-auto whitespace-pre-wrap py-3.5 pl-4`}>
        <code>
          <Wrapped code={code} />
        </code>
      </pre>
      {button}
    </div>
  );
}

// Each line is a block with a hanging indent. Words are joined by plain
// spaces (break opportunities); inside a word, the parts between "/" are
// unbreakable and a <wbr> after each "/" is the only break.
function Wrapped({ code }: { code: string }) {
  return code.split("\n").map((line, i) => (
    <span key={i} className="block pl-[2ch] -indent-[2ch]">
      {line.split(" ").map((word, j) => (
        <span key={j}>
          {j > 0 && " "}
          {slashParts(word)}
        </span>
      ))}
    </span>
  ));
}

function slashParts(word: string): ReactNode[] {
  const parts = word.split(/(?<=\/)(?!\/)/); // "https://" stays whole
  return parts.map((part, k) => (
    <span key={k}>
      <span className="whitespace-nowrap">{part}</span>
      {k < parts.length - 1 && <wbr />}
    </span>
  ));
}
