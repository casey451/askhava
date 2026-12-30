//! Builds owner settings, alert summaries and pause controls.
//! Requirements: BIZ-027, CALL-019, CON-024, CON-035, FEE-007, LIC-002, OPS-003, OPS-025, OPS-028, OPS-029, OPS-035, OPS-052, PICK-048, PRIV-006.

use super::*;

/// One row of a switch list: its form target, its label and whether it is on.
#[derive(Debug, Clone)]
struct SwitchRow {
    pub(super) change: &'static str,
    pub(super) target: String,
    pub(super) label: String,
    pub(super) on: bool,
}

impl SwitchRow {
    /// The label with a capital first letter and the rest as it is, so "HVAC repair" stays so.
    pub(super) fn title(&self) -> String {
        let mut chars = self.label.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    }
}

/// One pushed alert as listed (IDs, code names and Arizona times only).
#[derive(Debug, Clone)]
struct AlertRow {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) severity: String,
    pub(super) subject: Option<String>,
    pub(super) raised: String,
    pub(super) pushed: String,
    pub(super) acknowledged: Option<String>,
    /// OPS-025: a text-delivery alert, which only the delivery path acknowledges, so the
    /// page offers no button for it.
    pub(super) delivery: bool,
    /// OPS-028: a critical alert about an inbound text, which offers the bridge press.
    pub(super) bridge: bool,
    /// A fresh press ID for this render's bridge form, so a resubmitted form queues nothing more.
    pub(super) press: String,
}

/// One open alert that never pushed, as listed: its plain name, severity, subject and raised
/// time (OPS-029; IDs and code names only, PRIV-006).
#[derive(Debug, Clone)]
struct WaitingRow {
    pub(super) name: String,
    pub(super) severity: String,
    pub(super) subject: Option<String>,
    pub(super) raised: String,
}

/// One audience's week of opt-outs (CON-024).
#[derive(Debug, Clone)]
struct RateRow {
    pub(super) week: String,
    pub(super) audience: &'static str,
    pub(super) line: String,
    pub(super) alerts: bool,
    pub(super) limit: i64,
}

/// One needs-review sign-up and its target line (BIZ-027).
#[derive(Debug, Clone)]
struct ReviewRow {
    pub(super) business: String,
    pub(super) target: String,
}

#[derive(Template)]
#[template(path = "owner_home.html")]
struct HomeView<'a> {
    pub(super) csrf: &'a str,
    pub(super) brand: &'a str,
    pub(super) routes: [&'static str; 8],
    pub(super) alerts: Vec<AlertRow>,
    pub(super) waiting: Vec<WaitingRow>,
    pub(super) pauses: Vec<SwitchRow>,
    pub(super) flat: bool,
    pub(super) texting_on: bool,
    pub(super) sms_launch: bool,
    pub(super) number: &'static str,
    pub(super) suspended: bool,
    pub(super) banner: bool,
    pub(super) rates: Vec<RateRow>,
    pub(super) reviews: Vec<ReviewRow>,
    pub(super) keep_years: i16,
    pub(super) one_factor: bool,
    pub(super) method_waiting: bool,
}

#[derive(Template)]
#[template(path = "owner_settings.html")]
struct SettingsView<'a> {
    pub(super) away_date: String,
    pub(super) csrf: &'a str,
    pub(super) notice: Option<&'static str>,
    pub(super) error: Option<(&'static str, &'static str)>,
    pub(super) kept: Kept,
    pub(super) opt_out_route: &'static str,
    pub(super) stripe_route: &'static str,
    pub(super) stripe: Option<StripeRow>,
    pub(super) safety_route: &'static str,
    pub(super) safety: Option<(String, String)>,
    pub(super) unmet: Vec<&'static str>,
    pub(super) spanish_route: &'static str,
    pub(super) spanish: Option<SpanishRow>,
    pub(super) spanish_missing: Vec<&'static str>,
    pub(super) spanish_versions: Vec<(Vec<String>, String)>,
    pub(super) business: BusinessView,
    pub(super) category_route: &'static str,
    pub(super) step_up_route: &'static str,
    pub(super) home_route: &'static str,
    pub(super) categories: Vec<SwitchRow>,
}

impl SettingsView<'_> {
    /// A11Y-030: whether the refusal shown names the control with HTML ID `id`.
    pub(super) fn bad(&self, id: &str) -> bool {
        self.error.is_some_and(|(field, _)| field == id)
    }
}

