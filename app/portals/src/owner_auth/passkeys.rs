//! Handles sign-out and owner passkey registration.
//! Requirements: SEC-005, SEC-007, SEC-043, WORD-001.

use super::*;

/// "Sign out everywhere": ends every owner session, this one included, with an audit row
/// (SEC-043). Returns how many ended.
///
/// # Errors
///
/// [`OwnerAuthError::Database`].
pub async fn sign_out_everywhere(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
) -> Result<u64, OwnerAuthError> {
    let mut tx = sql(conn.begin().await)?;
    let ended = db(m::end_owner_sessions(&mut tx).await)?;
    let subject = ("portals.owner", principal.owner);
    record(
        &mut tx,
        owner_entry(principal.owner, "portals.owner_signed_out_all", subject),
    )
    .await?;
    sql(tx.commit().await)?;
    Ok(ended)
}

/// The stored passkey `factor`, or `None` when its JSON can't be read: logged with the factor's row
/// ID only, since the passkey button is then gone and nothing else says why (SEC-007).
pub(super) fn readable(factor: Uuid, json: serde_json::Value) -> Option<Passkey> {
    let key = serde_json::from_value(json).ok();
    if key.is_none() {
        tracing::warn!(%factor, "a stored owner passkey can't be read");
    }
    key
}

async fn owner_passkeys(
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<Vec<Passkey>, OwnerAuthError> {
    let Some((owner, _)) = db(m::owner_password(conn).await)? else {
        return Ok(Vec::new());
    };
    Ok(db(m::passkeys(conn, owner, now).await)?
        .into_iter()
        .filter_map(|(factor, json)| readable(factor, json))
        .collect())
}

/// Whether the owner has a passkey that works at `now`, so the sign-in page shows "Use a passkey". It only
/// reads: the page's `GET` stores nothing.
///
/// # Errors
///
/// [`OwnerAuthError::Database`].
pub async fn passkey_registered(
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<bool, OwnerAuthError> {
    Ok(!owner_passkeys(conn, now).await?.is_empty())
}

/// The passkey sign-in options for `passkey.ts` and their challenge row, or `None` when no
/// passkey is registered. Only the `POST` on [`OWNER_PASSKEY_ROUTE`] calls it, never the
/// page's `GET`. It first deletes every expired challenge, and refuses once
/// [`MAX_LIVE_SIGN_IN_CHALLENGES`] sign-in challenges are live, so the table stays small. The row
/// is used once and lasts 5 minutes.
///
/// # Errors
///
/// [`OwnerAuthError::Passkey`] (also when the cap is reached) or [`OwnerAuthError::Database`].
pub async fn passkey_sign_in_options(
    conn: &mut PgConnection,
    auth: &OwnerAuth,
    now: Timestamp,
) -> Result<Option<(Uuid, String)>, OwnerAuthError> {
    let webauthn = auth.passkey()?;
    db(m::sweep_challenges(conn, now).await)?;
    let keys = owner_passkeys(conn, now).await?;
    if keys.is_empty() {
        return Ok(None);
    }
    let started = webauthn.start_passkey_authentication(&keys);
    let (options, state) = started.map_err(|_| OwnerAuthError::Passkey)?;
    let state = serde_json::to_value(&state).map_err(|_| OwnerAuthError::Passkey)?;
    let row = (state, now + CHALLENGE_LIFE, MAX_LIVE_SIGN_IN_CHALLENGES);
    let id = db(m::insert_sign_in_challenge(conn, row, now).await)?;
    let id = id.ok_or(OwnerAuthError::Passkey)?;
    let options = serde_json::to_string(&options).map_err(|_| OwnerAuthError::Passkey)?;
    Ok(Some((id, options)))
}

/// Starts registering a passkey: needs a fresh second factor, or a recovery session in its
/// window (`may_start_adding`); returns the challenge row
/// and the creation options for `passkey.ts`, excluding the passkeys already registered. The
/// passkey's display name is "<display name> owner" from the brand file (WORD-001).
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`], [`OwnerAuthError::Passkey`] or a database failure.
pub async fn passkey_registration_options(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (auth, route): (&OwnerAuth, &str),
    now: Timestamp,
) -> Result<(Uuid, String), OwnerAuthError> {
    may_start_adding(conn, principal, route, now).await?;
    let known: Vec<_> = db(m::passkeys(conn, principal.owner, now).await)?
        .into_iter()
        .filter_map(|(factor, json)| readable(factor, json))
        .map(|key| key.cred_id().clone())
        .collect();
    let shown = format!("{} owner", laftly_core::api::brand().display_name());
    let started =
        auth.passkey()?
            .start_passkey_registration(principal.owner, "owner", &shown, Some(known));
    let (options, state) = started.map_err(|_| OwnerAuthError::Passkey)?;
    let state = serde_json::to_value(&state).map_err(|_| OwnerAuthError::Passkey)?;
    let id = db(m::insert_challenge(conn, "register", state, now + CHALLENGE_LIFE).await)?;
    let options = serde_json::to_string(&options).map_err(|_| OwnerAuthError::Passkey)?;
    Ok((id, options))
}

/// Finishes registering a passkey from the browser's answer: needs a fresh second factor
/// and an unused, unexpired registration challenge; stores the credential, with
/// [`crate::owner_factors::factor_changed`]'s audit row, alert and end of the other sessions.
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`], [`OwnerAuthError::Passkey`] for a bad or replayed
/// answer, or a database failure.
pub async fn finish_passkey_registration(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (auth, challenge, credential, route): (&OwnerAuth, Uuid, &str, &str),
    now: Timestamp,
) -> Result<(), OwnerAuthError> {
    require_owner_step_up(conn, principal, (OwnerAction::Settings, route), now).await?;
    let state = db(m::take_challenge(conn, challenge, "register", now).await)?;
    let json = passkey_made(auth, state, credential)?;
    let mut tx = sql(conn.begin().await)?;
    let factor = db(m::insert_passkey(&mut tx, principal.owner, json, (now, None)).await)?;
    crate::owner_factors::factor_changed(&mut tx, principal, (FactorChange::Added, factor)).await?;
    sql(tx.commit().await)
}

/// The passkey that `credential` makes from registration challenge `state`, as the JSON to store.
pub(crate) fn passkey_made(
    auth: &OwnerAuth,
    state: Option<serde_json::Value>,
    credential: &str,
) -> Result<serde_json::Value, OwnerAuthError> {
    let state: Option<PasskeyRegistration> = state.and_then(|s| serde_json::from_value(s).ok());
    let answer: Option<RegisterPublicKeyCredential> = serde_json::from_str(credential).ok();
    let (Some(state), Some(answer)) = (state, answer) else {
        return Err(OwnerAuthError::Passkey);
    };
    let key = auth.passkey()?.finish_passkey_registration(&answer, &state);
    let key = key.map_err(|_| OwnerAuthError::Passkey)?;
    serde_json::to_value(&key).map_err(|_| OwnerAuthError::Passkey)
}

#[derive(Template)]
#[template(path = "owner_signin.html")]
struct SignInView<'a> {
    pub(super) csrf: &'a str,
    pub(super) passkey: bool,
    pub(super) passkey_route: &'a str,
    pub(super) failed: bool,
}

