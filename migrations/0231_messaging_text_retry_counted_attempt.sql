-- messaging (T379): D-7417, L-2269 (TXT-014, TXT-015): a text's failures count carrier refusals,
-- not claims. `counted_attempt` is the outbox row's claim count (`messaging.outbox.attempts`) when
-- its last failure was counted, so a repeat call for the same claim counts nothing twice, while a
-- claim that ended in a rate limit (D-4052 B20), a vault hold or another step that releases the row
-- counts nothing at all. Rows written before this column counted every claim, so they start at
-- their row's claim count today; 0 means no claim was counted yet.
ALTER TABLE messaging.text_retry
  ADD COLUMN counted_attempt integer NOT NULL DEFAULT 0 CHECK (counted_attempt >= 0);

UPDATE messaging.text_retry r SET counted_attempt = o.attempts
  FROM messaging.outbox o WHERE o.id = r.outbox_id;