/// A11Y-030: the values typed into the refused settings form, kept on the page.
#[derive(Default)]
pub(super) struct Kept {
    pub(super) safety: SafetyCallForm,
    pub(super) spanish: SpanishForm,
    pub(super) business: BusinessTextingForm,
    pub(super) reviewed: bool,
    pub(super) phone: String,
    pub(super) answered_on: String,
    pub(super) reference: String,
    pub(super) allows: String,
}

pub(super) fn arizona(at: Timestamp) -> String {
    at.to_zoned(tz::TimeZone::fixed(tz::offset(-7)))
        .strftime("%b %-d, %-I:%M %p")
        .to_string()
}

/// CON-024: the rate line of one audience's week, such as "3 of 100 texted opted out (3.0%)".
fn rate_row(week: Week, rate: WeekRate) -> RateRow {
    let line = if rate.texted == 0 {
        "No texts sent.".to_owned()
    } else {
        let tenths = rate.opted_out * 1000 / rate.texted;
        format!(
            "We texted {}; {} opted out ({}.{}%).",
            rate.texted,
            rate.opted_out,
            tenths / 10,
            tenths % 10
        )
    };
    RateRow {
        week: format!("Week of {}", week.monday().strftime("%b %-d")),
        audience: match rate.audience {
            Audience::Homeowner => "Homeowners",
            Audience::Business => "Businesses",
        },
        line,
        alerts: rate.alerts(),
        limit: alert_percent(rate.audience),
    }
}

/// CON-024: both audiences' rates for each of the last [`OPT_OUT_WEEKS`] whole weeks before `now`.
async fn rates(conn: &mut PgConnection, now: Timestamp) -> Result<Vec<RateRow>, OwnerToolError> {
    let mut week = Week::containing(now);
    let mut rows = Vec::new();
    for _ in 0..OPT_OUT_WEEKS {
        week = week.previous();
        let r = weekly_optout_rates(conn, week).await.map_err(store)?;
        rows.push(rate_row(week, r.homeowners));
        rows.push(rate_row(week, r.businesses));
    }
    Ok(rows)
}

async fn alert_rows(conn: &mut PgConnection) -> Result<Vec<AlertRow>, OwnerToolError> {
    let alerts = pushed_alerts(conn).await.map_err(store)?;
    Ok(alerts
        .into_iter()
        .map(|a| AlertRow {
            id: a.id.to_string(),
            delivery: a.subject.kind == DELIVERY_ALERT,
            bridge: bridgeable(&a.subject.severity, a.subject.subject_kind.as_deref()),
            press: Uuid::new_v4().to_string(),
            subject: a
                .subject
                .subject_kind
                .zip(a.subject.subject_id)
                .map(|(k, id)| format!("{k} {id}")),
            name: alert_name(a.subject.kind),
            severity: a.subject.severity,
            raised: arizona(a.raised_at),
            pushed: arizona(a.pushed_at),
            acknowledged: a.acknowledged_at.map(arizona),
        })
        .collect())
}

/// The kind code of the off-database audit chain alert, raised by `server`'s nightly check.
const CHAIN_ALERT: &str = "ops.audit_chain_broken";

/// OPS-029, OPS-052: an alert kind's plain name on the owner home; a kind without one
/// shows its code name.
fn alert_name(kind: String) -> String {
    match kind.as_str() {
        laftly_ops::api::NUMBER_RESTORED_ALERT => "Twilio restored a suspended number".to_owned(),
        VOLUME_LOW_ALERT => "The database is over 70% full".to_owned(),
        VOLUME_HIGH_ALERT => "The database is over 85% full".to_owned(),
        CHAIN_ALERT => {
            "The off-site copy of the audit log has a missing or changed entry".to_owned()
        }
        COVERAGE_ALERT => "A town or trade has fewer than 2 active businesses".to_owned(),
        OWNER_FACTOR_ADDED => "A sign-in method was added to your account".to_owned(),
        OWNER_PASSWORD_CHANGED => {
            "Your owner password was changed. If that was not you, sign in and change it now"
                .to_owned()
        }
        OWNER_PASSWORD_RESET => {
            "Your owner password was reset on the server. If that was not you, reset it again and \
             make new recovery codes"
                .to_owned()
        }
        OWNER_CODES_REPLACED => {
            "New recovery codes were made. Your old codes no longer work".to_owned()
        }
        OWNER_FACTOR_RECOVERED => {
            "A sign-in method was added to your account with recovery codes".to_owned()
        }
        OWNER_FACTOR_REMOVED => "A sign-in method was removed from your account".to_owned(),
        _ => kind,
    }
}

