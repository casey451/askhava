//! Serves owner settings, bridge controls and payment decisions.
//! Requirements: CALL-019, CALL-022, CON-035, FEE-007, LIC-002, OPS-001, OPS-003, OPS-028, PICK-022, PICK-023, PICK-048, SEC-006, SEC-034, SEC-043, SEC-048, TERMS-014, TXT-035, TXT-039, TXT-043.

use super::*;

/// `GET` [`OWNER_SETTINGS_ROUTE`]: the category switches, the opt-out and Stripe-answer forms, for
/// the owner only (SEC-006, SEC-034, LIC-002).
pub(super) async fn settings(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
) -> Response {
    if let Err(refused) = owner(&tools, &jar, &site).await {
        return *refused;
    }
    page_answer(&tools, &jar, (Page::Settings, None), StatusCode::OK).await
}

/// `POST` of one change form to its own route (OPS-001, OPS-003, FEE-007, LIC-002, SEC-043,
/// SEC-048): `parse_change` reads it for the matched route (a form for another route is a 400),
/// `apply_owner_change` makes it after any fresh factor it needs; then a 303 back to its page.
pub(super) async fn change(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    route: MatchedPath,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<ChangeBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let (page, back) = if route.as_str() == OWNER_CATEGORY_ROUTE {
        (Page::Settings, OWNER_SETTINGS_ROUTE)
    } else {
        (Page::Home, OWNER_HOME_ROUTE)
    };
    let form = ChangeForm {
        change: body.change,
        target: body.target,
        to: body.to,
    };
    let Some(parsed) = parse_change(route.as_str(), &form) else {
        return not_made(&tools, &jar, &OwnerToolError::Refused, (page, None)).await;
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let made = apply_owner_change(&mut db, &principal, parsed, now).await;
    drop(db);
    match made {
        Ok(_) => see_other(back),
        Err(error) => not_made(&tools, &jar, &error, (page, None)).await,
    }
}

/// `POST` [`OWNER_BRIDGE_ROUTE`] (OPS-028, SEC-043): after the fresh factor,
/// queues one `calls.owner_bridge` task for the alert and press; nothing is dialled here. Then a
/// 303 to the home page.
pub(super) async fn bridge(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<BridgeBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let form = BridgeForm {
        alert: body.alert,
        press: body.press,
    };
    let made = owner_bridge_press(&mut db, &principal, &form, now).await;
    drop(db);
    match made {
        Ok(_) => see_other(OWNER_HOME_ROUTE),
        Err(error) => not_made(&tools, &jar, &error, (Page::Home, None)).await,
    }
}

/// `POST` [`OWNER_OPT_OUT_ROUTE`] (CON-035, SEC-043): after the fresh factor, lists the
/// number through the vault and shows the settings page with the confirmation; no vault is a 500
/// that lists nothing. The number is never logged.
pub(super) async fn opt_out(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<OptOutBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let Some(vault) = tools.vault.get() else {
        return failed("vault");
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let form = OptOutForm { phone: body.phone };
    let made = owner_record_opt_out(&mut db, vault, &principal, &form, now).await;
    drop(db);
    match made {
        Ok(notice) => {
            let shown = (Page::Settings, Some(notice));
            page_answer(&tools, &jar, shown, StatusCode::OK).await
        }
        Err(error) => {
            let kept = SettingsError::opt_out(&form);
            not_made(&tools, &jar, &error, (Page::Settings, Some(&kept))).await
        }
    }
}

/// `POST` [`OWNER_STRIPE_ANSWER_ROUTE`] (PICK-048, SEC-043): after the fresh factor, files
/// Stripe's written answer and shows the settings page with it.
pub(super) async fn stripe_answer(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<StripeBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let form = StripeAnswerForm {
        answered_on: body.answered_on,
        reference: body.reference,
        allows: body.allows,
    };
    let made = owner_file_stripe_answer(&mut db, &principal, &form, now).await;
    drop(db);
    match made {
        Ok(notice) => {
            let shown = (Page::Settings, Some(notice));
            page_answer(&tools, &jar, shown, StatusCode::OK).await
        }
        Err(error) => {
            let kept = SettingsError::stripe(&form);
            not_made(&tools, &jar, &error, (Page::Settings, Some(&kept))).await
        }
    }
}

/// `POST` [`OWNER_SAFETY_CALL_ROUTE`] (CALL-019, CALL-022, SEC-043): after the fresh
/// factor, turns the safety voice call on or off with `calls::api::SAFETY_CONDITIONS` and shows
/// the settings page with the outcome: 200 when made, 400 naming what is missing when refused.
pub(super) async fn safety_call(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<SafetyBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let form = SafetyCallForm {
        to: body.to,
        approved_on: body.approved_on,
        reference: body.reference,
    };
    let met = &laftly_calls::api::SAFETY_CONDITIONS;
    let made = owner_safety_call(&mut db, &principal, (&form, met), now).await;
    drop(db);
    switch_answer(&tools, &jar, made, SwitchInput::Safety(form)).await
}

/// The "Spanish conversations" switch press; a refusal naming each missing record is a 400 with the
/// settings page, a change a 200 with its line (TXT-039, TXT-043, SEC-043).
pub(super) async fn spanish(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<SpanishBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let form = SpanishForm {
        to: body.to,
        reviewed_on: body.reviewed_on,
        reviewer: body.reviewer,
        versions: body.versions,
        note_on: body.note_on,
        note_reference: body.note_reference,
        sample: body.sample,
    };
    let made = owner_spanish(&mut db, &principal, &form, now).await;
    drop(db);
    switch_answer(&tools, &jar, made, SwitchInput::Spanish(form)).await
}

/// The business texting filing or switch press; a refused turn-on is a 400 with the settings page
/// saying why, a change a 200 with its line (TXT-035, TERMS-014, SEC-043).
pub(super) async fn business_texting(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<BusinessBody>,
) -> Response {
    let (principal, now) = match owner(&tools, &jar, &site).await {
        Ok(owner) => owner,
        Err(refused) => return *refused,
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let form = BusinessTextingForm {
        to: body.to,
        answered_on: body.answered_on,
        reference: body.reference,
        answer: body.answer,
        allowed: body.allowed,
        campaign_reference: body.campaign_reference,
    };
    let made = owner_business_texting(&mut db, &principal, &form, now).await;
    drop(db);
    switch_answer(&tools, &jar, made, SwitchInput::Business(form)).await
}

/// The release page for `screen` with `typed` kept, answering 400 for a refusal, else 200.
fn release_answer(jar: &CookieJar, screen: ReleaseScreen, typed: &str) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    let status = if screen.refused() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    match owner_release_page(&csrf, screen, typed) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("release page"),
    }
}

/// `GET` [`OWNER_RELEASE_ROUTE`]: the release button's form with a fresh press ID, for the owner
/// only (SEC-006, PICK-023; reads nothing else).
pub(super) async fn release_page(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
) -> Response {
    if let Err(refused) = owner(&tools, &jar, &site).await {
        return *refused;
    }
    release_answer(&jar, ReleaseScreen::Ask, "")
}

/// `POST` [`OWNER_RELEASE_ROUTE`] (PICK-022, PICK-023, SEC-006): re-sends the typed
/// job's standing release through `portals`' `owner_release_resend`; it never makes a release.
pub(super) async fn release_press(
    State(tools): State<Tools>,
    Extension(site): Extension<OwnerSite>,
    jar: CookieJar,
    CsrfForm(body): CsrfForm<ReleaseBody>,
) -> Response {
    let now = match owner(&tools, &jar, &site).await {
        Ok((_, now)) => now,
        Err(refused) => return *refused,
    };
    let Ok(mut db) = tools.pool.acquire().await else {
        return failed("database");
    };
    let form = ReleaseForm {
        job: body.job,
        press: body.press,
    };
    match owner_release_resend(&mut db, &jar, &form, now).await {
        Ok(screen) => release_answer(&jar, screen, &form.job),
        Err(OwnerToolError::Database) => failed("owner release"),
        Err(OwnerToolError::Refused | OwnerToolError::NeedsFreshFactor) => owner_signed_out(),
    }
}
