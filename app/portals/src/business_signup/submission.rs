//! Checks the submitted channels and saves the team and review links.
//! Requirements: BIZ-001, BIZ-030, BIZ-036, BIZ-040, BIZ-052, CALL-012, CON-019, SEC-037, SEC-042, TXT-035, WEB-024.

use super::*;

/// CON-019, BIZ-036, TXT-035: the channels the sign-up's consent box covers: email, plus texts
/// when the business chose them while business texting is on.
#[must_use]
pub fn signup_channels(text_chosen: bool, texting_on: bool) -> Vec<ConsentChannel> {
    let mut channels = vec![ConsentChannel::Email];
    if text_chosen && texting_on {
        channels.push(ConsentChannel::Text);
    }
    channels
}

/// CON-019, A11Y-030: the error by the box when the posted choice is not covered by the
/// wording she saw (or its seal failed); the box comes back unticked with the right wording.
pub const CONSENT_AGAIN: &str = "You changed how you get job requests, so the agreement below changed too. Read it, then tick \
the box to agree.";

/// The channels as the form's `consent_channels` field carries them, in a fixed order.
pub(super) fn channels_value(channels: &[ConsentChannel]) -> String {
    let named = [
        (ConsentChannel::Email, "email"),
        (ConsentChannel::Text, "text"),
    ];
    let kept = named.iter().filter(|(c, _)| channels.contains(c));
    kept.map(|(_, n)| *n).collect::<Vec<_>>().join(",")
}

/// The channels a posted `consent_channels` value names; anything else is `None`.
fn channels_from(value: &str) -> Option<Vec<ConsentChannel>> {
    let (e, t) = (ConsentChannel::Email, ConsentChannel::Text);
    [vec![e], vec![t], vec![e, t]]
        .into_iter()
        .find(|c| channels_value(c) == value)
}

/// CON-019, SEC-037: the seal over the shown channels, the wording `version` and the
/// page's CSRF token: `link_token` keyed by `ID_SECRET`, its record and salt the two halves of the
/// SHA256 of the length-prefixed fields.
pub(crate) fn seal_for(
    secret: &IdSecret,
    channels: &[ConsentChannel],
    version: &str,
    csrf: &str,
) -> Option<LinkToken> {
    let named = channels_value(channels);
    let mut hash = Sha256::new();
    for field in ["signup-consent", named.as_str(), version, csrf] {
        hash.update((field.len() as u64).to_be_bytes());
        hash.update(field.as_bytes());
    }
    let digest: [u8; 32] = hash.finalize().into();
    let (record, salt) = digest.split_at(16);
    let record = Uuid::from_bytes(record.try_into().ok()?);
    let salt = LinkSalt::from_bytes(salt).ok()?;
    Some(link_token(secret, LinkKind::Action, record, &salt))
}

/// CON-019: the posted channels, only when the posted seal is theirs for this CSRF token
/// and [`CONSENT_VERSION`], compared in constant time.
fn verify_seal(
    (secret, csrf): (&IdSecret, &str),
    channels: Option<&str>,
    seal: Option<&str>,
) -> Option<Vec<ConsentChannel>> {
    let channels = channels_from(channels?)?;
    let want = seal_for(secret, &channels, CONSENT_VERSION, csrf)?;
    let same: bool = want.as_str().as_bytes().ct_eq(seal?.as_bytes()).into();
    same.then_some(channels)
}

/// BIZ-036, CON-019, TXT-035: the form's channel, shown-wording and phone fields as
/// posted. Its `Debug` never shows the phone.
#[derive(Debug)]
pub struct ChannelPost {
    /// The notice choice; email whenever business texting is off (TXT-035).
    pub choice: NoticeChoice,
    /// The typed text phone, only while texts are chosen and texting is on. Never log it.
    pub text_phone: Option<SecretString>,
    /// The channels the shown wording named, only when their seal verified.
    pub shown: Option<Vec<ConsentChannel>>,
    pub(super) texting_on: bool,
}

