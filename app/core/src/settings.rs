//! Validated settings, parsed once at startup from `LAFTLY_*` pairs (SEC-001, SEC-002, SEC-003, SEC-036).
//!
//! The binaries pass `std::env::vars()` and tests pass a map, so no test ever
//! calls `std::env::set_var` (D-481, D-491). The parser refuses an unknown
//! `LAFTLY_*` key and ignores every other variable; no error ever echoes a
//! value, only the key name. Secrets are `SecretString`, whose `Debug` prints a
//! marker (SEC-001). The environment is `LAFTLY_APP_ENV`, which the spec calls
//! `APP_ENV` (D-688). Each later task adds its own keys to [`keys::KEYS`] and a typed
//! field below (D-493).

use std::collections::{BTreeSet, HashMap};

use secrecy::{ExposeSecret, SecretString};
use thiserror::Error;

mod keys;
mod parse;

use keys::{
    APP_ENV, BACKUP_DATABASE_URL, BUSINESS_NUMBER, CITY_LICENSE, CITY_LICENSE_COST,
    CITY_LICENSE_TIME, CITY_LICENSE_URL, DATABASE_URL, DB_POOL_MAX, DB_VOLUME_BYTES,
    DEFAULT_HOME_NUMBERS_MIN_JOBS, DEFAULT_SET_ASIDE_BASIS_POINTS, EXPORT_RECIPIENT,
    HOME_NUMBERS_MIN_JOBS, LAUNCH_DATE, LICENSE_BASE_URL, LLC_RECORD_URL, LOG_LEVEL, MAIN_NUMBER,
    MIGRATION_DATABASE_URL, OWNER_PHONE, PILOT_PUSHED_TRADES, POSTAL_ADDRESS, PUBLIC_BASE_URL,
    REQUEST_TIMEOUT_SECS, RESTORE_ADMIN_URL, SCORECARD_DEFAULTS, SECURITY_EVENTS_PER_MINUTE,
    SENTRY_DSN, SET_ASIDE, STATIC_DIR, STRIPE_PUBLISHABLE_KEY, STRIPE_SECRET_KEY,
};
pub use keys::{DEFAULT_GOLDEN_TARGET_PERCENT, DEFAULT_SPOT_CHECK_EVERY_DAYS};
pub use parse::{MAX_SPOT_CHECK_EVERY_DAYS, check_base_url, is_local_base_url};
use parse::{
    above_zero, check_accounts, check_key_markers, code_names, collect, e164, export_keys,
    launch_date, license_base_url, log_level, main_number, owner_flags, owner_reports, per_minute,
    pool_max, public_base_url, publishable_key, request_timeout_secs, required, scorecard,
    set_aside, volume_bytes,
};

