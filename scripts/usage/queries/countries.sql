-- Tool calls per country (request.cf.country), last 30 days.
SELECT
  blob5 AS country,
  SUM(_sample_interval) AS calls
FROM meeting_mobayilo_usage
WHERE timestamp > NOW() - INTERVAL '30' DAY
  AND blob2 != 'initialize'
GROUP BY country
ORDER BY calls DESC
LIMIT 30
