-- Error rate per interface, last 7 days. An error is any outcome other than
-- `ok`: bad input (invalid_request, unknown_time_zone, ...), rate_limited,
-- upstream_error, ... errors-by-code.sql breaks them down.
SELECT
  blob1 AS interface,
  SUM(_sample_interval) AS calls,
  sumIf(_sample_interval, blob3 != 'ok') AS errors,
  round(sumIf(_sample_interval, blob3 != 'ok') / SUM(_sample_interval), 4) AS error_rate
FROM meeting_mobayilo_usage
WHERE timestamp > NOW() - INTERVAL '7' DAY
  AND blob2 != 'initialize'
GROUP BY interface
ORDER BY calls DESC
