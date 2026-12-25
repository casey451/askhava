//! The page groups [`super::build_router`] merges: the owner's, the businesses', and the public ones.
//!
//! Requirements: BIZ-027, FEE-014, FEE-016, SEC-029.

use std::sync::Arc;

use axum::Router;
use laftly_core::api::{Clock, Environment, OwnerFlagLimits, SystemClock};
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_portals::api::{
    Answer, ApprovalSecret, ConfirmRoute, SecretAnswer, confirm_routes_for_env, feedback_routes,
    quote_page_routes_with,
};
use laftly_privacy::api::Vault;
use laftly_recovery::api::{RESTORE_FAILED_ACTION, RESTORE_PASSED_ACTION};
use sqlx::PgPool;

use super::super::{
    StaticRoot, action_links, address_changes, business_guarded_changes, business_leave_routes,
    business_portal, business_settings_routes, business_signin, business_signup, business_step_up,
    cant_take_route, chat_codes, checkin, help_forms, homeowner_portal, inbound_text,
    inbound_voice, job_page_route, owner_ai_routes, owner_factors, owner_portal, owner_reports,
    owner_signin, owner_tools, phone_approval, release_sink, session_minter, static_files,
    text_consent,
};
use super::{BusinessParts, SiteParts};

/// FEE-014, FEE-016, D-2076, D-3717, D-3719: each Confirm attempt's confirm, posted through the
/// Stripe client, with the client secret of its own answer (never a replayed PaymentIntent
/// create, whose key Stripe forgets after about 24 hours).
struct StripeApproval(laftly_adapters::api::StripePayments);

impl ApprovalSecret for StripeApproval {
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a laftly_adapters::api::IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> SecretAnswer<'a> {
        Box::pin(async move {
            let answer = self.0.confirm_payment_intent(key, intent, payment_method);
            let answer = answer.await?;
            Ok((answer.intent, answer.client_secret))
        })
    }

    /// FEE-048, T541: the confirm with `setup_future_usage=off_session`.
    fn confirm_saving<'a>(
        &'a self,
        key: &'a laftly_adapters::api::IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> Answer<'a, laftly_adapters::api::ConfirmedIntent> {
        Box::pin(
            self.0
                .confirm_payment_intent_saving(key, intent, payment_method),
        )
    }

    /// FEE-014, T541: Stripe's type, brand and last four for a charge or a `pm_…`.
    fn read_card<'a>(&'a self, id: &'a str) -> Answer<'a, laftly_adapters::api::CardFacts> {
        Box::pin(self.0.fetch_card_facts(id))
    }

    /// FEE-011, D-6225 (T929): the same read with Stripe's card fingerprint.
    fn read_card_with_fingerprint<'a>(
        &'a self,
        id: &'a str,
    ) -> Answer<'a, laftly_adapters::api::CardRead> {
        Box::pin(self.0.fetch_card_read(id))
    }

    /// FEE-048, T541: a $0 Confirm's off-session SetupIntent, created and confirmed.
    fn set_up_card<'a>(
        &'a self,
        key: &'a laftly_adapters::api::IdempotencyKey,
        form: &'a [(&'a str, &'a str)],
        payment_method: &'a str,
    ) -> Answer<'a, laftly_adapters::api::SetUpIntent> {
        Box::pin(self.0.set_up_card(key, form, payment_method))
    }
}

/// The owner's pages from `parts`, including the checked BIZ-027 review target.
fn owner_routes(
    pool: &PgPool,
    webhooks: Option<&Arc<inbound_text::Webhooks>>,
    parts: &BusinessParts,
) -> Router {
    owner_pages(
        pool,
        webhooks,
        (
            parts.vault.clone(),
            parts.reports.clone(),
            parts.owner_flags,
            parts.review_target_days,
        ),
    )
}

