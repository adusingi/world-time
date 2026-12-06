# /// script
# requires-python = ">=3.10"
# dependencies = ["utcp>=1.2,<2", "utcp-cli>=1.1,<2", "utcp-file>=1.1,<2", "utcp-http>=1.1,<2"]
# ///
"""Smoke test of `meet utcp-manual` with the real python-utcp client.

Validates the manual the local `meet` binary prints, registers it, and calls
the tools through UTCP `cli` call templates (no network). Exits non-zero on
failure.

    cargo build --release -p meet-cli
    uv run scripts/agent-smoke/utcp_cli_smoke.py target/release/meet
"""

import asyncio
import json
import os
import subprocess
import sys
import tempfile

from utcp.data.utcp_manual import UtcpManualSerializer
from utcp.utcp_client import UtcpClient

MANUAL = "meet"
EXPECTED = {
    "find_meeting_times",
    "convert_time",
    "search_cities",
    "get_current_time",
    "create_share_link",
}


async def main(binary: str) -> None:
    binary = os.path.abspath(binary)
    text = subprocess.run(
        [binary, "utcp-manual", "--bin", binary], check=True, capture_output=True, text=True
    ).stdout
    manual = json.loads(text)
    UtcpManualSerializer().validate_dict(manual)
    print("manual valid:", manual["utcp_version"], len(manual["tools"]), "tools")

    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "meet.utcp.json")
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        client = await UtcpClient.create(
            config={
                "manual_call_templates": [
                    {
                        "name": MANUAL,
                        "call_template_type": "file",
                        "file_path": path,
                        # The file manual's tools run through the cli protocol.
                        "allowed_communication_protocols": ["cli"],
                    }
                ]
            }
        )
        tools = await client.search_tools("", limit=50)
        names = {t.name.split(".", 1)[1] for t in tools}
        print("tools:", sorted(names))
        assert names == EXPECTED, f"manual lists {names}, expected {EXPECTED}"

        # Shell metacharacters in an argument stay data.
        now = await client.call_tool(
            f"{MANUAL}.get_current_time",
            {"input": json.dumps({"tzs": ["Asia/Tokyo", "Europe/Paris"]})},
        )
        print("get_current_time ->", [t["local_time"] for t in now["times"]])
        assert now["times"][0]["tz"] == "Asia/Tokyo", now

        cities = await client.call_tool(
            f"{MANUAL}.search_cities", {"input": json.dumps({"query": "Kigali", "count": 1})}
        )
        first = cities["cities"][0]
        print("search_cities Kigali ->", first["city"], first["country"], first["tz"])
        assert first["tz"] == "Africa/Kigali", cities

        body = {
            "participants": [
                {"name": "Tokyo", "tz": "Asia/Tokyo"},
                {"name": "Paris", "tz": "Europe/Paris"},
                {"name": "New York", "tz": "America/New_York"},
            ],
            "window": {"start": "2026-12-07T05:00:00Z", "end": "2026-12-11T15:00:00Z"},
            "duration_minutes": 30,
            "max_results": 3,
        }
        found = await client.call_tool(
            f"{MANUAL}.find_meeting_times", {"input": json.dumps(body)}
        )
        slots = found["slots"]
        assert len(slots) == 3, found
        print("find_meeting_times best:", slots[0]["start"], slots[0]["participants_in_hours"], "/3")

        bad = await client.call_tool(
            f"{MANUAL}.get_current_time", {"input": "{\"tzs\": [\"Mars/Base\"]} $(touch x)"}
        )
        assert bad["error"]["code"] == "invalid_json", bad
        print("bad input ->", bad["error"]["code"])
    print("OK")


if __name__ == "__main__":
    asyncio.run(main(sys.argv[1] if len(sys.argv) > 1 else "target/release/meet"))