/// Why startup refused the settings. Each variant names a key, never its value (SEC-001).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SettingsError {
    /// A required key is absent or empty.
    #[error("missing required setting {0}")]
    Missing(&'static str),
    /// A key's value does not parse.
    #[error("setting {0} has an invalid value")]
    Invalid(&'static str),
    /// A `LAFTLY_*` key no field reads (a typo, or a key from a removed feature).
    #[error("unknown setting {0}")]
    Unknown(String),
    /// A live vendor key outside the live environment (SEC-002).
    #[error("setting {0} holds a live key outside the live environment")]
    LiveKeyOutsideLive(&'static str),
    /// A test vendor key in the live environment (SEC-002).
    #[error("setting {0} holds a test key in the live environment")]
    TestKeyInLive(&'static str),
    /// A vendor account identifier on the other environment's allow-list (SEC-036).
    #[error("setting {0} names an account from another environment's allow-list")]
    ForeignAccount(&'static str),
    /// A vendor account identifier missing from this environment's allow-list (SEC-036).
    #[error("setting {0} names an account missing from this environment's allow-list")]
    NotAllowed(&'static str),
    /// A stand-in or local base URL in the live environment (SEC-032).
    #[error("setting {0} points at a stand-in in the live environment")]
    StandInInLive(&'static str),
}

/// Where the app runs (`BUILD_BRIEF.md:514`; SEC-003): build session, CI, the
/// Railway test project, or the Railway live project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// A build session on fake data and stand-ins.
    Dev,
    /// GitHub Actions on fake data and stand-ins.
    Ci,
    /// The Railway test project with test keys.
    Test,
    /// The Railway live project with live keys.
    Live,
}

impl Environment {
    fn parse(raw: &str) -> Result<Self, SettingsError> {
        match raw {
            "dev" => Ok(Self::Dev),
            "ci" => Ok(Self::Ci),
            "test" => Ok(Self::Test),
            "live" => Ok(Self::Live),
            _ => Err(SettingsError::Invalid(APP_ENV)),
        }
    }

    /// The lower-case name, as written in `LAFTLY_APP_ENV` and sent to Sentry.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Ci => "ci",
            Self::Test => "test",
            Self::Live => "live",
        }
    }
}

/// A vendor whose account identifier is checked against the allow-lists (SEC-036).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Vendor {
    /// Twilio, by Account SID.
    Twilio,
    /// Stripe, by account ID.
    Stripe,
    /// Resend, by sending domain.
    Resend,
    /// Object storage, by bucket name.
    Storage,
}

impl Vendor {
    const ALL: [Self; 4] = [Self::Twilio, Self::Stripe, Self::Resend, Self::Storage];

    fn key(self) -> &'static str {
        match self {
            Self::Twilio => "LAFTLY_TWILIO_ACCOUNT_SID",
            Self::Stripe => "LAFTLY_STRIPE_ACCOUNT_ID",
            Self::Resend => "LAFTLY_RESEND_DOMAIN",
            Self::Storage => "LAFTLY_STORAGE_BUCKET",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Twilio => "twilio",
            Self::Stripe => "stripe",
            Self::Resend => "resend",
            Self::Storage => "bucket",
        }
    }
}

/// One environment's account identifiers, from a list such as
/// `twilio:AC1,stripe:acct_1,resend:mail.example.com,bucket:laftly-test` (SEC-036).
/// Entries are held, and looked up, in [`normalise_id`] form, so a stray space
/// or a case change cannot carry an identifier past the other list.
#[derive(Debug, Default)]
struct AllowList(BTreeSet<(Vendor, String)>);

impl AllowList {
    fn parse(key: &'static str, raw: &str) -> Result<Self, SettingsError> {
        let mut entries = BTreeSet::new();
        for item in raw
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
            let (tag, id) = item.split_once(':').ok_or(SettingsError::Invalid(key))?;
            let vendor = Vendor::ALL
                .into_iter()
                .find(|vendor| vendor.tag() == tag.trim())
                .ok_or(SettingsError::Invalid(key))?;
            entries.insert((vendor, normalise_id(id)));
        }
        Ok(Self(entries))
    }

    fn contains(&self, vendor: Vendor, id: &str) -> bool {
        self.0.contains(&(vendor, normalise_id(id)))
    }
}

/// The comparison form of an account identifier (SEC-036): trimmed and
/// lower-cased. Domains and bucket names are case-insensitive; folding Twilio
/// and Stripe IDs too errs toward refusing, never toward letting one through.
fn normalise_id(id: &str) -> String {
    id.trim().to_lowercase()
}

