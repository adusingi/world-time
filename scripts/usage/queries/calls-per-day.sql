-- Tool calls per day, interface (rest, utcp, mcp) and tool, last 30 days.
-- Counts are weighted by _sample_interval (Analytics Engine sampling).
-- MCP `initialize` handshakes are not tool calls; top-clients.sql uses them.
SELECT
  toStartOfDay(timestamp) AS day,
  blob1 AS interface,
  blob2 AS tool,
  SUM(_sample_interval) AS calls
FROM meeting_mobayilo_usage
WHERE timestamp > NOW() - INTERVAL '30' DAY
  AND blob2 != 'initialize'
GROUP BY day, interface, tool
ORDER BY day DESC, calls DESC
