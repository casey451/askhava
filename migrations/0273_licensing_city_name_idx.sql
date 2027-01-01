-- licensing (T1024): find one business on the day's city list without reading the whole list (LIC-010, LIC-011; Hermes L-1948).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- Each index holds one of a row's three names cut down to its ASCII letters and digits in lower
-- case, after NFC and with U+0130 as `i`. Two names LIC-011's comparison calls equal always have
-- the same cut-down form, so `city_list::candidates` reads by it and the Rust comparison decides.
-- The expression must stay word for word that function's, or PostgreSQL reads the whole list again.
-- `normalize` needs a UTF8 database, as every Laftly one is. Plain (not CONCURRENTLY) builds, as in
-- 0182: the table is small before launch and a migration runs in one transaction. No new grant.
SET LOCAL lock_timeout = '2s';
CREATE INDEX city_license_entry_business_key_idx ON licensing.city_license_entry (import_id,
  regexp_replace(lower(replace(normalize(business_name, NFC), U&'\0130', 'i') COLLATE "C"), '[^a-z0-9]', '', 'g'));
CREATE INDEX city_license_entry_trade_key_idx ON licensing.city_license_entry (import_id,
  regexp_replace(lower(replace(normalize(trade_name, NFC), U&'\0130', 'i') COLLATE "C"), '[^a-z0-9]', '', 'g'));
CREATE INDEX city_license_entry_owner_key_idx ON licensing.city_license_entry (import_id,
  regexp_replace(lower(replace(normalize(owner_name, NFC), U&'\0130', 'i') COLLATE "C"), '[^a-z0-9]', '', 'g'));
