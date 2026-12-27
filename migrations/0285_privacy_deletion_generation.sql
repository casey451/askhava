-- privacy (T947): admission snapshots for delayed writes (PRIV-007, PRIV-009, PRIV-011).
-- Advance the counter even on an empty delete. Contact deletion preserves the locked
-- phone row. Photos identify only a job, so each job has its own independent clock.
ALTER TABLE privacy.contact ADD COLUMN deletion_generation bigint NOT NULL DEFAULT 0;
CREATE TABLE privacy.photo_generation (
    job_id uuid PRIMARY KEY,
    generation bigint NOT NULL DEFAULT 0
);
GRANT SELECT, INSERT ON privacy.photo_generation TO laftly_app;
GRANT UPDATE (generation) ON privacy.photo_generation TO laftly_app;
