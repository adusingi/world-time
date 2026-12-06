import type { ReactNode } from "react";
// Named imports, so the bundle keeps only these fields.
import { docs as cliDocs, examples as cliExamples, install as cliInstall } from "../../crates/meet-cli/agent-guide.json";

// Setup steps per client. Checked against each client's docs on 2026-12-06
// (the `docs` links); update them here when a client changes its menus.
export type ClientSetup = {
  id: string;
  label: string;
  steps: ReactNode[];
  snippets?: Snippet[];
  note?: ReactNode;
  docs: string;
};

// `title` names a multi-line snippet in its header row; one-liners have none
// and may have a `caption` above them instead. `wrap`: see CodeBlock.
export type Snippet = { label: string; text: string; title?: string; caption?: string; wrap?: boolean };

const NAME = "meeting-mobayilo";
const json = (v: unknown) => JSON.stringify(v, null, 2);
const b = (text: string) => <b className="font-semibold text-fg">{text}</b>;

export function clientSetups(origin: string): ClientSetup[] {
  const mcp = `${origin}/mcp`;
  return [
    {
      id: "claude",
      label: "Claude",
      steps: [
        <>In claude.ai, open {b("Customize")} → {b("Connectors")}.</>,
        <>Click {b("+")} → {b("Add custom connector")}. Paste the URL and click {b("Continue")}.</>,
        <>Choose {b("No sign-in")}, then click {b("Add")}.</>,
        <>In a chat, click {b("+")} → {b("Connectors")} and turn the planner on.</>,
      ],
      note: <>The Free plan allows one custom connector. Team and Enterprise: an owner adds it in Organization settings first.</>,
      docs: "https://support.claude.com/en/articles/11175166-getting-started-with-custom-connectors-using-remote-mcp",
    },
    {
      id: "claude-code",
      label: "Claude Code",
      steps: [<>Run this in a terminal. Add {b("--scope user")} to use it in every project.</>, <>Check it with {b("/mcp")}.</>],
      snippets: [{ label: "Claude Code command", text: `claude mcp add --transport http ${NAME} ${mcp}` }],
      docs: "https://code.claude.com/docs/en/mcp",
    },
    {
      id: "chatgpt",
      label: "ChatGPT",
      steps: [
        <>On chatgpt.com, open {b("Plugins")} and click {b("+")} → {b("Add custom MCP server")}.</>,
        <>Enter a name and the URL. Choose {b("No authentication")}.</>,
        <>Create it as a plugin. In a chat, type {b("@")} and pick it.</>,
      ],
      note: <>Custom MCP servers depend on your ChatGPT plan and workspace settings. See OpenAI's help page.</>,
      docs: "https://help.openai.com/en/articles/12584461-developer-mode-and-mcp-apps-in-chatgpt",
    },
    {
      id: "cursor",
      label: "Cursor",
      steps: [<>Add this to {b("~/.cursor/mcp.json")} (all projects) or {b(".cursor/mcp.json")} (one project).</>],
      snippets: [{ label: "Cursor mcp.json", title: "mcp.json", text: json({ mcpServers: { [NAME]: { url: mcp } } }) }],
      docs: "https://cursor.com/docs/context/mcp",
    },
    {
      id: "vscode",
      label: "VS Code",
      steps: [
        <>Run {b("MCP: Add Server")} from the Command Palette, choose {b("HTTP")} and paste the URL.</>,
        <>Or add this to {b("~/.copilot/mcp-config.json")}, or to {b(".mcp.json")} in your project.</>,
      ],
      snippets: [
        { label: "VS Code MCP config", title: "mcp-config.json or .mcp.json", text: json({ mcpServers: { [NAME]: { type: "http", url: mcp } } }) },
      ],
      docs: "https://code.visualstudio.com/docs/copilot/customization/mcp-servers",
    },
    {
      id: "utcp",
      label: "UTCP",
      steps: [
        <>UTCP agents call the REST API directly. Register the manual at {b(`${origin}/utcp`)}.</>,
        <>Python: {b("pip install utcp utcp-http")}. TypeScript: {b("npm i @utcp/sdk @utcp/http")}.</>,
      ],
      snippets: [
        { label: "Python UTCP example", title: "Python", text: pythonUtcp(origin) },
        { label: "TypeScript UTCP example", title: "TypeScript", text: typescriptUtcp(origin) },
      ],
      docs: "https://www.utcp.io",
    },
    {
      id: "rest",
      label: "REST",
      steps: [
        <>Plain JSON over HTTPS. The OpenAPI document is at {b("/api/v1/openapi.json")}.</>,
      ],
      snippets: [{ label: "curl example", title: "find_meeting_times with curl", text: curl(origin) }],
      docs: `${origin}/llms.txt`,
    },
    {
      // Install commands and examples come from the CLI's agent guide, which
      // /llms.txt and the agent card use too and the CLI's tests run.
      id: "cli",
      label: "CLI",
      steps: [
        <>Install {b("meet")}: one small program for macOS, Linux and Windows.</>,
        <>Run it yourself, or tell your coding agent to use it. {b("meet --help")} shows examples for every command.</>,
      ],
      snippets: [
        ...cliInstall.map((i) => ({ label: `${i.via} install command`, caption: `${i.platform} · ${i.via}`, text: i.command })),
        { label: "CLI examples", title: "Examples", text: cliExamples.join("\n"), wrap: true },
      ],
      note: <>The search runs on your computer, without the network. Busy times stay on your machine, and there is no rate limit. {b("--json")} gives the same JSON as the API.</>,
      docs: cliDocs,
    },
  ];
}

function pythonUtcp(origin: string): string {
  return `import asyncio
from utcp.utcp_client import UtcpClient

async def main():
    client = await UtcpClient.create(config={"manual_call_templates": [{
        "name": "meeting_mobayilo", "call_template_type": "http",
        "url": "${origin}/utcp", "http_method": "GET"}]})
    result = await client.call_tool("meeting_mobayilo.convert_time", {
        "from": "Asia/Tokyo", "to": "Europe/Paris,America/New_York",
        "at": "2026-12-07T15:00"})
    print(result["data"])

asyncio.run(main())`;
}

function typescriptUtcp(origin: string): string {
  return `import { UtcpClient } from "@utcp/sdk";
import "@utcp/http";

const client = await UtcpClient.create(process.cwd(), {
  manual_call_templates: [{
    name: "meeting_mobayilo", call_template_type: "http",
    url: "${origin}/utcp", http_method: "GET",
  }],
});
const result = await client.callTool("meeting_mobayilo.convert_time", {
  from: "Asia/Tokyo", to: "Europe/Paris,America/New_York",
  at: "2026-12-07T15:00",
});
console.log(result.data);`;
}

function curl(origin: string): string {
  return `curl -s -X POST ${origin}/api/v1/meeting-times \\
  -H 'content-type: application/json' -d '{
  "participants": [
    { "name": "Aiko", "tz": "Asia/Tokyo" },
    { "name": "Paul", "tz": "Europe/Paris" },
    { "name": "Nina", "tz": "America/New_York" }
  ],
  "window": { "start": "2026-12-07T00:00:00Z",
              "end": "2026-12-12T00:00:00Z" },
  "duration_minutes": 30, "max_results": 3 }'`;
}