impl ChannelPost {
    /// BIZ-036, CON-019, TXT-035: reads `notice_channel`, `text_phone`, `consent_channels` and
    /// `consent_seal`; the caller passes `ID_SECRET` and the page's CSRF token.
    #[must_use]
    pub fn parse(pairs: &[(String, String)], texting_on: bool, seal: (&IdSecret, &str)) -> Self {
        let field = |name: &str| {
            pairs
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_str())
        };
        let posted = field("notice_channel").and_then(NoticeChoice::from_value);
        let choice = posted.filter(|_| texting_on).unwrap_or_default();
        let phone = field("text_phone").map(str::trim);
        let phone = phone.filter(|p| choice.texts() && !p.is_empty());
        Self {
            choice,
            text_phone: phone.map(|p| SecretString::from(p.to_owned())),
            shown: verify_seal(seal, field("consent_channels"), field("consent_seal")),
            texting_on,
        }
    }

    /// BIZ-036, TXT-035: texts were chosen while business texting is on.
    #[must_use]
    pub const fn text_chosen(&self) -> bool {
        self.texting_on && self.choice.texts()
    }

    /// CON-019: the channels to store, only when the verified shown channels cover the choice;
    /// `None` stores nothing and shows `FormAgain` with [`Self::entered`].
    #[must_use]
    pub fn consent_channels(&self) -> Option<Vec<ConsentChannel>> {
        let chosen = signup_channels(self.text_chosen(), self.texting_on);
        let shown = self.shown.as_ref()?;
        chosen.iter().all(|c| shown.contains(c)).then_some(chosen)
    }

    /// The wording to store, built on the server from the channels that were shown. Only tests call
    /// this (CON-019).
    #[must_use]
    pub fn stored_wording(&self) -> Option<String> {
        self.consent_channels()?;
        self.shown.as_deref().map(consent_wording)
    }

    /// CON-019, A11Y-030: the problem `FormAgain` shows: an uncovered or forged choice first
    /// ([`CONSENT_AGAIN`]), then texts with no phone ([`TEXT_PHONE_MISSING`]).
    #[must_use]
    pub fn problem(&self) -> Option<(&'static str, &'static str)> {
        if self.consent_channels().is_none() {
            return Some(("consent", CONSENT_AGAIN));
        }
        let no_phone = self.text_chosen() && self.text_phone.is_none();
        no_phone.then_some(("consent", TEXT_PHONE_MISSING))
    }

    /// BIZ-036, CON-019: what `FormAgain` shows: the choice kept, texts named when chosen.
    #[must_use]
    pub fn entered<'a>(&self) -> Entered<'a> {
        Entered {
            problem: self.problem(),
            text_chosen: self.text_chosen(),
            notice: self.choice,
            ..Entered::default()
        }
    }
}

/// The consent box as posted: its tick and, when texts were chosen, the phone to link as the
/// main phone with the composition's sender directory (CALL-012).
pub struct SignupConsent<'a, L> {
    /// Whether the box was ticked.
    pub ticked: bool,
    /// The channels the box covered ([`signup_channels`]).
    pub channels: &'a [ConsentChannel],
    /// The directory and the number for a text box.
    pub text_phone: Option<(&'a L, &'a SecretString)>,
}

/// Why [`submit_signup`] stored nothing: every refusal rolls the whole sign-up back.
#[derive(Debug)]
pub enum SignupRefusal {
    /// The box was not ticked: nothing is stored ([`CONSENT_MISSING`]).
    NoConsent,
    /// The box was ticked for texts but no phone came with it: nothing is stored
    /// ([`TEXT_PHONE_MISSING`]).
    NoTextPhone,
    /// A chosen trade needs an ROC license number and none was typed ([`ROC_MISSING`]).
    NoRocNumber,
    /// The sign-up itself was refused or failed.
    Signup(SignupError),
    /// The owner or the phone could not be stored (a phone another business holds is
    /// [`TeamError::PhoneTaken`]).
    Team(TeamError),
    /// The consent could not be stored.
    Consent(ConsentError),
    /// The checked review links could not be saved (BIZ-052).
    Links(BusinessesError),
    /// The sign-up email's check could not be opened (BIZ-040).
    EmailCheck(EmailCheckError),
}

/// CON-019, BIZ-001, BIZ-040, BIZ-052, CALL-012: the form's post. Without the
/// tick, or with a text box and no phone, it stores nothing. Else one transaction holds the
/// business (`businesses::api::record_sign_up`), its owner, the text phone when chosen, one
/// consent row per channel with its version and time, the checked review links when any, and the
/// sign-up email's check opened unsent (its code is dropped; the email step opens a new one), so
/// a refusal at any step (a taken phone, a failed write) leaves no business behind.
/// [`OpenSignUp::commit`] keeps it.
///
/// # Errors
/// [`SignupRefusal`].
pub(super) async fn submit_signup_on<L: SenderLink>(
    (mut tx, switches): (SignupTx, Switches),
    (id_secret, map): (&SecretString, &ClassMap),
    (form, links): (&SignUpForm, &ReviewLinks),
    consent: SignupConsent<'_, L>,
    now: Timestamp,
) -> Result<OpenSignUp, SignupRefusal> {
    let text = consent.channels.contains(&ConsentChannel::Text);
    if !consent.ticked || consent.channels.is_empty() {
        return Err(SignupRefusal::NoConsent);
    }
    if text && consent.text_phone.is_none() {
        return Err(SignupRefusal::NoTextPhone);
    }
    let recorded = match switches {
        Switches::File => record_sign_up(&mut tx, map, form, now).await,
        Switches::Stored => record_stored_signup(&mut tx, map, form, now).await,
    };
    let recorded = recorded.map_err(SignupRefusal::Signup)?;
    let mailbox = form
        .mailbox_id
        .ok_or(SignupRefusal::Signup(SignupError::NoEmail))?;
    let business = recorded.business;
    store_team(&mut tx, (business, mailbox), &consent, now).await?;
    store_checks(&mut tx, id_secret, (business, links), now).await?;
    Ok(OpenSignUp { tx, recorded })
}

