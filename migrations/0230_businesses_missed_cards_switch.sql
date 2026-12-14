-- businesses (T685): the owner's on/off switch for the monthly missed-cards account email
-- (BIZ-044, D-331, D-1994, D-7247). On by default, so every business, old or new, gets the email
-- when `messaging::api::missed_email_due` says so; only the account owner turns it off or back on
-- (`businesses::api::set_missed_cards_email`). Read by the `picks.missed_cards_email` run.
ALTER TABLE businesses.business
  ADD COLUMN missed_cards_email boolean NOT NULL DEFAULT true;
