# /// script
# requires-python = ">=3.10"
# dependencies = ["utcp>=1.2,<2", "utcp-http>=1.1,<2"]
# ///
"""Smoke test of the UTCP manual with the real python-utcp client.

Registers <base>/utcp, then calls search_cities and find_meeting_times
through the REST routes the manual points at. Exits non-zero on failure.

    uv run scripts/agent-smoke/utcp_smoke.py http://localhost:8787
    uv run scripts/agent-smoke/utcp_smoke.py https://meeting.mobayilo.com
"""

import asyncio
import sys
from datetime import datetime, timedelta, timezone

from utcp.utcp_client import UtcpClient

MANUAL = "meeting_mobayilo"
EXPECTED = {
    "find_meeting_times",
    "convert_time",
    "search_cities",
    "get_current_time",
    "create_share_link",
}


def next_week() -> tuple[str, str]:
    """Monday 00:00 UTC of next week, and the Saturday after it."""
    today = datetime.now(timezone.utc).replace(hour=0, minute=0, second=0, microsecond=0)
    monday = today + timedelta(days=7 - today.weekday())
    iso = lambda d: d.strftime("%Y-%m-%dT%H:%M:%SZ")  # noqa: E731
    return iso(monday), iso(monday + timedelta(days=5))


async def main(base: str) -> None:
    client = await UtcpClient.create(
        config={
            "manual_call_templates": [
                {
                    "name": MANUAL,
                    "call_template_type": "http",
                    "url": f"{base}/utcp",
                    "http_method": "GET",
                }
            ]
        }
    )
    tools = await client.search_tools("", limit=50)
    names = {t.name.split(".", 1)[1] for t in tools}
    print("tools:", sorted(names))
    assert names == EXPECTED, f"manual lists {names}, expected {EXPECTED}"

    cities = await client.call_tool(f"{MANUAL}.search_cities", {"q": "Kigali", "count": 2})
    first = cities["data"]["cities"][0]
    print("search_cities Kigali ->", first["city"], first["country"], first["tz"])
    assert first["tz"] == "Africa/Kigali", cities

    start, end = next_week()
    body = {
        "participants": [
            {"name": "Tokyo", "tz": "Asia/Tokyo"},
            {"name": "Paris", "tz": "Europe/Paris"},
            {"name": "New York", "tz": "America/New_York"},
        ],
        "window": {"start": start, "end": end},
        "duration_minutes": 30,
        "max_results": 3,
    }
    found = await client.call_tool(f"{MANUAL}.find_meeting_times", {"body": body})
    slots = found["data"]["slots"]
    assert found["success"] and slots, found
    print(f"find_meeting_times next week ({start} .. {end}):")
    for slot in slots:
        local = ", ".join(f"{p['name']} {p['local_start'][11:16]}" for p in slot["participants"])
        print(f"  {slot['start']}  in hours: {slot['participants_in_hours']}/3  ({local})")

    try:
        bad = await client.call_tool(f"{MANUAL}.find_meeting_times", {"body": {"participants": []}})
    except Exception as e:  # the client raises on HTTP 400
        print("bad input ->", str(e)[:160])
    else:
        raise AssertionError(f"bad input was accepted: {bad}")
    print("OK")


if __name__ == "__main__":
    asyncio.run(main(sys.argv[1].rstrip("/") if len(sys.argv) > 1 else "http://localhost:8787"))
