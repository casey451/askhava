-- jobs (T1024): the browser a replacement quote-page link was made for (D-7605, SEC-037, TXT-018).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- When she replaces an address her links went to, the live token is replaced so whoever reads the
-- old address loses the page. issued_to is the browser that asked (SHA256 of its page CSRF token,
-- never the token), so that browser alone is sent on from a dead link to the live one (a double
-- submit, the back button). NULL on every other token. No contact value (PRIV-002). Existing rows
-- and grants are unchanged; a nullable column with no default rewrites nothing.
SET LOCAL lock_timeout = '2s';
ALTER TABLE jobs.quote_token
  ADD COLUMN issued_to bytea CHECK (octet_length(issued_to) = 32);
