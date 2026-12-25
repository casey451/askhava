# `laftly-adapters` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/ai.rs`: The AI adapter: the Claude Messages API shape behind one trait, reachable during the build only at the deterministic stand-in.
- `src/api.rs`: The public face of `laftly-adapters`: everything other crates may call.
- `src/base.rs`: Shared pieces of every adapter.
- `src/card_detach.rs`: The Stripe card detach a leaving business's saved cards go through.
- `src/config.rs`: Adapter mode and Twilio settings, parsed once at startup.
- `src/email.rs`: The email adapter: Resend behind one trait.
- `src/intent_list.rs`: A Stripe customer's PaymentIntents, read back to find one a pick already owns.
- `src/letters.rs`: The letters adapter: Lob behind one trait.
- `src/lib.rs`: Vendor adapters.
- `src/license_sources.rs`: The license-source adapter: the agencies' daily lists and the one live lookup behind one trait.
- `src/payments.rs`: The payments adapter: Stripe behind one trait.
- `src/resend_config.rs`: Resend settings, parsed once at startup.
- `src/signatures.rs`: Inbound webhook signature checks.
- `src/sms.rs`: The texting adapter: Twilio Messaging behind one trait.
- `src/sms_list.rs`: Listing Twilio's sent log for the replay after a restore.
- `src/storage.rs`: The storage adapter: write-once objects behind one trait.
- `src/verify.rs`: The Verify adapter: Twilio Verify behind one trait.
- `src/voice.rs`: The voice adapter: standard programmable voice behind one trait.
- `src/tests/`: in-crate tests (6 files).
- `data/`: 1 file.
