//! The public face of `laftly-adapters`: everything other crates may call.
//!
//! One trait and one HTTP client per vendor: texting, voice, codes, payments, AI, email, letters,
//! license lists and storage. Also here: the Twilio settings with the fixed pool of masked numbers,
//! the derived idempotency key, the guarded fetch of links that strangers supply, and the checks on
//! incoming webhooks. Nothing here decides whether a message may be sent; the calling crate has
//! already checked that.
//! Requirements: AI-009, BIZ-051, BIZ-056, CALL-017, SEC-016, SEC-018, SEC-032, SEC-039, SEC-041,
//! SEC-049.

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
