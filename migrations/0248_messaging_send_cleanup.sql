-- messaging (T379): L-2309, TXT-011, TXT-014, CON-014. Extend the claim identity
-- used by 0231_messaging_text_retry_counted_attempt.sql to deferred settlement.
-- Store only an opaque row ID, attempt, disposition and timing. A consent purge
-- removes this marker with its outbox row. No marker ever authorizes a send.
CREATE TABLE messaging.send_cleanup (
    outbox_id uuid PRIMARY KEY REFERENCES messaging.outbox (id) ON DELETE CASCADE,
    attempt integer NOT NULL CHECK (attempt > 0),
    disposition text NOT NULL CHECK (disposition IN
        ('release', 'carrier', 'rate', 'expire', 'block', 'hold')),
    held_until timestamptz,
    retry_at timestamptz NOT NULL,
    CHECK ((disposition = 'hold') = (held_until IS NOT NULL))
);
CREATE INDEX send_cleanup_due ON messaging.send_cleanup (retry_at, outbox_id);
GRANT UPDATE (retry_at), DELETE ON messaging.send_cleanup TO askhava_app;