/// OPS-029, OPS-052: the open alerts that never pushed, newest first, with no button.
async fn waiting_rows(conn: &mut PgConnection) -> Result<Vec<WaitingRow>, OwnerToolError> {
    let alerts = waiting_alerts(conn).await.map_err(store)?;
    Ok(alerts
        .into_iter()
        .map(|a| WaitingRow {
            subject: a
                .subject
                .subject_kind
                .zip(a.subject.subject_id)
                .map(|(k, id)| format!("{k} {id}")),
            name: alert_name(a.subject.kind),
            severity: a.subject.severity,
            raised: arizona(a.raised_at),
        })
        .collect())
}

/// OPS-003: the all, charging and texting switches, then one per switched-on trade.
async fn pause_rows(conn: &mut PgConnection) -> Result<Vec<SwitchRow>, OwnerToolError> {
    let mut rows = Vec::new();
    for (change, label, switch) in [
        ("pause_all", "everything", Switch::All),
        ("pause_charging", "charging", Switch::Charging),
        ("pause_texting", "texting", Switch::Texting),
    ] {
        let on = is_paused(conn, switch).await.map_err(store)?;
        let target = String::new();
        rows.push(SwitchRow {
            change,
            target,
            label: label.to_owned(),
            on,
        });
    }
    let list = category_list(conn).await.map_err(store)?;
    let enabled: Vec<_> = list.categories.into_iter().filter(|c| c.enabled).collect();
    let ids: Vec<_> = enabled.iter().map(|c| c.id).collect();
    let paused = paused_trades(conn, &ids).await.map_err(store)?;
    for listing in enabled {
        rows.push(SwitchRow {
            change: "pause_trade",
            target: listing.code,
            label: listing.name,
            on: paused.contains(&listing.id),
        });
    }
    Ok(rows)
}

async fn review_rows(
    conn: &mut PgConnection,
    review_days: u32,
) -> Result<Vec<ReviewRow>, OwnerToolError> {
    let waiting = needs_review_signups(conn).await.map_err(store)?;
    Ok(waiting
        .into_iter()
        .map(|w| ReviewRow {
            business: w.business.to_string(),
            target: review_target_line(w.review_since, review_days),
        })
        .collect())
}

/// The owner home page at `now`, its forms carrying `csrf`; `review_days` is the BIZ-027 setting
/// (`SignupSettings::review_target_days`). Reads only; writes nothing (OPS-003, OPS-035, CON-024,
/// BIZ-027, FEE-007).
///
/// # Errors
/// [`OwnerToolError::Database`] for a failed read or render.
pub async fn owner_home_page(
    conn: &mut PgConnection,
    csrf: &str,
    review_days: u32,
    now: Timestamp,
) -> Result<String, OwnerToolError> {
    let terms = fee_terms_in_force(conn).await.map_err(store)?;
    let lines = load_lines(conn, (None, None)).await.map_err(store)?;
    let launch = launch_channel(conn, Audience::Homeowner)
        .await
        .map_err(store)?;
    HomeView {
        csrf,
        routes: [
            OWNER_ALERT_ACK_ROUTE,
            OWNER_PAUSE_ROUTE,
            OWNER_FEE_MODE_ROUTE,
            OWNER_TEXTING_ROUTE,
            OWNER_BANNER_ROUTE,
            OWNER_SETTINGS_ROUTE,
            OWNER_STEP_UP_ROUTE,
            OWNER_BRIDGE_ROUTE,
        ],
        brand: brand().display_name(),
        alerts: alert_rows(conn).await?,
        waiting: waiting_rows(conn).await?,
        pauses: pause_rows(conn).await?,
        flat: terms.mode() == FeeMode::Flat,
        texting_on: lines.homeowner.texting_on,
        sms_launch: launch == LaunchChannel::Sms,
        number: match lines.homeowner.state {
            NumberState::Working => "working",
            NumberState::Suspended { .. } => "suspended by the text provider",
            NumberState::Restored { .. } => "restored by the text provider",
        },
        suspended: matches!(lines.homeowner.state, NumberState::Suspended { .. }),
        banner: banner_shown(conn).await.map_err(store)?,
        rates: rates(conn, now).await?,
        reviews: review_rows(conn, review_days).await?,
        keep_years: CONSENT_KEEP_YEARS,
        one_factor: only_one_factor(conn, now).await.map_err(store)?,
        method_waiting: method_waiting(conn, now).await.map_err(store)?,
    }
    .render()
    .map_err(store)
}

