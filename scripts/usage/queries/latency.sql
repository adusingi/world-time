-- Latency per tool, last 7 days (double1, milliseconds). In a Worker the
-- clock moves only across I/O, so this is mostly time spent waiting on KV
-- and upstream APIs, not CPU time.
SELECT
  blob2 AS tool,
  SUM(_sample_interval) AS calls,
  quantileExactWeighted(0.5)(double1, _sample_interval) AS p50_ms,
  quantileExactWeighted(0.95)(double1, _sample_interval) AS p95_ms
FROM meeting_mobayilo_usage
WHERE timestamp > NOW() - INTERVAL '7' DAY
  AND blob2 != 'initialize'
GROUP BY tool
ORDER BY calls DESC
