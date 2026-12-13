-- intake (T976): the web chat's browser binding and pre-code turn allowance (SEC-014, SEC-040,
-- SEC-042, D-6342). `browser_digest` is the SHA256 digest of the server guard's cookie-derived
-- ChatCsrf token (never the token or the cookie), set when the route's first admitted POST
-- creates the session; a POST from any other browser, a lost cookie or a changed portal session
-- gets a fresh chat. Old rows have none, so no route POST can use them (no silent claim).
-- `started_at` is the first admission: unverified bindings end an hour after it, verified ones
-- 24 hours after `verified_at`; nothing slides. `pre_code_turns` counts the message turns the
-- session was admitted before a request opened (ten per lifetime) and `last_turn_id` lets a
-- resent message pass without a second count. A digest, a counter, an ID and times only.
ALTER TABLE intake.web_chat_session
  ADD COLUMN browser_digest bytea CHECK (browser_digest IS NULL OR length(browser_digest) = 32),
  ADD COLUMN pre_code_turns integer NOT NULL DEFAULT 0 CHECK (pre_code_turns >= 0),
  ADD COLUMN last_turn_id uuid;
