-- calls (T635): preserve safety call evidence across audit failures (CALL-019, CALL-022, L-2432).
-- No phone, SID or message content. Old claims alone cannot prove placement.
CREATE TABLE calls.safety_dial (
    alert_id uuid PRIMARY KEY,
    message_id uuid NOT NULL,
    script_version text NOT NULL,
    dialed_at timestamptz NOT NULL,
    outcome text CHECK (outcome IN ('calls.safety_call_placed', 'calls.safety_call_unknown',
                                    'calls.safety_call_failed', 'calls.safety_call_unsent')),
    audited boolean NOT NULL DEFAULT false,
    flagged boolean NOT NULL DEFAULT false
);
GRANT UPDATE (outcome, audited, flagged) ON calls.safety_dial TO askhava_app;
CREATE INDEX safety_dial_pending_idx ON calls.safety_dial (dialed_at, alert_id)
 WHERE NOT audited OR (NOT flagged AND outcome = 'calls.safety_call_unknown');
