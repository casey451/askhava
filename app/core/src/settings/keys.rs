//! The name of every `LAFTLY_*` setting, and the defaults of most optional ones.
//!
//! The parser refuses a name that is not on [`KEYS`], so each new setting starts here (D-493).
//! Requirements: SEC-001, SEC-002, FEE-046, OPS-009, OPS-039, OPS-040, WEB-028.

pub(super) const PREFIX: &str = "LAFTLY_";
pub(super) const APP_ENV: &str = "LAFTLY_APP_ENV";
pub(super) const DATABASE_URL: &str = "LAFTLY_DATABASE_URL";
pub(super) const MIGRATION_DATABASE_URL: &str = "LAFTLY_MIGRATION_DATABASE_URL";
pub(super) const DB_POOL_MAX: &str = "LAFTLY_DB_POOL_MAX";
pub(super) const LOG_LEVEL: &str = "LAFTLY_LOG_LEVEL";
pub(super) const SENTRY_DSN: &str = "LAFTLY_SENTRY_DSN";
pub(super) const STRIPE_SECRET_KEY: &str = "LAFTLY_STRIPE_SECRET_KEY";
pub(super) const ALLOW_LIST_TEST: &str = "LAFTLY_ALLOW_LIST_TEST";
pub(super) const ALLOW_LIST_LIVE: &str = "LAFTLY_ALLOW_LIST_LIVE";
pub(super) const PUBLIC_BASE_URL: &str = "LAFTLY_PUBLIC_BASE_URL";
pub(super) const REQUEST_TIMEOUT_SECS: &str = "LAFTLY_REQUEST_TIMEOUT_SECS";
pub(super) const POSTAL_ADDRESS: &str = "LAFTLY_POSTAL_ADDRESS";
pub(super) const STATIC_DIR: &str = "LAFTLY_STATIC_DIR";
pub(super) const LICENSE_BASE_URL: &str = "LAFTLY_LICENSE_BASE_URL";
pub(super) const SECURITY_EVENTS_PER_MINUTE: &str = "LAFTLY_SECURITY_EVENTS_PER_MINUTE";
pub(super) const MAIN_NUMBER: &str = "LAFTLY_MAIN_NUMBER";
pub(super) const BUSINESS_NUMBER: &str = "LAFTLY_BUSINESS_NUMBER";
pub(super) const STRIPE_PUBLISHABLE_KEY: &str = "LAFTLY_STRIPE_PUBLISHABLE_KEY";
pub(super) const LAUNCH_DATE: &str = "LAFTLY_LAUNCH_DATE";
pub(super) const SET_ASIDE: &str = "LAFTLY_SALES_TAX_SET_ASIDE_BASIS_POINTS";
pub(super) const HOME_NUMBERS_MIN_JOBS: &str = "LAFTLY_HOME_NUMBERS_MIN_JOBS";
pub(super) const SPOT_CHECK_EVERY_DAYS: &str = "LAFTLY_SPOT_CHECK_EVERY_DAYS";
pub(super) const GOLDEN_TARGET: &str = "LAFTLY_GOLDEN_TARGET_PERCENT";
pub(super) const LLC_RECORD_URL: &str = "LAFTLY_LLC_RECORD_URL";
pub(super) const CITY_LICENSE: &str = "LAFTLY_CITY_BUSINESS_LICENSE_NUMBER";
pub(super) const CITY_LICENSE_COST: &str = "LAFTLY_CITY_LICENSE_COST";
pub(super) const CITY_LICENSE_TIME: &str = "LAFTLY_CITY_LICENSE_TIME";
pub(super) const CITY_LICENSE_URL: &str = "LAFTLY_CITY_LICENSE_URL";
pub(super) const DB_VOLUME_BYTES: &str = "LAFTLY_DB_VOLUME_BYTES";
pub(super) const OWNER_PHONE: &str = "LAFTLY_OWNER_PHONE";
pub(super) const EXPORT_RECIPIENT: &str = "LAFTLY_EXPORT_RECIPIENT";
pub(super) const BACKUP_DATABASE_URL: &str = "LAFTLY_BACKUP_DATABASE_URL";
pub(super) const RESTORE_ADMIN_URL: &str = "LAFTLY_RESTORE_ADMIN_URL";
pub(super) const PILOT_PUSHED_TRADES: &str = "LAFTLY_PILOT_PUSHED_TRADES";

