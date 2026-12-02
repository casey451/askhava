-- privacy (T877): the update address may also come from the web chat's update choice (TXT-018, INT-050, PRIV-001; D-5995, D-5997, D-6037).
-- privacy.update_email's source was only `quote_page` (migration 0215). An address typed at the
-- web chat's update choice (INT-050) is stored in the same row, sealed the same way, with the
-- source `web_chat`; either store replaces an earlier row and takes the new source. Any other
-- value is refused. The check keeps its name, so a refusal still names update_email_source_check.

ALTER TABLE privacy.update_email DROP CONSTRAINT update_email_source_check;
ALTER TABLE privacy.update_email ADD CONSTRAINT update_email_source_check
  CHECK (source IN ('quote_page', 'web_chat'));
