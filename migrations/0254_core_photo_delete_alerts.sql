-- core (T297): PRIV-009, OPS-004, L-0864. The original photo handler had
-- no task marker. Preserve previously raised and resolved alerts. Retry
-- historical failures only if the handler recorded an explicit alert error.
UPDATE core.task SET terminal_alerted = true
WHERE kind = 'privacy.photo_delete' AND dead_at IS NOT NULL
  AND NOT terminal_alerted
  AND last_error IS DISTINCT FROM 'photo object delete failed and its alert was not stored';