/// The settings page with no notice, its forms carrying `csrf`. Only tests call this; the server
/// uses [`owner_settings_page_with`] (LIC-002).
///
/// # Errors
/// [`OwnerToolError::Database`] for a failed read or render.
pub async fn owner_settings_page(
    conn: &mut PgConnection,
    csrf: &str,
) -> Result<String, OwnerToolError> {
    owner_settings_page_with(conn, csrf, None).await
}

/// LIC-002, CON-035, PICK-048: the owner settings page with the on-screen confirmation of
/// the change just made, if any: the category switches, the opt-out form, the Stripe-answer form
/// and the newest filed answer, and the safety voice call switch (CALL-019).
///
/// # Errors
/// [`OwnerToolError::Database`] for a failed read or render.
pub async fn owner_settings_page_with(
    conn: &mut PgConnection,
    csrf: &str,
    done: Option<SettingsNotice>,
) -> Result<String, OwnerToolError> {
    let error = done.and_then(SettingsNotice::control);
    settings_page(conn, csrf, done, (error, Kept::default())).await
}

/// A11Y-030, CON-035, PICK-048: the owner settings page after a refused opt-out or
/// Stripe-answer filing: "Error: " in the title, a focused summary linking the field `error`
/// names, the message by it and every typed value kept. Nothing here is logged.
///
/// # Errors
/// [`OwnerToolError::Database`] for a failed read or render.
pub async fn owner_settings_page_refused(
    conn: &mut PgConnection,
    csrf: &str,
    error: &SettingsError,
) -> Result<String, OwnerToolError> {
    let shown = (error.field.id(), error.field.line());
    settings_page(conn, csrf, None, (Some(shown), error.kept())).await
}

/// LIC-002: one switch row per offered category.
async fn category_rows(conn: &mut PgConnection) -> Result<Vec<SwitchRow>, OwnerToolError> {
    let list = category_list(conn).await.map_err(store)?;
    Ok(list
        .categories
        .into_iter()
        .map(|c| SwitchRow {
            change: "category",
            label: c.name,
            target: c.code,
            on: c.enabled,
        })
        .collect())
}

/// The settings page with `done`'s line, or the refusal `error` (control ID and message) and the
/// `kept` values (LIC-002, CON-035, PICK-048, A11Y-030).
pub(super) async fn settings_page(
    conn: &mut PgConnection,
    csrf: &str,
    done: Option<SettingsNotice>,
    (error, kept): (Option<(&'static str, &'static str)>, Kept),
) -> Result<String, OwnerToolError> {
    let stripe = latest_stripe_answer(conn).await.map_err(store)?;
    let safety = safety_approval(conn).await.map_err(store)?;
    let spanish = spanish_switch(conn).await.map_err(store)?;
    let versions = spanish_template_versions().map_err(store)?;
    let categories = category_rows(conn).await?;
    let mut kept = kept;
    if !kept.reviewed {
        kept.spanish.versions = versions
            .iter()
            .map(|(id, version)| format!("{id} {}", grouped(version)))
            .collect::<Vec<_>>()
            .join("\n");
    }
    SettingsView {
        away_date: away::saved_date(conn).await?,
        csrf,
        notice: done.filter(|d| !d.refused()).map(SettingsNotice::line),
        error,
        kept,
        safety_route: OWNER_SAFETY_CALL_ROUTE,
        safety: safety.map(|a| (a.date.strftime("%B %-d, %Y").to_string(), a.reference)),
        unmet: done.map(SettingsNotice::unmet).unwrap_or_default(),
        spanish_route: OWNER_SPANISH_ROUTE,
        spanish: spanish.in_force().map(SpanishRow::of),
        spanish_missing: done
            .map(SettingsNotice::spanish_missing)
            .unwrap_or_default(),
        spanish_versions: versions
            .into_iter()
            .map(|(id, v)| (id.split('_').map(str::to_owned).collect(), grouped(&v)))
            .collect(),
        business: BusinessView::read(conn).await?,
        opt_out_route: OWNER_OPT_OUT_ROUTE,
        stripe_route: OWNER_STRIPE_ANSWER_ROUTE,
        stripe: stripe.map(|a| StripeRow {
            answered_on: a.answered_on,
            reference: a.reference,
            allows: a.allows,
            filed: arizona(a.filed_at),
        }),
        category_route: OWNER_CATEGORY_ROUTE,
        step_up_route: OWNER_STEP_UP_ROUTE,
        home_route: OWNER_HOME_ROUTE,
        categories,
    }
    .render()
    .map_err(store)
}

// --- Refunds and disputes -----------------------------------------------------------------------
// A refund goes through `request_refund`, which blocks a disputed charge. Dispute evidence is sent
// in Stripe by hand; this page only records that it was. Another pick's dispute is refused.
