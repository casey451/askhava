-- intake (T860)
-- TXT-032, D-5989, D-6037: web-only cards-out snapshot, no address or message body.
-- Job IDs refer across schemas by ID only (D-492).
CREATE TABLE intake.page_notice (
  job uuid NOT NULL,
  kind text NOT NULL CHECK (kind = 'cards_out_web'),
  count bigint NOT NULL CHECK (count > 0),
  held_until timestamptz,
  email_on_file boolean NOT NULL,
  created_at timestamptz NOT NULL,
  shown_at timestamptz CHECK (shown_at IS NULL OR shown_at >= created_at),
  PRIMARY KEY (job, kind)
);
GRANT SELECT, INSERT, UPDATE, DELETE ON intake.page_notice TO askhava_app;
