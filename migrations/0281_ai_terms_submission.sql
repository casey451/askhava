-- ai (T1024): recognize a retry of one owner's terms form (AI-008, SEC-006).
-- Outside the runner, following 0274 through 0280 for the migration ordering anchor.
-- Existing records predate submission IDs. Leave them intact. Each new review can
-- repeat the same terms, but the same owner and submission cannot insert twice.
ALTER TABLE ai.provider_terms
  ADD COLUMN submitted_by uuid,
  ADD COLUMN submission_id uuid,
  ADD CONSTRAINT terms_submission_pair CHECK ((submitted_by IS NULL) = (submission_id IS NULL)),
  ADD CONSTRAINT terms_submission_once UNIQUE (submitted_by, submission_id);