/// The app's configuration, built only by [`Settings::from_pairs`], so every
/// value in it passed the startup checks (SEC-002, SEC-036).
#[derive(Debug)]
pub struct Settings {
    environment: Environment,
    database_url: SecretString,
    migration_database_url: Option<SecretString>,
    restore_admin_url: Option<SecretString>,
    db_pool_max: u32,
    log_level: tracing::Level,
    sentry_dsn: Option<SecretString>,
    stripe_secret_key: Option<SecretString>,
    accounts: HashMap<Vendor, String>,
    public_base_url: Option<String>,
    request_timeout_secs: u64,
    postal_address: Option<String>,
    static_dir: Option<String>,
    license_base_url: Option<String>,
    security_events_per_minute: Option<u32>,
    main_number: Option<String>,
    business_number: Option<String>,
    stripe_publishable_key: Option<String>,
    launch_date: Option<jiff::Timestamp>,
    set_aside_basis_points: u16,
    home_numbers_min_jobs: u32,
    /// OPS-009's spot-check cadence in days and OPS-040's golden-set target in percent.
    owner_reports: (u32, u32),
    llc_record_url: Option<String>,
    city_license: Option<String>,
    city_guide: [Option<String>; 3],
    scorecard: [u32; SCORECARD_DEFAULTS.len()],
    db_volume_bytes: Option<u64>,
    pilot_pushed: Vec<String>,
    owner_phone: Option<SecretString>,
    /// The export recipient and the backup role's URL (T109).
    export: (Option<String>, Option<SecretString>),
    owner_flags: OwnerFlagLimits,
}

/// The owner portal's monthly-review flag numbers (OPS-027, OPS-031, OPS-034; D-284, D-464,
/// D-251; T524); a flag changes nothing. Each `LAFTLY_FLAG_*` key's default is its field's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerFlagLimits {
    /// OPS-027: the active businesses a crowded trade has at least (5).
    pub crowded_businesses: u32,
    /// OPS-027: the median quotes per job a crowded trade reaches in a month (4).
    pub crowded_median_quotes: u32,
    /// OPS-031: the share of connected jobs ending NO or OTHER at day 3 a trade passes (30%).
    pub no_or_other_percent: u32,
    /// OPS-031: the consecutive calendar months it passes that share in (2).
    pub no_or_other_months: u32,
    /// OPS-034: the lapsed picks a flagged business has at least in the window (3).
    pub lapsed_picks: u32,
    /// OPS-034: the requests with no pick a flagged homeowner made at least in the window (3).
    pub repeat_requests: u32,
    /// OPS-034: the window in days (30).
    pub window_days: u32,
}

impl Default for OwnerFlagLimits {
    fn default() -> Self {
        Self {
            crowded_businesses: 5,
            crowded_median_quotes: 4,
            no_or_other_percent: 30,
            no_or_other_months: 2,
            lapsed_picks: 3,
            repeat_requests: 3,
            window_days: 30,
        }
    }
}

