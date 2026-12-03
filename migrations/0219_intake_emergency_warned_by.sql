-- intake (T873): how the INT-004 warning of a SAFE hold was issued (INT-004, INT-005, INT-037,
-- TXT-023, TXT-034; D-5989, D-5997, D-6036, D-6101).
-- intake.emergency_event.text_queued_at stays the single hold field, now read as "INT-004 warning
-- issued" (with warned_by 'none', "911 hold started at"); warned_by says how: 'text' (the INT-004
-- text was queued), 'page' (shown on the web chat page, no outbox or email row) or 'none' (the
-- consent guard refused the text; the hold is kept and a High call-back alert raised). It is NULL
-- exactly when text_queued_at is (a repeated hazard or an INT-037 question), so a row never claims
-- an SMS it did not queue. Every stamped row before this migration was a queued text. Codes only,
-- never homeowner text (PRIV-001). The update touches only rows with a stamp, a short scan.

ALTER TABLE intake.emergency_event ADD COLUMN warned_by text;

UPDATE intake.emergency_event SET warned_by = 'text' WHERE text_queued_at IS NOT NULL;

ALTER TABLE intake.emergency_event ADD CONSTRAINT emergency_event_warned_by_check
  CHECK ((warned_by IS NULL) = (text_queued_at IS NULL)
    AND (warned_by IS NULL OR warned_by IN ('text', 'page', 'none')));