/// Every key the parser accepts; any other `LAFTLY_*` key stops startup (D-493).
pub(super) const KEYS: &[&str] = &[
    APP_ENV,
    DATABASE_URL,
    MIGRATION_DATABASE_URL,
    DB_POOL_MAX,
    LOG_LEVEL,
    SENTRY_DSN,
    STRIPE_SECRET_KEY,
    STRIPE_PUBLISHABLE_KEY,
    LAUNCH_DATE,
    SET_ASIDE,
    ALLOW_LIST_TEST,
    ALLOW_LIST_LIVE,
    // The app's own public origin, the base of every signed webhook URL (T241, SEC-016, D-1216).
    PUBLIC_BASE_URL,
    // The web process's whole-request time limit (T286, D-1870).
    REQUEST_TIMEOUT_SECS,
    // The business email footer's postal line, checked by `messaging` (T313, SEC-028, D-3095).
    POSTAL_ADDRESS,
    // The folder of built browser files the web process serves at `/static/` (T362, D-2633).
    STATIC_DIR,
    // The license lists' and records' base URL, optional here; the composition that builds the
    // license source requires it in `test` and `live` (T385, SEC-032, D-2954).
    LICENSE_BASE_URL,
    // The security-event rows per minute per key, raised to `portals`' alert threshold
    // (T319, SEC-048, D-2207).
    SECURITY_EVENTS_PER_MINUTE,
    // The Laftly main number, read as the safety call's callback (T330, CALL-022, D-3134).
    MAIN_NUMBER,
    // The business line's own sending number, parsed by `laftly_server`; unset means business
    // texting counts as off (T526, TXT-035, D-3881, D-3882).
    BUSINESS_NUMBER,
    // The home page's numbers threshold and the "Who runs" block's record link and city license
    // number, each optional (T102, WEB-021, WEB-028, D-3878, D-3890).
    HOME_NUMBERS_MIN_JOBS,
    LLC_RECORD_URL,
    CITY_LICENSE,
    // The business page's city-license guide: cost, time and link, each optional (T202, WEB-020,
    // D-3880).
    CITY_LICENSE_COST,
    CITY_LICENSE_TIME,
    CITY_LICENSE_URL,
    // The database volume's size in bytes for the daily volume check, optional here; `server`'s
    // `watch_checks` registration requires it in `test` and `live` (T525, OPS-052, D-4044, D-4280).
    DB_VOLUME_BYTES,
    // Casey's own phone for the owner calls, optional here; `server`'s owner-call registration
    // requires it in `test` and `live` (T484, OPS-028, OPS-035, D-3890).
    OWNER_PHONE,
    // The pilot's pushed trades for OPS-047's scorecard figures, optional (T305, D-5318).
    PILOT_PUSHED_TRADES,
    // T106 (OPS-007, OPS-049, D-3144, D-4044): parsed by `server`'s `liveness` and `healthz`: how
    // long a failed liveness check may last before the process exits, and how long due work may
    // wait before `/healthz` reports the worker down.
    "LAFTLY_LIVENESS_LIMIT_SECS",
    "LAFTLY_WORKER_DOWN_SECS",
    "LAFTLY_TWILIO_ACCOUNT_SID",
    "LAFTLY_STRIPE_ACCOUNT_ID",
    "LAFTLY_RESEND_DOMAIN",
    "LAFTLY_STORAGE_BUCKET",
    // Parsed by `laftly_adapters::api::TwilioConfig` (T016, D-703).
    "LAFTLY_ADAPTER_MODE_TWILIO",
    "LAFTLY_TWILIO_BASE_URL",
    "LAFTLY_TWILIO_VERIFY_BASE_URL",
    "LAFTLY_TWILIO_AUTH_TOKEN",
    "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
    "LAFTLY_MASKED_POOL_SIZE",
    "LAFTLY_MASKED_NUMBERS",
    // Parsed by `laftly_adapters::api::ResendConfig` (T469, SEC-001, SEC-002, SEC-032, D-3750).
    "LAFTLY_ADAPTER_MODE_RESEND",
    "LAFTLY_RESEND_BASE_URL",
    "LAFTLY_RESEND_API_KEY",
    // The email provider's daily and monthly limits and the bulk-hold share, parsed by
    // `laftly_server::email_provider` (T469, SEC-025, OPS-038, D-3750, D-3890).
    "LAFTLY_EMAIL_DAILY_LIMIT",
    "LAFTLY_EMAIL_MONTHLY_LIMIT",
    "LAFTLY_EMAIL_BULK_HOLD_PERCENT",
    // OPS-009's spot-check cadence in days (default 30), read by the serving route (T304) for
    // T476's owner health page (D-4280, D-4625).
    SPOT_CHECK_EVERY_DAYS,
    // OPS-040's golden-set target in whole percent (1 to 100, default 90), read by the serving
    // route for T434's intake accuracy report (D-395, D-3890).
    GOLDEN_TARGET,
    // OPS-035's alert address, read as a `SecretString` by `laftly_server`'s alert email sender
    // and never logged (T204, D-3882, D-4044).
    "LAFTLY_ALERT_EMAIL",
    // OPS-041's owner-inbox address for the not-covered email (and T524's weekly digest), read
    // as a `SecretString` by `laftly_server` and never logged (T490, D-3882).
    "LAFTLY_OWNER_INBOX_EMAIL",
    // The homeowner line's one configured number, parsed by `laftly_server` for `messaging`'s
    // outbox sender (T356, TXT-022, D-2628).
    "LAFTLY_HOMEOWNER_NUMBER",
    // Parsed by `rate_limit::ClientIpPolicy::from_pairs` (T013, SEC-040).
    "LAFTLY_CLIENT_IP_HEADER",
    "LAFTLY_PROXIED_HOSTS",
    // Parsed by `laftly_server::offdb_stream::OffDbStream::from_settings` (T017, D-734).
    "LAFTLY_STORAGE_BASE_URL",
    "LAFTLY_ID_SECRET",
    // Parsed by `test_control::TestControl::from_settings`, only under `test-control` (T020, SEC-035).
    "LAFTLY_TEST_CONTROL_SECRET",
    "LAFTLY_TEST_CONTROL_CLOCK_FILE",
    // Parsed by `laftly_server::release_sink::stripe_webhook` (T254, SEC-039, SEC-049, D-1480).
    "LAFTLY_STRIPE_WEBHOOK_SECRET",
    "LAFTLY_ADAPTER_MODE_STRIPE",
    "LAFTLY_STRIPE_BASE_URL",
    // Parsed by `laftly_ai::api::AiConfig::from_pairs` (T024, AI-021, AI-023, AI-024).
    "LAFTLY_ADAPTER_MODE_AI",
    "LAFTLY_AI_BASE_URL",
    "LAFTLY_AI_API_KEY",
    "LAFTLY_AI_MODEL",
    "LAFTLY_AI_TIMEOUT_SECONDS",
    "LAFTLY_AI_DAILY_CAP",
    // Parsed by `laftly_ai::api::Budgets` through `AiConfig::from_pairs` (T236, AI-028, D-1154).
    "LAFTLY_AI_READINGS_PER_MESSAGE",
    "LAFTLY_AI_REWORDS_PER_QUESTION",
    "LAFTLY_AI_REWORDS",
    "LAFTLY_AI_FOLLOW_UPS",
    "LAFTLY_AI_CARD_EDITS",
    "LAFTLY_AI_CONCEPT_PROMPTS",
    "LAFTLY_AI_PHOTO_CALLS",
    "LAFTLY_AI_PHOTOS",
    "LAFTLY_AI_DAY_CALLS",
    "LAFTLY_AI_JOB_CALLS",
    "LAFTLY_AI_QUOTE_READS",
    "LAFTLY_AI_TEXT_CHARS",
    // Parsed by `laftly_picks::api::ConfirmSettings::from_pairs` (T063, PICK-019, D-1503).
    "LAFTLY_PICK_CONFIRM_WINDOW_MINUTES",
    // Parsed by `laftly_calls::api::PinWait::from_pairs` (T080, CALL-013).
    "LAFTLY_PIN_WAIT_SECONDS",
    // Parsed by `laftly_businesses::api::SignupSettings::from_pairs` (T193, BIZ-026, BIZ-027).
    "LAFTLY_BIZ_REVIEW_TARGET_DAYS",
    "LAFTLY_BIZ_LIST_DELAY_DAYS",
    // Parsed by `laftly_businesses::api::resume_batch` (T690, BIZ-026, D-4361).
    "LAFTLY_BIZ_RESUME_BATCH",
    // Parsed by `laftly_licensing::api::DailyListSettings::from_pairs` (T371, LIC-039, D-2704).
    "LAFTLY_LICENSE_LIST_HOUR",
    "LAFTLY_LICENSE_LIST_RETRY_MINUTES",
    "LAFTLY_LICENSE_LOOKUP_BATCH",
    // Read by `server bootstrap-owner` alone, from the host variable, never stored (T303, SEC-044,
    // D-1918, D-3962).
    "LAFTLY_OWNER_BOOTSTRAP_TOKEN",
    // OPS-039's go and stop lines and D-458's paid-introduction ladder, each optional with its
    // `docs/PREBUILD.md` default in `SCORECARD_DEFAULTS` (T621, D-4280, D-4448).
    "LAFTLY_SCORECARD_QUOTED_24H_GO",
    "LAFTLY_SCORECARD_QUOTED_24H_STOP",
    "LAFTLY_SCORECARD_TWO_QUOTES_24H_GO",
    "LAFTLY_SCORECARD_TWO_QUOTES_24H_STOP",
    "LAFTLY_SCORECARD_P75_FIRST_QUOTE_HOURS_GO",
    "LAFTLY_SCORECARD_P75_FIRST_QUOTE_HOURS_STOP",
    "LAFTLY_SCORECARD_MEDIAN_FIRST_QUOTE_HOURS_GO",
    "LAFTLY_SCORECARD_MEDIAN_FIRST_QUOTE_HOURS_STOP",
    "LAFTLY_SCORECARD_PICKS_PER_QUOTED_GO",
    "LAFTLY_SCORECARD_PICKS_PER_QUOTED_STOP",
    "LAFTLY_SCORECARD_PICKS_CONFIRMED_GO",
    "LAFTLY_SCORECARD_PICKS_CONFIRMED_STOP",
    "LAFTLY_SCORECARD_AVERAGE_FEE_DOLLARS_GO",
    "LAFTLY_SCORECARD_AVERAGE_FEE_DOLLARS_STOP",
    "LAFTLY_SCORECARD_FREE_SHARE_GO",
    "LAFTLY_SCORECARD_FREE_SHARE_STOP",
    "LAFTLY_SCORECARD_REQUESTS_PER_WEEK_GO",
    "LAFTLY_SCORECARD_REQUESTS_PER_WEEK_STOP",
    "LAFTLY_SCORECARD_PAID_INTROS_MONTH_GO",
    "LAFTLY_SCORECARD_PAID_INTROS_MONTH_STOP",
    "LAFTLY_SCORECARD_NET_PER_INTRO_DOLLARS_GO",
    "LAFTLY_SCORECARD_NET_PER_INTRO_DOLLARS_STOP",
    "LAFTLY_SCORECARD_INTAKE_CARD_STEP_GO",
    "LAFTLY_SCORECARD_INTAKE_CARD_STEP_STOP",
    "LAFTLY_SCORECARD_SIGNUPS_ACTIVE_15MIN_GO",
    "LAFTLY_SCORECARD_SIGNUPS_ACTIVE_15MIN_STOP",
    "LAFTLY_SCORECARD_REFUNDS_GO",
    "LAFTLY_SCORECARD_REFUNDS_STOP",
    "LAFTLY_SCORECARD_BANK_DISPUTES_GO",
    "LAFTLY_SCORECARD_BANK_DISPUTES_STOP",
    "LAFTLY_SCORECARD_PAYING_AGAIN_60D_GO",
    "LAFTLY_SCORECARD_PAYING_AGAIN_60D_STOP",
    "LAFTLY_SCORECARD_MINUTES_PER_INTRO_GO",
    "LAFTLY_SCORECARD_MINUTES_PER_INTRO_STOP",
    "LAFTLY_SCORECARD_COMPLAINTS_PER_20_GO",
    "LAFTLY_SCORECARD_COMPLAINTS_PER_20_STOP",
    "LAFTLY_SCORECARD_LADDER_PILOT",
    "LAFTLY_SCORECARD_LADDER_20K",
    "LAFTLY_SCORECARD_LADDER_50K",
    // The nightly export's offline recipient public key and the `laftly_backup` role's URL, read
    // only by the worker's export (T109, OPS-013, PRIV-024, D-4293); never a private key.
    EXPORT_RECIPIENT,
    BACKUP_DATABASE_URL,
    // The throwaway PostgreSQL service's admin URL, read only by the worker's monthly test
    // restore (T648, OPS-013, OPS-051, SEC-052, D-4293).
    RESTORE_ADMIN_URL,
    // The owner portal's monthly-review flags (OPS-027, OPS-031, OPS-034; T524, D-3880, D-3882),
    // each a whole number above 0, read through [`Settings::owner_flag_limits`].
    "LAFTLY_FLAG_CROWDED_BUSINESSES",
    "LAFTLY_FLAG_CROWDED_MEDIAN_QUOTES",
    "LAFTLY_FLAG_NO_OR_OTHER_PERCENT",
    "LAFTLY_FLAG_NO_OR_OTHER_MONTHS",
    "LAFTLY_FLAG_LAPSED_PICKS",
    "LAFTLY_FLAG_REPEAT_REQUESTS",
    "LAFTLY_FLAG_WINDOW_DAYS",
];

