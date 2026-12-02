-- portals (T936): SEC-055: bind Confirm challenges to the pick, person and purpose.
-- Preserve legacy rows, indexes and column-level UPDATE grants.
ALTER TABLE portals.code_challenge DROP CONSTRAINT code_challenge_purpose_check;
ALTER TABLE portals.code_challenge ADD COLUMN actor_id uuid;
ALTER TABLE portals.code_challenge ADD CONSTRAINT code_challenge_purpose_check CHECK (
    (purpose IN ('homeowner_signin', 'data_copy', 'data_delete') AND actor_id IS NULL)
    OR (purpose IN ('confirm_press', 'confirm_link') AND actor_id IS NOT NULL)
);
CREATE INDEX code_challenge_actor ON portals.code_challenge (purpose, subject_id, actor_id, id DESC)
    WHERE actor_id IS NOT NULL;
