//! The public face of `laftly-adapters`: everything other crates may call (D-481).
//!
//! The Twilio settings and fixed masked pool (CALL-017), the derived
//! idempotency key (SEC-018), and the texting, voice and Verify traits with
//! their one HTTP client each (SEC-032); the payments, AI (stand-in only,
//! AI-009), email (with suppression removal, BIZ-056), letters, license-source
//! and storage adapters (with `StorageDelete` and `SmsBodyDelete`, D-1841), the sent-log listing for the replay (`SmsSentLog`, D-3155); the guarded fetch of untrusted URLs (SEC-041); and the inbound webhook
//! signature and Stripe source-address checks (SEC-016, SEC-039, SEC-049); the Stripe card
//! detach a leaving business's saved cards go through (BIZ-051, T734).

pub use crate::ai::{AiAdapter, AiEndpoint, AiEndpointConfig, AiMode, ClaudeAi, StandInAi};
pub use crate::base::{
    AdapterError, FetchError, FetchPolicy, IdempotencyKey, MAX_REDIRECTS, TWILIO_MEDIA_HOSTS,
    fetch_untrusted, is_public_address, twilio_clients,
};
pub use crate::card_detach::StripeCardDetach;
pub use crate::config::{AdapterMode, DEFAULT_POOL_SIZE, MaskedPool, PoolNumber, TwilioConfig};
pub use crate::email::{Email, EmailAdapter, ResendEmail};
pub use crate::intent_list::ListedIntent;
pub use crate::letters::{LettersAdapter, LobLetters, SentLetter};
pub use crate::license_sources::{LicenseLists, LicenseRecords, LicenseSource};
pub use crate::payments::{
    CHARGE_PAGE_MAX, CardFacts, CardRead, Charge, ChargeList, ConfirmedIntent, EvidenceState,
    IntentMetadata, ListedCharge, PaymentIntent, PaymentsAdapter, SetUpIntent, StripePayments,
    StripeRefund, ThreeDs, UnconfirmedIntent,
};
pub use crate::resend_config::ResendConfig;
pub use crate::signatures::{
    Delivery, REJECTED_STATUS, SignatureError, VerifiedWebhook, WEBHOOK_TOLERANCE_SECS,
    WebhookVendor, check_webhook_source, refuse, verify_webhook, webhook_source_list,
};
pub use crate::sms::{
    MessageBody, ReadMessage, SentText, SmsAdapter, SmsBodyDelete, SmsBodyRead, SmsMediaDelete,
    TwilioMessageReader, TwilioSms,
};
pub use crate::sms_list::{SENT_LOG_MAX_PAGES, SENT_LOG_PAGE_SIZE, SentMessage, SmsSentLog};
pub use crate::storage::{
    LocalStorage, PHOTO_PAGE_SIZE, StorageAdapter, StorageDelete, StorageList,
};
pub use crate::verify::{CodeChannel, TwilioVerify, VerifyAdapter};
pub use crate::voice::{CALL_EVENTS, CallPlan, CallState, MAX_TWIML, TwilioVoice, VoiceAdapter};
pub use crate::web_link::WebLink;
