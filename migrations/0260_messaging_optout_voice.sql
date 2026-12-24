-- messaging (T1024): key 9 on the one safety call is its own way to revoke texting consent
-- (CALL-022, CON-022; L-2437, D-7669), logged with channel `voice`; it was logged as `owner`. Widens the channel
-- check of 0210_messaging_web_chat_optout.sql.
ALTER TABLE messaging.optout_event DROP CONSTRAINT optout_event_channel_check;
ALTER TABLE messaging.optout_event
  ADD CONSTRAINT optout_event_channel_check CHECK (channel IN (
    'text', 'email', 'email_reply', 'help_form', 'portal', 'owner', 'carrier', 'web_chat', 'voice'
  ));