/// The owner sign-in page (SEC-005, A11Y-013): password, then a code from an authenticator app
/// or a recovery code, or "Use a passkey" when `passkey` ([`passkey_registered`]); that button's
/// script asks [`OWNER_PASSKEY_ROUTE`] for the options by `POST`. `failed` shows the error
/// summary. No email field and no email path (SEC-007).
///
/// # Errors
///
/// The template's render error.
pub fn owner_signin_page(csrf: &str, passkey: bool, failed: bool) -> Result<String, askama::Error> {
    SignInView {
        csrf,
        passkey,
        passkey_route: OWNER_PASSKEY_ROUTE,
        failed,
    }
    .render()
}

/// An auth without a relying party says so and refuses passkey helpers.
#[test]
fn unavailable_owner_auth_refuses_passkeys() {
    let auth = OwnerAuth::unavailable();
    assert!(!auth.passkey_available());
    assert!(auth.passkey().is_err());
}

impl OwnerAuth {
    /// The passkey relying party when available, else [`OwnerAuthError::Passkey`].
    pub(super) fn passkey(&self) -> Result<&Webauthn, OwnerAuthError> {
        self.webauthn.as_ref().ok_or(OwnerAuthError::Passkey)
    }

    /// Finishes a passkey answer only when the relying party is available.
    pub(super) fn finish_passkey_authentication(
        &self,
        answer: &PublicKeyCredential,
        state: &PasskeyAuthentication,
    ) -> Result<AuthenticationResult, OwnerAuthError> {
        self.passkey()?
            .finish_passkey_authentication(answer, state)
            .map_err(|_| OwnerAuthError::Passkey)
    }

    /// SEC-043: whether passkey sign-in and challenges can run.
    #[must_use]
    pub fn passkey_available(&self) -> bool {
        self.webauthn.is_some()
    }

    /// SEC-043: owner auth with no passkey relying party, so password sign-in, step-up,
    /// sign-out and sign-out everywhere stay served while passkey routes answer 503.
    #[must_use]
    pub fn unavailable() -> Self {
        Self {
            webauthn: None,
            vault: None,
        }
    }
}
