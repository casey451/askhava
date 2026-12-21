-- messaging (T379): L-2219 and L-2506 extend the carrier refusal schema owned
-- by T379 in 0231_messaging_text_retry_counted_attempt.sql (D-7417, L-2269).
-- A 21610 refusal retries suppression only, never the text or its counted failure.
-- Help-form opt-outs share the durable hold while an opt-out event cannot be
-- written. Same blind indexes as suppression, active version first (position 1).
-- The worker deletes these rows when it commits the event. A later START can lift
-- them first under the same number lock. No number, contact, or message is stored.
CREATE TABLE messaging.suppression_recovery (
    request_id uuid NOT NULL,
    ordinal integer NOT NULL CHECK (ordinal > 0),
    index_version smallint NOT NULL CHECK (index_version > 0),
    digest bytea NOT NULL CHECK (octet_length(digest) = 32),
    channel text NOT NULL CHECK (channel IN ('help_form', 'carrier')),
    detected text NOT NULL CHECK (detected ~ '^(carrier:21610|(word|phrase):[a-z0-9_. ]{1,64})$'),
    since timestamptz NOT NULL,
    lifted boolean NOT NULL, -- a later START already committed, retain evidence only
    PRIMARY KEY (request_id, ordinal)
);
CREATE INDEX suppression_recovery_number ON messaging.suppression_recovery (index_version, digest);
GRANT DELETE ON messaging.suppression_recovery TO askhava_app;
