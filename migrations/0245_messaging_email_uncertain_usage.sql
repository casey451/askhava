-- messaging (T379): provider outcome accounting, L-2119 (OPS-038, SEC-018).
-- Like 0231's distinction between a claim and a counted provider outcome, an
-- email lease is not evidence of quota use. Keep the latest possible charge
-- through backoff, lease recovery and drop, independently of 0207's immutable
-- first_unsure_at (the idempotency deadline). No new grants or contact data.
ALTER TABLE messaging.email_outbox ADD COLUMN uncertain_usage_at timestamptz;

-- Old workers stored only the first unknown time. Reserve conservatively for
-- rollout day for active sends and unresolved calls that could have retried
-- today (D-4327's 23-hour retry window). Never change their retry deadlines.
UPDATE messaging.email_outbox SET uncertain_usage_at = now()
 WHERE status = 'sending' OR
       (status IN ('queued', 'dropped') AND
        first_unsure_at >= date_trunc('day', now(), 'UTC') - interval '23 hours');

CREATE INDEX email_outbox_uncertain_usage_idx ON messaging.email_outbox (uncertain_usage_at)
 WHERE uncertain_usage_at IS NOT NULL AND status <> 'sent';
