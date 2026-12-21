-- messaging (T297): concurrent webhook load, L-2140 (T178, T105, D-3910).
-- The server's inbound_text route accepts replayed status callbacks as well
-- as inbound texts. Locate the line by SID and walk only final events newest
-- first. delivery_event_sid_idx (0043) finds each SID's newer events.
-- No unique SID assumption, copied history or change to consent purges.
CREATE INDEX outbox_delivery_line_idx ON messaging.outbox (provider_sid, recipient_kind)
  WHERE provider_sid IS NOT NULL;
CREATE INDEX delivery_event_final_idx ON messaging.delivery_event (id DESC)
  INCLUDE (provider_sid, status)
  WHERE status IN ('delivered', 'undelivered', 'failed');
