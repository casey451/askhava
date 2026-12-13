-- businesses (T977): the registry of laftly.com link `g` codes (BIZ-053, INT-047, D-6342, D-6751).
-- A web chat or sign-up records a `g` code only when it is an active row here, as stored; any
-- other value is recorded as `web`. A code is an opaque generated identifier for a group,
-- partner or flyer set, never a person's name or a phone number: the checks keep the allowed
-- format, refuse the reserved sources `web` and `text`, and refuse any code with seven or more
-- digits (contact-shaped). A code is retired by clearing `active`, never deleted, so a past
-- request's source stays explained. No rows are seeded.
CREATE TABLE businesses.source_code (
  code text PRIMARY KEY
    CHECK (code ~ '^[a-z0-9][a-z0-9_-]{0,31}$')
    CHECK (code NOT IN ('web', 'text'))
    CHECK (length(regexp_replace(code, '[^0-9]', '', 'g')) < 7),
  active boolean NOT NULL DEFAULT true,
  created_at timestamptz NOT NULL
);

REVOKE DELETE, TRUNCATE ON businesses.source_code FROM askhava_app;
GRANT SELECT, INSERT, UPDATE ON businesses.source_code TO askhava_app;
