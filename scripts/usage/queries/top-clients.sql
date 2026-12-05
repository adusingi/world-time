-- MCP clients by name and version, last 30 days. Legacy clients name
-- themselves only in `initialize`; modern (2026-07-28) clients in every call.
SELECT
  blob6 AS client,
  blob7 AS version,
  SUM(_sample_interval) AS requests
FROM meeting_mobayilo_usage
WHERE timestamp > NOW() - INTERVAL '30' DAY
  AND blob1 = 'mcp'
  AND blob6 != ''
GROUP BY client, version
ORDER BY requests DESC
LIMIT 25
