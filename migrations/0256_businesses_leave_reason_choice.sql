-- businesses (T1024): BIZ-054, L-1210. Skipping the optional reason must
-- leave no words. The original 0161 check still enforces length and blank
-- limits but accepts UNKNOWN for a missing choice with nonempty words.
-- Enforce new writes immediately, without rewriting old answers or holding
-- the schema lock for a historical scan. Validate separately after review.
SET LOCAL lock_timeout = '2s';
ALTER TABLE businesses.leave_reason
  ADD CONSTRAINT leave_reason_words_require_other
  CHECK (other_words IS NULL OR choice IS NOT DISTINCT FROM 'other') NOT VALID;
