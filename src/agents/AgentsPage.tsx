import { useEffect, useMemo, useState } from "react";
import { Footer } from "../Footer.tsx";
import { CodeBlock } from "./CodeBlock.tsx";
import { clientSetups, type ClientSetup } from "./clients.tsx";

// "Use with your AI" (/agents): what the service does for an agent, and how
// to connect each client. Plain page: no WASM core, no globe.
const TOOLS: [string, string][] = [
  ["find_meeting_times", "Ranks meeting slots for people in different time zones, with working hours and busy times."],
  ["convert_time", "Converts a local time in one zone to other zones, also across DST changes."],
  ["search_cities", "Finds a city and its time zone."],
  ["get_current_time", "Tells the current date and time in any zone."],
  ["create_share_link", "Makes a short link to the planner, so the humans can see the result."],
];

const DISCOVERY: [string, string][] = [
  ["/llms.txt", "Guide for agents"],
  ["/api/v1/openapi.json", "OpenAPI"],
  ["/utcp", "UTCP manual"],
  ["/.well-known/agent-card.json", "A2A agent card"],
  ["#cli", "Command-line tool"],
];

// The selected client follows the URL hash (/agents#cursor), so a post can
// link straight to one client's steps. A link on the page that changes the
// hash (the "Command-line tool" link) also scrolls the tabs into view.
function useHashTab(setups: ClientSetup[]): [string, (id: string) => void] {
  const read = () => {
    const id = window.location.hash.slice(1);
    return setups.some((s) => s.id === id) ? id : setups[0].id;
  };
  const [tab, setTab] = useState(read);
  useEffect(() => {
    const onHash = () => {
      setTab(read());
      document.getElementById("setup-title")?.scrollIntoView({ behavior: "smooth", block: "start" });
    };
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, [setups]);
  const select = (id: string) => {
    history.replaceState(null, "", `#${id}`);
    setTab(id);
  };
  return [tab, select];
}

export function AgentsPage() {
  const origin = window.location.origin;
  const setups = useMemo(() => clientSetups(origin), [origin]);
  const [tab, setTab] = useHashTab(setups);
  const current = setups.find((s) => s.id === tab) ?? setups[0];

  useEffect(() => {
    document.title = "Use with your AI · World Time";
  }, []);

  return (
    <div className="min-h-screen text-fg">
      <main className="mx-auto w-full max-w-3xl px-5 pb-10 pt-8 sm:px-8 sm:pt-12">
        <a href="/" className="text-sm text-muted transition hover:text-accent">
          ← Meeting planner
        </a>

        <header className="mt-8">
          <p className="text-xs font-medium uppercase tracking-[0.3em] text-muted">For AI assistants and agents</p>
          <h1 className="font-mono-slab mt-3 text-4xl font-bold tracking-tight sm:text-5xl">Use with your AI</h1>
          <p className="mt-4 text-lg text-fg">The meeting planner your AI can use. Free, no sign-up, DST-correct.</p>
          <p className="mt-3 text-muted">
            Connect your assistant once. Then ask: <span className="text-fg">“Find 30 minutes next week for Tokyo, Paris and New York.”</span> It
            finds the slots, converts the times and gives you a link to share.
          </p>
        </header>

        <section aria-labelledby="url-title" className="mt-10 rounded-2xl border border-accent/25 bg-accent/[0.06] p-5">
          <h2 id="url-title" className="text-sm text-muted">
            MCP server URL (Streamable HTTP)
          </h2>
          <CodeBlock code={`${origin}/mcp`} label="MCP server URL" />
          <p className="mt-3 text-sm text-muted">No API key and no account. About 60 calls per minute for each client.</p>
        </section>

        <section aria-labelledby="setup-title" className="mt-12">
          <h2 id="setup-title" className="font-mono-slab text-xl font-bold">
            Set it up
          </h2>
          <div role="tablist" aria-label="Client" className="mt-4 flex flex-wrap gap-1.5">
            {setups.map((s) => (
              <button
                key={s.id}
                role="tab"
                id={`tab-${s.id}`}
                aria-selected={s.id === current.id}
                aria-controls="setup-panel"
                onClick={() => setTab(s.id)}
                className={`shrink-0 rounded-lg border px-3 py-1.5 text-sm transition ${
                  s.id === current.id
                    ? "border-accent/50 bg-accent/10 text-accent"
                    : "border-line text-muted hover:border-accent/40 hover:text-fg"
                }`}
              >
                {s.label}
              </button>
            ))}
          </div>
          <div id="setup-panel" role="tabpanel" aria-labelledby={`tab-${current.id}`} className="mt-4 rounded-2xl border border-line bg-panel p-5 shadow-[var(--card-shadow)]">
            <ol className="list-decimal space-y-2 pl-5 text-muted marker:text-muted-soft">
              {current.steps.map((step, i) => (
                <li key={i}>{step}</li>
              ))}
            </ol>
            {current.snippets?.map((s) => (
              <CodeBlock key={s.label} code={s.text} label={s.label} title={s.title} caption={s.caption} wrap={s.wrap} />
            ))}
            {current.note && <p className="mt-3 text-sm text-muted-soft">{current.note}</p>}
            <a href={current.docs} target="_blank" rel="noopener noreferrer" className="mt-4 inline-block text-sm text-accent transition hover:text-accent-strong">
              {current.label} docs ↗
            </a>
          </div>
        </section>

        <section aria-labelledby="tools-title" className="mt-12">
          <h2 id="tools-title" className="font-mono-slab text-xl font-bold">
            What your AI gets
          </h2>
          <dl className="mt-4 divide-y divide-line border-y border-line">
            {TOOLS.map(([name, text]) => (
              <div key={name} className="py-3 sm:grid sm:grid-cols-[13rem_1fr] sm:gap-4">
                <dt className="font-mono-slab text-sm text-accent sm:pt-0.5">{name}</dt>
                <dd className="mt-1 text-muted sm:mt-0">{text}</dd>
              </div>
            ))}
          </dl>
          <p className="mt-4 text-sm text-muted">
            All times use the IANA time-zone database, so daylight-saving changes are handled. The same tools are also a REST API,
            a UTCP manual, an A2A agent card and a command-line tool:
          </p>
          <ul className="mt-2 flex flex-wrap gap-x-5 gap-y-1 text-sm">
            {DISCOVERY.map(([path, label]) => (
              <li key={path}>
                <a href={path} className="text-accent transition hover:text-accent-strong">
                  {label}
                </a>
              </li>
            ))}
          </ul>
        </section>

        <section aria-labelledby="privacy-title" className="mt-12">
          <h2 id="privacy-title" className="font-mono-slab text-xl font-bold">
            Privacy
          </h2>
          <p className="mt-3 text-muted">
            We count tool calls: which tool, which interface, success or error, the country, and the name of the MCP client. The counts
            hold no IP addresses and nothing you send. There are no accounts, and a share link stores only its list of cities.
          </p>
        </section>
      </main>
      <div className="mx-auto w-full max-w-3xl px-5 pb-4 sm:px-8">
        <Footer />
      </div>
    </div>
  );
}