/// The owner's sign-in ([`owner_signin`], T303) and sign-in methods ([`owner_factors`]), home, settings and switches ([`owner_portal`],
/// T310, the opt-out with `vault`), scorecard, intake report and money view
/// ([`owner_reports`], T305, with `reports`), help requests (`portals`' T530), AI page
/// ([`owner_ai_routes`], T737) and weekly digest (`portals`' T815, with `flags`).
fn owner_pages(
    pool: &PgPool,
    webhooks: Option<&Arc<inbound_text::Webhooks>>,
    (vault, reports, flags, review_days): (
        Option<Arc<Vault>>,
        owner_reports::ReportSettings,
        OwnerFlagLimits,
        Option<u32>,
    ),
) -> Router {
    let review_days =
        review_days.unwrap_or(laftly_businesses::api::SignupSettings::default().review_target_days);
    let owner = owner_signin::routes(pool.clone(), vault.clone())
        .merge(owner_factors::routes(pool.clone(), vault.clone()))
        .merge(owner_portal::routes(
            pool.clone(),
            vault,
            webhooks,
            review_days,
        ))
        .merge(owner_reports::routes(pool.clone(), reports))
        .merge(owner_ai_routes::routes(pool.clone()));
    let digest = laftly_portals::api::DigestInputs {
        limits: flags,
        restore_actions: [RESTORE_PASSED_ACTION, RESTORE_FAILED_ACTION],
    };
    owner
        .merge(laftly_portals::api::owner_digest_routes(
            pool.clone(),
            Arc::new(SystemClock),
            Some(session_minter()),
            digest,
        ))
        .merge(laftly_portals::api::owner_help_routes(
            pool.clone(),
            Arc::new(SystemClock),
            Some(session_minter()),
            webhooks.map(|hooks| hooks.id_secret.clone()),
        ))
}

/// The step-up-guarded changes (T565) and the leave and pause-question routes with their card
/// detach (T734, BIZ-051).
fn guarded_pages(pool: &PgPool, detach: business_leave_routes::ServedDetach) -> Router {
    business_guarded_changes::routes(pool.clone())
        .merge(business_leave_routes::routes(pool.clone(), detach))
}

/// The served business sign-in (T280) and sign-up (T302) routes, each only when its part is given,
/// the business portal (T300) over `pool`, always (`business_portal::served`), and the Confirm
/// route (T261) from the Stripe hooks, with the parts' Confirm settings, else none; the "Can't
/// take it" page and button ([`cant_take_route`], T472, on the router's clock, D-6837), always; the business job page
/// ([`job_page_route`], T666, with photo links only with the photo parts and the webhooks' ID
/// secret), always; the business step-up page
/// ([`business_step_up`], T364), always, sending codes only with its part, with the team page
/// (T544, the portal's vault), and the role, removal
/// and monthly-limit changes behind it ([`business_guarded_changes`], T565), the service-area
/// settings, shared-inbox switch and contact card ([`business_settings_routes`], T733, the card
/// with the voice hooks' pool numbers), and the notice and
/// backup address changes ([`address_changes`], T542, changing only with their part), and the
/// owner's waiting-phones page ([`phone_approval`], T397, with the portal's vault), and the Get
/// help form and the site help form's post ([`help_forms`], T309, with the portal's vault and the
/// parts' help mail), always; and the owner's sign-in, step-up and sign-out routes ([`owner_signin`], T303) and home, settings and
/// switches ([`owner_portal`], T310, the opt-out with the portal's vault), AI page
/// ([`owner_ai_routes`], T737) and refund review, audit
/// log and health page ([`owner_tools`], T304, refunding only with the Stripe hooks and the
/// Confirm settings' ID secret), always; and the
/// homeowner portal's sign-in, home, texts-off and data routes ([`homeowner_portal`], T307,
/// T561), always,
/// with the webhooks' vault and ID secret and the parts' Verify client.
pub(super) fn business_pages(
    (parts, environment): (BusinessParts, Environment),
    (pool, clock): (PgPool, Arc<dyn Clock>),
    (webhooks, voice, stripe): (
        &Option<Arc<inbound_text::Webhooks>>,
        &Option<Arc<inbound_voice::VoiceHooks>>,
        &Option<release_sink::StripeHooks>,
    ),
) -> Router {
    let (webhooks, voice) = (webhooks.as_ref(), voice.as_ref());
    let confirm = stripe.as_ref().map_or_else(Router::new, |hooks| {
        let route = ConfirmRoute {
            hooks: Arc::clone(hooks),
            settings: parts.confirm.clone(),
            approval: Arc::new(StripeApproval(hooks.stripe.clone())),
        };
        confirm_routes_for_env((route, parts.confirm_codes.clone()), environment)
    });
    let owner = owner_routes(&pool, webhooks, &parts);
    let tools = owner_tools::routes(pool.clone(), stripe, &parts.confirm, parts.report);
    let links = webhooks.filter(|_| parts.photos.is_some());
    let job_page = job_page_route::routes(pool.clone(), links.map(|hooks| &hooks.id_secret));
    let homeowner = homeowner_portal::routes(
        pool.clone(),
        webhooks,
        (parts.homeowner, parts.data_link_postal),
        parts.photos,
    );
    let step_up = business_step_up::routes(pool.clone(), parts.step_up, parts.vault.clone())
        .merge(guarded_pages(&pool, parts.card_detach))
        .merge(address_changes::routes(pool.clone(), parts.address))
        .merge(vault_pages(
            &pool,
            (parts.vault.clone(), webhooks),
            parts.help_mail,
        ))
        .merge(business_settings_routes::served(pool.clone(), voice))
        .merge(cant_take_route::routes_at(pool.clone(), clock))
        .merge(text_consent::routes(pool.clone()));
    let portal_parts = (parts.vault, parts.business_number);
    let portal = business_portal::served(pool, portal_parts, (webhooks, voice))
        .merge(confirm)
        .merge(job_page)
        .merge(step_up);
    (parts.signin)
        .map_or_else(Router::new, business_signin::ServedSignIn::into_router)
        .merge(
            parts
                .signup
                .map_or_else(Router::new, business_signup::ServedSignUp::into_router),
        )
        .merge(portal)
        .merge(owner)
        .merge(tools)
        .merge(homeowner)
}