impl Settings {
    /// Parses and checks the settings (SEC-001, SEC-002, SEC-003, SEC-036).
    ///
    /// # Errors
    ///
    /// Refuses an unknown `LAFTLY_*` key, a missing or invalid value, a live
    /// key outside live or a test key in live, and a vendor account identifier
    /// off this environment's allow-list or on the other's.
    pub fn from_pairs<I>(pairs: I) -> Result<Self, SettingsError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let mut raw = collect(pairs)?;
        let environment = Environment::parse(&required(&mut raw, APP_ENV)?)?;
        check_key_markers(environment, &raw)?;
        let stripe_secret_key = raw.remove(STRIPE_SECRET_KEY);
        if environment == Environment::Live
            && let Some(key) = &stripe_secret_key
            && !(key.starts_with("sk_live_") || key.starts_with("rk_live_"))
        {
            return Err(SettingsError::TestKeyInLive(STRIPE_SECRET_KEY));
        }
        let accounts = check_accounts(environment, &mut raw)?;
        let public_base_url = public_base_url(environment, raw.remove(PUBLIC_BASE_URL))?;
        Ok(Self {
            environment,
            database_url: required(&mut raw, DATABASE_URL)?.into(),
            migration_database_url: raw.remove(MIGRATION_DATABASE_URL).map(SecretString::from),
            restore_admin_url: raw.remove(RESTORE_ADMIN_URL).map(SecretString::from),
            db_pool_max: pool_max(raw.remove(DB_POOL_MAX))?,
            log_level: log_level(raw.remove(LOG_LEVEL))?,
            sentry_dsn: raw.remove(SENTRY_DSN).map(SecretString::from),
            stripe_secret_key: stripe_secret_key.map(SecretString::from),
            accounts,
            public_base_url,
            request_timeout_secs: request_timeout_secs(raw.remove(REQUEST_TIMEOUT_SECS))?,
            postal_address: raw.remove(POSTAL_ADDRESS).map(|p| p.trim().to_owned()),
            static_dir: raw.remove(STATIC_DIR).map(|d| d.trim().to_owned()),
            license_base_url: license_base_url(environment, raw.remove(LICENSE_BASE_URL))?,
            security_events_per_minute: per_minute(raw.remove(SECURITY_EVENTS_PER_MINUTE))?,
            main_number: main_number(raw.remove(MAIN_NUMBER))?,
            business_number: e164(raw.remove(BUSINESS_NUMBER), BUSINESS_NUMBER)?,
            stripe_publishable_key: publishable_key(raw.remove(STRIPE_PUBLISHABLE_KEY))?,
            launch_date: launch_date(raw.remove(LAUNCH_DATE))?,
            set_aside_basis_points: set_aside(raw.remove(SET_ASIDE))?,
            home_numbers_min_jobs: above_zero(
                &mut raw,
                HOME_NUMBERS_MIN_JOBS,
                DEFAULT_HOME_NUMBERS_MIN_JOBS,
            )?,
            owner_reports: owner_reports(&mut raw)?,
            llc_record_url: raw.remove(LLC_RECORD_URL).map(|u| u.trim().to_owned()),
            city_license: raw.remove(CITY_LICENSE).map(|n| n.trim().to_owned()),
            city_guide: [CITY_LICENSE_COST, CITY_LICENSE_TIME, CITY_LICENSE_URL]
                .map(|key| raw.remove(key).map(|v| v.trim().to_owned())),
            scorecard: scorecard(&mut raw)?,
            db_volume_bytes: volume_bytes(raw.remove(DB_VOLUME_BYTES))?,
            pilot_pushed: code_names(raw.remove(PILOT_PUSHED_TRADES)),
            owner_phone: e164(raw.remove(OWNER_PHONE), OWNER_PHONE)?.map(SecretString::from),
            export: export_keys(&mut raw)?,
            owner_flags: owner_flags(&mut raw)?,
        })
    }

    /// Which environment this process runs in (SEC-003).
    #[must_use]
    pub fn environment(&self) -> Environment {
        self.environment
    }

    /// The app role's database URL (`LAFTLY_DATABASE_URL`), a secret.
    #[must_use]
    pub fn database_url(&self) -> &SecretString {
        &self.database_url
    }

    /// The migration role's database URL (`LAFTLY_MIGRATION_DATABASE_URL`), a secret set only
    /// on the `migrate` service and read only by `server migrate` (D-092, SEC-052).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Missing`] when the key is absent.
    pub fn migration_database_url(&self) -> Result<&SecretString, SettingsError> {
        self.migration_database_url
            .as_ref()
            .ok_or(SettingsError::Missing(MIGRATION_DATABASE_URL))
    }

    /// The pool's `max_connections` per process (`LAFTLY_DB_POOL_MAX`, 1 to 100, default 10).
    #[must_use]
    pub fn db_pool_max(&self) -> u32 {
        self.db_pool_max
    }

    /// The lowest log level written (`LAFTLY_LOG_LEVEL`, default `info`).
    #[must_use]
    pub fn log_level(&self) -> tracing::Level {
        self.log_level
    }

    /// The Sentry DSN (`LAFTLY_SENTRY_DSN`); Sentry is off without one (PRIV-017).
    #[must_use]
    pub fn sentry_dsn(&self) -> Option<&SecretString> {
        self.sentry_dsn.as_ref()
    }

    /// The Stripe secret key, already matched to the environment (SEC-002).
    #[must_use]
    pub fn stripe_secret_key(&self) -> Option<&SecretString> {
        self.stripe_secret_key.as_ref()
    }

    /// A vendor's account identifier, already checked against the allow-lists (SEC-036).
    #[must_use]
    pub fn account(&self, vendor: Vendor) -> Option<&str> {
        self.accounts.get(&vendor).map(String::as_str)
    }

    /// The app's public origin (`LAFTLY_PUBLIC_BASE_URL`), without a trailing slash: Twilio
    /// signs the full URL it posted to, so each webhook's URL is this plus the route path and
    /// query (SEC-016, D-1216). `None` while unset; never hard-coded.
    #[must_use]
    pub fn public_base_url(&self) -> Option<&str> {
        self.public_base_url.as_deref()
    }

    /// The security-event rows stored per minute per (kind, client address, route) and per
    /// (kind, route) (`LAFTLY_SECURITY_EVENTS_PER_MINUTE`, a whole number above 0; unset is
    /// `None`). `portals::api::configure_security_events` raises a value below its alert
    /// threshold to it (T319, SEC-048, D-2207).
    #[must_use]
    pub fn security_events_per_minute(&self) -> Option<u32> {
        self.security_events_per_minute
    }

    /// The web process's whole-request time limit in seconds (`LAFTLY_REQUEST_TIMEOUT_SECS`, a
    /// whole number from 10 to 300, default 60), longer than a handler's longest chain of bounded
    /// vendor calls (T286, D-1870, FEE-037).
    #[must_use]
    pub fn request_timeout_secs(&self) -> u64 {
        self.request_timeout_secs
    }

    /// The email footer's postal line (`LAFTLY_POSTAL_ADDRESS`, trimmed): a P.O. box or private
    /// mailbox, checked by `messaging::api::PostalAddress` where a sender is built (SEC-028,
    /// D-3095).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Missing`] when the key is absent or blank.
    pub fn postal_address(&self) -> Result<&str, SettingsError> {
        self.postal_address
            .as_deref()
            .ok_or(SettingsError::Missing(POSTAL_ADDRESS))
    }

    /// The folder of built browser files, one `<crate>/` folder each (`LAFTLY_STATIC_DIR`,
    /// trimmed), that `server` serves at `/static/<crate>/`; `None` while unset, when `server`
    /// picks the image's folder in test and live and the repository's `app/<crate>/static/` in
    /// dev and CI (PICK-009, A11Y-033, T362, D-2633).
    #[must_use]
    pub fn static_dir(&self) -> Option<&str> {
        self.static_dir.as_deref()
    }

    /// The license lists' and records' base URL (`LAFTLY_LICENSE_BASE_URL`, checked by
    /// [`check_base_url`]): `file://` fixtures or the public lists (SEC-032, D-2954). Optional
    /// here; the composition that builds the license source requires it in `test` and `live`, and
    /// in `ci` and `dev` its absence makes every sign-up record read unreadable.
    #[must_use]
    pub fn license_base_url(&self) -> Option<&str> {
        self.license_base_url.as_deref()
    }

    /// The Laftly main number (`LAFTLY_MAIN_NUMBER`, E.164, trimmed), which the safety voice call
    /// reads as its callback number and must not call from (CALL-022, D-3134); `None` while unset.
    #[must_use]
    pub fn main_number(&self) -> Option<&str> {
        self.main_number.as_deref()
    }

    /// The business line's own sending number (`LAFTLY_BUSINESS_NUMBER`, E.164, trimmed), the
    /// only number business texts go from (TXT-035, D-3881); `None` while unset, and then business
    /// texting counts as off whatever the stored switch says.
    #[must_use]
    pub fn business_number(&self) -> Option<&str> {
        self.business_number.as_deref()
    }

    /// Casey's own phone (`LAFTLY_OWNER_PHONE`, E.164, trimmed, a secret never logged), which the
    /// owner calls dial (OPS-028, OPS-035, D-3890); `None` while unset.
    #[must_use]
    pub fn owner_phone(&self) -> Option<&SecretString> {
        self.owner_phone.as_ref()
    }

    /// The nightly export's recipient public key (`LAFTLY_EXPORT_RECIPIENT`, an X25519 `age1...`
    /// recipient, trimmed); its private half never sits on the host (PRIV-024, D-4707).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Missing`] when the key is absent.
    pub fn export_recipient(&self) -> Result<&str, SettingsError> {
        self.export
            .0
            .as_deref()
            .ok_or(SettingsError::Missing(EXPORT_RECIPIENT))
    }

    /// The `laftly_backup` role's database URL (`LAFTLY_BACKUP_DATABASE_URL`), a secret set on
    /// the `worker` service only and read only by the nightly export (OPS-051, SEC-052, D-4293).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Missing`] when the key is absent.
    pub fn backup_database_url(&self) -> Result<&SecretString, SettingsError> {
        self.export
            .1
            .as_ref()
            .ok_or(SettingsError::Missing(BACKUP_DATABASE_URL))
    }

    /// The throwaway PostgreSQL service's admin URL (`LAFTLY_RESTORE_ADMIN_URL`), a secret set on
    /// the `worker` service only and read only by the monthly test restore; never the live
    /// database (OPS-013, OPS-051, SEC-052, D-4293).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Missing`] when the key is absent.
    pub fn restore_admin_url(&self) -> Result<&SecretString, SettingsError> {
        self.restore_admin_url
            .as_ref()
            .ok_or(SettingsError::Missing(RESTORE_ADMIN_URL))
    }

    /// Stripe's publishable key (`LAFTLY_STRIPE_PUBLISHABLE_KEY`, trimmed, `pk_test_` or
    /// `pk_live_`), public by design: the Confirm page hands it to the browser's card form. The
    /// marker check refuses a `pk_test_` key in live and a `pk_live_` key outside it (SEC-002).
    /// Optional here; the composition that builds the Confirm page's card form requires it in
    /// test and live (FEE-014, D-3813).
    #[must_use]
    pub fn stripe_publishable_key(&self) -> Option<&str> {
        self.stripe_publishable_key.as_deref()
    }

    /// The Gate C launch instant (`LAFTLY_LAUNCH_DATE`, RFC 3339) the free first win's 90-day
    /// join window counts from (FEE-012, D-019). Optional here; the composition that builds the
    /// Confirm page requires it in test and live (D-3813).
    #[must_use]
    pub fn launch_date(&self) -> Option<jiff::Timestamp> {
        self.launch_date
    }

    /// FEE-046's sales-tax set-aside in basis points (`LAFTLY_SALES_TAX_SET_ASIDE_BASIS_POINTS`,
    /// 0 to 10,000, default 860, that is 8.6%), the rate OPS-039's net per paid introduction
    /// subtracts (D-3844).
    #[must_use]
    pub fn sales_tax_set_aside_basis_points(&self) -> u16 {
        self.set_aside_basis_points
    }

    /// WEB-028's threshold (`LAFTLY_HOME_NUMBERS_MIN_JOBS`, a whole number above 0, default 50):
    /// the home page shows its numbers only once this many requests have had a card sent (D-468).
    #[must_use]
    pub fn home_numbers_min_jobs(&self) -> u32 {
        self.home_numbers_min_jobs
    }

    /// OPS-027, OPS-031, OPS-034: the owner flags' numbers (`LAFTLY_FLAG_*`, T524).
    #[must_use]
    pub fn owner_flag_limits(&self) -> OwnerFlagLimits {
        self.owner_flags
    }

    /// OPS-009's spot-check cadence (`LAFTLY_SPOT_CHECK_EVERY_DAYS`), 1 through
    /// [`MAX_SPOT_CHECK_EVERY_DAYS`], default [`DEFAULT_SPOT_CHECK_EVERY_DAYS`] (D-4625).
    #[must_use]
    pub fn spot_check_every_days(&self) -> u32 {
        self.owner_reports.0
    }

    /// OPS-040's golden-set target (`LAFTLY_GOLDEN_TARGET_PERCENT`, a whole percent from 1 to 100,
    /// default [`DEFAULT_GOLDEN_TARGET_PERCENT`]) for the intake accuracy report (T434, D-3890).
    #[must_use]
    pub fn golden_target_percent(&self) -> u32 {
        self.owner_reports.1
    }

    /// OPS-039's go and stop lines and D-458's ladder as `(key, value)` pairs, every
    /// `LAFTLY_SCORECARD_*` key once, its `docs/PREBUILD.md` default when unset (T621, D-4448).
    pub fn scorecard_lines(&self) -> impl Iterator<Item = (&'static str, u32)> + '_ {
        SCORECARD_DEFAULTS
            .iter()
            .zip(self.scorecard)
            .map(|((key, _), value)| (*key, value))
    }

    /// OPS-039's defaults for a caller with no `Settings` (T305, D-3890): every go and stop line
    /// and ladder rung as [`Self::scorecard_lines`] gives them when no key is set.
    pub fn default_scorecard_lines() -> impl Iterator<Item = (&'static str, u32)> {
        SCORECARD_DEFAULTS.iter().copied()
    }

    /// FEE-046's default set-aside in basis points (860), for a caller with no `Settings` (T305).
    pub const DEFAULT_SET_ASIDE_BASIS_POINTS: u16 = DEFAULT_SET_ASIDE_BASIS_POINTS;

    /// OPS-047's pushed trades (`LAFTLY_PILOT_PUSHED_TRADES`, comma-separated category code
    /// names, each trimmed, empty ones dropped; default none), outside the `LAFTLY_SCORECARD_*`
    /// family (T305, D-5318, D-5319).
    #[must_use]
    pub fn pilot_pushed_trades(&self) -> &[String] {
        &self.pilot_pushed
    }

    /// WEB-021, WEB-022: the link to the LLC's public record on the Arizona Corporation Commission
    /// site (`LAFTLY_LLC_RECORD_URL`, trimmed); `None` while unset, and the "Who runs" block
    /// leaves it out (D-3890).
    #[must_use]
    pub fn llc_record_url(&self) -> Option<&str> {
        self.llc_record_url.as_deref()
    }

    /// WEB-021, WEB-022: the Lake Havasu City business license number
    /// (`LAFTLY_CITY_BUSINESS_LICENSE_NUMBER`, trimmed); `None` while unset, and the "Who runs"
    /// block leaves it out (D-3890).
    #[must_use]
    pub fn city_business_license_number(&self) -> Option<&str> {
        self.city_license.as_deref()
    }

    /// WEB-020, D-3880: the city business-license guide's cost, time and link, in that order
    /// (`LAFTLY_CITY_LICENSE_COST`, `LAFTLY_CITY_LICENSE_TIME`, `LAFTLY_CITY_LICENSE_URL`,
    /// trimmed); each `None` while unset, and the business page leaves that part out.
    #[must_use]
    pub fn city_license_guide(&self) -> [Option<&str>; 3] {
        self.city_guide.each_ref().map(Option::as_deref)
    }

    /// OPS-052, D-4280: the database volume's size in bytes (`LAFTLY_DB_VOLUME_BYTES`, a whole
    /// number above 0); `None` while unset. Never required here: `server`'s `watch_checks`
    /// registration refuses a missing one in test and live (T525).
    #[must_use]
    pub fn db_volume_bytes(&self) -> Option<u64> {
        self.db_volume_bytes
    }
}

/// Reads a secret for the one place that needs its value (SEC-001).
pub(crate) fn expose(secret: &SecretString) -> &str {
    secret.expose_secret()
}