/// A sign-up stored on its transaction and not yet committed, so the caller adds
/// its names and licenses to the same transaction; dropped, nothing of it is stored.
pub struct OpenSignUp {
    pub(super) tx: SignupTx,
    pub(super) recorded: RecordedSignUp,
}

impl OpenSignUp {
    /// The new business and whether it waits.
    #[must_use]
    pub const fn recorded(&self) -> RecordedSignUp {
        self.recorded
    }

    /// The sign-up's transaction.
    pub fn db(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// BIZ-001, R11: commits the sign-up, then makes its Stripe customer.
    ///
    /// # Errors
    /// [`SignupRefusal::Team`] when the commit fails.
    pub async fn commit(
        self,
        pool: &PgPool,
        keys: (&impl PaymentsAdapter, &SecretString),
    ) -> Result<SignedUp, SignupRefusal> {
        let committed = self.tx.commit().await;
        committed.map_err(|_| SignupRefusal::Team(TeamError::Database))?;
        Ok(with_customer(pool, keys, self.recorded).await)
    }
}

/// CON-019, CALL-012: the owner, the text phone when texts were chosen, and the consent rows, on
/// the sign-up's transaction.
async fn store_team<L: SenderLink>(
    tx: &mut PgConnection,
    (business, mailbox): (Uuid, Uuid),
    consent: &SignupConsent<'_, L>,
    now: Timestamp,
) -> Result<(), SignupRefusal> {
    let text = consent.channels.contains(&ConsentChannel::Text);
    let owner = add_owner(tx, business, mailbox, now)
        .await
        .map_err(SignupRefusal::Team)?;
    let phone = match consent.text_phone.filter(|_| text) {
        Some((dir, number)) => {
            let by = Acting {
                business,
                member: owner,
            };
            let line = link_phone(tx, dir, (by, true), number, now).await;
            Some(line.map_err(SignupRefusal::Team)?)
        }
        None => None,
    };
    record_consent(tx, (business, owner, phone), consent.channels, true, now)
        .await
        .map_err(SignupRefusal::Consent)
}

/// BIZ-052, BIZ-040: the checked review links (both blank saves nothing) and the sign-up
/// email's check, opened unsent, on the sign-up's transaction.
async fn store_checks(
    tx: &mut PgConnection,
    id_secret: &SecretString,
    (business, links): (Uuid, &ReviewLinks),
    now: Timestamp,
) -> Result<(), SignupRefusal> {
    save_checked_links(tx, business, links)
        .await
        .map_err(SignupRefusal::Links)?;
    start_signup_check(tx, id_secret, business, now)
        .await
        .map(drop)
        .map_err(SignupRefusal::EmailCheck)
}

/// BIZ-052: saves `links` for `business` through `save_review_links` (one row, one
/// field-only audit); both blank saves nothing and passes.
///
/// # Errors
/// `save_review_links`'s error, never ignored.
pub async fn save_checked_links(
    conn: &mut PgConnection,
    business: Uuid,
    links: &ReviewLinks,
) -> Result<(), BusinessesError> {
    if links.google().is_none() && links.yelp().is_none() {
        return Ok(());
    }
    save_review_links(conn, business, links).await
}

/// A11Y-030, CON-019: the form field and message [`Entered::problem`] shows for a refusal that
/// stored nothing, or `None` for one the form cannot fix (a sign-up, team or consent failure).
#[must_use]
pub fn refusal_problem(refusal: &SignupRefusal) -> Option<(&'static str, &'static str)> {
    match refusal {
        SignupRefusal::NoConsent => Some(("consent", CONSENT_MISSING)),
        SignupRefusal::NoTextPhone => Some(("consent", TEXT_PHONE_MISSING)),
        SignupRefusal::NoRocNumber => Some(("roc_number", ROC_MISSING)),
        SignupRefusal::Signup(_)
        | SignupRefusal::Team(_)
        | SignupRefusal::Consent(_)
        | SignupRefusal::Links(_)
        | SignupRefusal::EmailCheck(_) => None,
    }
}

/// What every screen needs besides the screen itself.
#[derive(Debug, Clone, Copy)]
pub struct Parts<'a> {
    /// The business-texting switch (TXT-035).
    pub texting_on: bool,
    /// The page language of the WEB-024 line.
    pub language: PageLanguage,
    /// The session's CSRF token for the posted steps (SEC-042).
    pub csrf: &'a str,
    /// The fee box's numbers (BIZ-030).
    pub fees: FeeNumbers,
}
