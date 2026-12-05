-- Errors by interface, tool and code, last 7 days.
SELECT
  blob1 AS interface,
  blob2 AS tool,
  blob3 AS code,
  SUM(_sample_interval) AS calls
FROM meeting_mobayilo_usage
WHERE timestamp > NOW() - INTERVAL '7' DAY
  AND blob3 != 'ok'
GROUP BY interface, tool, code
ORDER BY calls DESC
LIMIT 50
