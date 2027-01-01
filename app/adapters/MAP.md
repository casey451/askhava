# `laftly-adapters` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/ai.rs`: The AI adapter: sends one request to the Claude Messages API behind a single trait.
- `src/api.rs`: The public face of `laftly-adapters`: everything other crates may call.
- `src/base.rs`: What every adapter shares: the idempotency key, the error type and the HTTP clients.
- `src/card_detach.rs`: Asks Stripe to forget one saved card of a business that is leaving.
- `src/config.rs`: Reads the Twilio settings and the adapter mode once, when a program starts.
- `src/email.rs`: The email adapter: sends one finished email through Resend.
- `src/intent_list.rs`: Lists a Stripe customer's payments, to find one that a pick already owns.
- `src/letters.rs`: Not connected yet: the letters adapter, which mails an identity letter through Lob.
- `src/lib.rs`: Everything that talks to an outside vendor (`laftly-adapters`, layer 1).
- `src/license_sources.rs`: Reads the agencies' daily license lists and does the one live license lookup.
- `src/payments.rs`: The payments adapter: every call the app makes to Stripe, behind one trait.
- `src/payments/cancel.rs`: Cancels an unconfirmed Stripe payment under its retry key.
- `src/payments/refund_recovery.rs`: Recovers a lost refund answer after the provider forgets a request key.
- `src/payments/stripe_adapter.rs`: Implements the Stripe payment adapter and reads dispute evidence status.
- `src/tests/payments.rs`: Tests the payments module.
- `src/payments/tests/reconciliation.rs`: Checks charge, dispute and refund reconciliation against a local scripted vendor.
- `src/refusal.rs`: Says which adapter errors prove that a message never left, so sending again is safe.
- `src/resend_config.rs`: Reads the Resend email settings once, when a program starts.
- `src/signatures.rs`: Checks the signature of every incoming webhook before any other code sees it.
- `src/sms.rs`: The texting adapter: sends one finished text through Twilio.
- `src/sms/tests.rs`: Tests the sms module.
- `src/sms_list.rs`: Lists the texts Twilio has already sent, for the replay after a restore.
- `src/storage.rs`: The storage adapter: write-once files behind one trait.
- `src/verify.rs`: The codes adapter: sends a one-time code through Twilio Verify and checks it.
- `src/voice.rs`: The voice adapter: opens a phone call from a masked pool number, and ends it.
- `src/web_link.rs`: Reads a web link the same way a browser and the guarded fetch do.
- `src/tests/`: unit tests (5 files).
- `data/`: 1 file.