/// The owner's waiting-phones page ([`phone_approval`], T397) and the help forms ([`help_forms`],
/// T309), each reading the portal's `vault`, else the webhooks'; the Get help answer email is
/// queued with `mail`.
fn vault_pages(
    pool: &PgPool,
    (vault, webhooks): (Option<Arc<Vault>>, Option<&Arc<inbound_text::Webhooks>>),
    mail: Option<help_forms::HelpMail>,
) -> Router {
    phone_approval::routes(pool.clone(), vault.clone(), webhooks).merge(help_forms::routes(
        pool.clone(),
        vault,
        (webhooks, mail),
    ))
}

/// The feedback page (T230), the check-in answer page (T231), the email action links (T301), the
/// built browser files (T362), the site's stylesheet (T101), the site pages with `site`'s
/// settings (T102), and the legal, data, services, coverage and help pages (T221, T201) with the AI
/// switch read in `environment`, each over `pool`; and the request page and web chat (T489) with
/// the chat's code-step keys and the intake settings the SMS path uses (`webhooks`'), behind
/// [`chat_codes::guard`]'s request checks (D-3882). Its fallback, `site::api::not_found`, answers
/// every path no route serves with the styled 404 page (T615, D-4252). `GET /help` gets the help
/// form's pre-session token from [`help_forms::guard`] (T309, D-3890). The feedback, check-in and
/// action-link pages and the web chat run on `clock` (D-5836, D-6925).
pub(super) fn link_and_site_pages(
    pool: &PgPool,
    statics: &StaticRoot,
    site: SiteParts,
    webhooks: Option<&inbound_text::Webhooks>,
) -> Router {
    let intake = webhooks.map_or_else(IntakeSettings::default, |h| h.intake);
    let SiteParts {
        pages: site,
        environment,
        chat,
        link_codes,
        quote_keys: _,
        clock,
    } = site;
    let not_found = laftly_site::api::not_found(pool.clone());
    let chat = laftly_site::api::chat_routes(
        pool.clone(),
        (environment, intake),
        (
            chat_codes::scrubbed,
            chat.map(|c| {
                c.with_clock(Arc::clone(&clock))
                    .with_environment(environment)
            }),
        ),
    );
    feedback_routes(pool.clone(), Arc::clone(&clock))
        .merge(checkin::routes(pool.clone(), Arc::clone(&clock)))
        .merge(action_links::routes_with(pool.clone(), clock, link_codes))
        .merge(static_files::router(statics))
        .merge(laftly_site::api::site_routes())
        .merge(chat_codes::home_guard(laftly_site::api::page_routes(
            pool.clone(),
            site,
        )))
        .merge(laftly_site::api::legal_routes(pool.clone(), environment))
        .merge(help_forms::guard(laftly_site::api::help_routes(
            pool.clone(),
            environment,
        )))
        .merge(chat_codes::guard(chat, pool.clone()))
        .fallback(not_found)
}

/// The quote page's routes on `clock` with the parts' update keys, taken out of `site` (T729,
/// TXT-018, D-5836).
pub(super) fn quote_routes(pool: &PgPool, site: &mut SiteParts) -> Router {
    let clock = Arc::clone(&site.clock);
    quote_page_routes_with(pool.clone(), clock, site.quote_keys.take())
}