/// Key prefixes that only a live vendor account issues (SEC-002).
pub(super) const LIVE_MARKERS: &[&str] = &["sk_live_", "rk_live_", "pk_live_"];
/// Key prefixes that only a vendor's test mode issues (SEC-002).
pub(super) const TEST_MARKERS: &[&str] = &["sk_test_", "rk_test_", "pk_test_"];
pub(super) const DEFAULT_POOL_MAX: u32 = 10;
/// FEE-046's default sales-tax set-aside: 860 basis points, 8.6% (D-3844).
pub(super) const DEFAULT_SET_ASIDE_BASIS_POINTS: u16 = 860;
/// The default whole-request time limit in seconds (D-1870).
pub(super) const DEFAULT_REQUEST_TIMEOUT_SECS: u64 = 60;
/// WEB-028's default threshold: 50 requests with a card sent (D-468).
pub(super) const DEFAULT_HOME_NUMBERS_MIN_JOBS: u32 = 50;
/// OPS-009's default spot-check cadence in days (`LAFTLY_SPOT_CHECK_EVERY_DAYS`, D-4280, D-4625).
pub const DEFAULT_SPOT_CHECK_EVERY_DAYS: u32 = 30;
/// OPS-040's default golden-set target: 90% of rows reach the right job type with no human (D-395).
pub const DEFAULT_GOLDEN_TARGET_PERCENT: u32 = 90;
/// OPS-039's go and stop lines and D-458's ladder with their `docs/PREBUILD.md` section 7 defaults,
/// in whole percent, hours, dollars, minutes or counts as each key names; a missing key takes its
/// default (T621, D-4280, D-4448). `portals::api::ScorecardLines::from_pairs` reads them by key.
pub(super) const SCORECARD_DEFAULTS: [(&str, u32); 39] = [
    ("LAFTLY_SCORECARD_QUOTED_24H_GO", 70),
    ("LAFTLY_SCORECARD_QUOTED_24H_STOP", 50),
    ("LAFTLY_SCORECARD_TWO_QUOTES_24H_GO", 60),
    ("LAFTLY_SCORECARD_TWO_QUOTES_24H_STOP", 30),
    ("LAFTLY_SCORECARD_P75_FIRST_QUOTE_HOURS_GO", 12),
    ("LAFTLY_SCORECARD_P75_FIRST_QUOTE_HOURS_STOP", 24),
    ("LAFTLY_SCORECARD_MEDIAN_FIRST_QUOTE_HOURS_GO", 4),
    ("LAFTLY_SCORECARD_MEDIAN_FIRST_QUOTE_HOURS_STOP", 12),
    ("LAFTLY_SCORECARD_PICKS_PER_QUOTED_GO", 40),
    ("LAFTLY_SCORECARD_PICKS_PER_QUOTED_STOP", 25),
    ("LAFTLY_SCORECARD_PICKS_CONFIRMED_GO", 85),
    ("LAFTLY_SCORECARD_PICKS_CONFIRMED_STOP", 75),
    ("LAFTLY_SCORECARD_AVERAGE_FEE_DOLLARS_GO", 50),
    ("LAFTLY_SCORECARD_AVERAGE_FEE_DOLLARS_STOP", 35),
    ("LAFTLY_SCORECARD_FREE_SHARE_GO", 20),
    ("LAFTLY_SCORECARD_FREE_SHARE_STOP", 40),
    ("LAFTLY_SCORECARD_REQUESTS_PER_WEEK_GO", 15),
    ("LAFTLY_SCORECARD_REQUESTS_PER_WEEK_STOP", 6),
    ("LAFTLY_SCORECARD_PAID_INTROS_MONTH_GO", 15),
    ("LAFTLY_SCORECARD_PAID_INTROS_MONTH_STOP", 5),
    ("LAFTLY_SCORECARD_NET_PER_INTRO_DOLLARS_GO", 40),
    ("LAFTLY_SCORECARD_NET_PER_INTRO_DOLLARS_STOP", 28),
    ("LAFTLY_SCORECARD_INTAKE_CARD_STEP_GO", 80),
    ("LAFTLY_SCORECARD_INTAKE_CARD_STEP_STOP", 60),
    ("LAFTLY_SCORECARD_SIGNUPS_ACTIVE_15MIN_GO", 70),
    ("LAFTLY_SCORECARD_SIGNUPS_ACTIVE_15MIN_STOP", 40),
    ("LAFTLY_SCORECARD_REFUNDS_GO", 10),
    ("LAFTLY_SCORECARD_REFUNDS_STOP", 20),
    ("LAFTLY_SCORECARD_BANK_DISPUTES_GO", 1),
    ("LAFTLY_SCORECARD_BANK_DISPUTES_STOP", 2),
    ("LAFTLY_SCORECARD_PAYING_AGAIN_60D_GO", 50),
    ("LAFTLY_SCORECARD_PAYING_AGAIN_60D_STOP", 30),
    ("LAFTLY_SCORECARD_MINUTES_PER_INTRO_GO", 20),
    ("LAFTLY_SCORECARD_MINUTES_PER_INTRO_STOP", 45),
    ("LAFTLY_SCORECARD_COMPLAINTS_PER_20_GO", 1),
    ("LAFTLY_SCORECARD_COMPLAINTS_PER_20_STOP", 2),
    ("LAFTLY_SCORECARD_LADDER_PILOT", 15),
    ("LAFTLY_SCORECARD_LADDER_20K", 50),
    ("LAFTLY_SCORECARD_LADDER_50K", 115),
];
/// The [`SCORECARD_DEFAULTS`] measures in whole percent, so at most 100 (OPS-039, D-4448, L-2654).
pub(super) const SCORECARD_PERCENTS: [&str; 10] = [
    "QUOTED_24H",
    "TWO_QUOTES_24H",
    "PICKS_PER_QUOTED",
    "PICKS_CONFIRMED",
    "FREE_SHARE",
    "INTAKE_CARD_STEP",
    "SIGNUPS_ACTIVE_15MIN",
    "REFUNDS",
    "BANK_DISPUTES",
    "PAYING_AGAIN_60D",
];
