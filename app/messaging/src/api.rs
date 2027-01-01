//! Lists everything other crates may call in `laftly-messaging`.
//!
//! Other crates never reach past this file. In order of use: the text templates and quiet hours;
//! the outbox and its sender; the suppression list and the opt-out, START and HELP replies; the
//! email outbox and each kind of email; the switches that turn each line or Spanish on; the
//! provider's webhooks; the message log with its deletions; and the figures for the owner's pages.
//! Send a homeowner text only through the outbox, so the suppression list is always checked. `send`
//! is here for tests only: it checks neither that list nor quiet hours.
//! Requirements: BIZ-044, BIZ-045, CARD-022, CON-008 to CON-016, CON-017, CON-018, CON-022 to
//! CON-024, CON-030, CON-033, CON-035, OPS-037, OPS-038, PICK-042, PICK-054, QH-001, QH-006,
//! SEC-028, TXT-009, TXT-011, TXT-012, TXT-013, TXT-014, TXT-015, TXT-018, TXT-019, TXT-020,
//! TXT-021 to TXT-024.

pub use crate::accepted_quote_email::{
    ACCEPTED_QUOTE_TEMPLATE, AcceptedQuoteFacts, AcceptedQuoteSender, queue_accepted_quote,
    render_accepted_quote,
};
pub use crate::alert_contact::alert_contact;
pub use crate::alert_emails::{
    ALERT_ADDRESS, ALERT_EMAIL_TEMPLATE, ALERT_PUSH_KIND, AlertEmailSender, DAYTIME_EMAIL_TEMPLATE,
    EmailLimits, HOURLY_CHECKS_KIND, OWNER_ALERT_CALL_KIND, alert_lines, check_email_use,
    daytime_lines, ensure_alert_push, ensure_hourly_checks, push_alerts, push_daytime,
    register_alert_emails, schedule_alert_push, schedule_hourly_checks,
};
pub use crate::business_eligibility::{
    BUSINESS_ELIGIBILITY_ACTION, BusinessEligibility, business_eligibility,
    file_business_eligibility,
};
pub use crate::business_notices::{
    BUSINESS_NOTICE_KIND, JOB_CARD_TEMPLATE, LINK_LIFE, NoticeOutcome, NoticeSender, NoticeWorker,
    PickEmail, PickEmailAsk, SIGN_IN_URL, SendChecks, business_notice, card_notices_accepted,
    held_until, run_business_notice, sign_in_link,
};
pub use crate::checkin_email::{
    CHECK_IN_ANSWERS, CHECK_IN_DAYS, CHECK_IN_EMAIL_TEMPLATE, CHECK_IN_PREFIX, CheckInFacts,
    CheckInSender, answer_label, check_in_code, parse_check_in_code, queue_check_in_email,
    render_check_in,
};
pub use crate::consent_alerts::{
    BUSINESS_ALERT_PERCENT, BUSINESS_OPTOUT_ALERT, CONSENT_KEEP_YEARS, HOMEOWNER_ALERT_PERCENT,
    HOMEOWNER_OPTOUT_ALERT, OPTOUT_RATE_CHECK_KIND, OptOutRates, WEEK_SUBJECT, Week, WeekRate,
    alert_kind, alert_percent, check_optout_rates, register_optout_rate_check,
    schedule_optout_rate_check, weekly_optout_rates,
};
pub use crate::consent_purge::{
    DeletedLog, delete_message_log, due_numbers, purge_optout_events, quiet_optout_digests,
    try_lock_message_log, without_messages,
};
pub use crate::contact_records::contact_has_messages;
pub use crate::coverage_email::{
    COVERAGE_EMAIL_TEMPLATE, CoverageFacts, OWNER_INBOX, coverage_lines, queue_coverage_email,
    town_words, trade_subject,
};
pub use crate::email::{
    COMPLAINT_ALERT, CONVERSATION_TEMPLATES, DailyLimit, EMAIL_ACTION, EMAIL_ROW, EmailClass,
    EmailEvent, EmailSent, EmailTo, FROM, MailboxKind, NewEmail, Notice, OnDomain, PostalAddress,
    REFUSED_ALERT, Recipient, Rendered, SETUP_ALERT, Sender, UpdateChannel, WEBHOOK_GRACE,
    WEBHOOKS_SILENT_ALERT, check_webhook_silence, email_log, email_status, next_reset, queue_email,
    receive_email_event, render as render_email, reply_to, send_email, send_email_pooled,
    set_update_channel, short_name, update_channel,
};
pub use crate::email_due::{
    BATCH as EMAIL_DUE_BATCH, BusinessAddresses, DueAddress, DueBusiness, EMAIL_DUE_KIND,
    EXPIRED_ALERT, EmailDrain, GIVEN_UP_ALERT, MARKED_ALERT, OWN_RETRY, RUN_BUDGET, SELF_SENDING,
    ensure_email_due, register_email_due, run_email_due, schedule_email_due,
};
pub use crate::email_timing::{
    NewNoticeLog, NoticeEntry, NoticeKind, ProviderStatus, Sending, mark_sent, notice_log,
    record_acted, record_first_open, record_notice,
};
pub use crate::handlers::{Callback, receive_inbound, receive_status};
pub use crate::health_figures::{
    EmailFigures, NoticeTiming, PerAudience, TextFigures, email_figures, emails_sent,
    notice_timing, text_figures,
};
pub use crate::held_messages::{held_words, texts_on};
pub use crate::help_answers::{
    ANSWER_TEMPLATES, ANSWER_WINDOW, AUTO_ANSWERED_ACTION, CLOSE_ANSWER, COST_ANSWER, HelpAsked,
    HelpQuestion, JobStanding, MAX_WORDS, PERSON_ANSWER, QUOTES_ANSWER, answered_within,
    help_question, person_answer, quotes_answer,
};
pub use crate::help_requests::{
    HELP_EMAIL_TEMPLATE, HELP_NOTICE_KIND, HELP_PAGE_PATH, HelpNotice, HelpSender, help_lines,
    last_text, queue_help_notice, register_help_notices, run_help_notice, send_help_notice,
};
pub use crate::keywords::{
    HelpSettings, HelpSettingsError, Keyword, away_date, help_text, keyword, reply_to_help,
    still_away,
};
pub use crate::mailbox_code_mail::{CODE_MARK, MAILBOX_CODE_TEMPLATE, MailboxCodeSender};
pub use crate::missed_cards::{MissedSettings, MonthCards, first_of_month, missed_email_due};
pub use crate::mode::{
    EmergencyFacts, EmergencyPlan, LaunchChannel, Line, LineSendError, Lines, ModeError,
    NumberState, PAUSED_EMERGENCY_ALERT, Raised, Refusal, SendingNumber, TollFree, UpdateRoute,
    emergency_plan, raise_emergency, send_on_line, update_route,
};
pub use crate::mode_state::{
    ModeStateError, PAUSED_SAFETY_EMAIL, PAUSED_SAFETY_KIND, SafetySender, launch_channel,
    load_lines, queue_paused_safety, record_restore, record_suspension, run_paused_safety,
    set_launch_channel, switch_off, switch_on,
};
pub use crate::models::{CONSENT_TEMPLATES, EmailError, EmailLog, InboxError, OutboxError};
pub use crate::open_cards_digest::{DigestFacts, MIN_LEFT, digest_goes, listable, slot_due};
pub use crate::optout::{
    FollowUp, InboundText, ListingKey, OPTOUT_FOLLOWUP_KIND, Outcome, RevokeChannel, listed_by,
    listing_key, on_inbound_text, on_received_read, on_received_text, queue_optout_followup,
    run_optout_followup, send_checked, still_unlisted, suppress, suppress_indexed, suppress_logged,
};
pub use crate::optout_email::{
    OPTOUT_CONFIRMATION_EMAIL, OPTOUT_WROTE_AGAIN_EMAIL, OptOutEmailSender, WROTE_AGAIN_ACTION,
    WroteAgain, queue_optout_confirmation_email, queue_optout_wrote_again, render_wrote_again,
};
pub use crate::optout_link::{link_optout_events_batch, optout_event_backlog};
pub use crate::optout_records::{OptOutRecord, contact_unlisted, optout_records};
pub use crate::outbox_sender::WindowCheck;
pub use crate::outbox_sender::{
    CLOSE_TEXTS, EXPIRED_ACTION, LinePhones, NoBusiness,
    OUTCOME_UNKNOWN_ALERT as SEND_OUTCOME_UNKNOWN_ALERT, OutboxSender, PhoneUnread, SEND_DUE_KIND,
    SEND_EVERY, STALE_AFTER, ensure_send_due, expire_answered_rows, expire_job_rows,
    register_send_due, run_send_due, schedule_send_due,
};
pub use crate::outbox_sender::{UrgencyRead, UrgencySource};
pub use crate::purge::{
    BODY_DELETE_AFTER, DELETE_FAILED_ALERT as BODY_DELETE_FAILED_ALERT,
    DELETE_KIND as BODY_DELETE_KIND, SCAN_KIND as BODY_SCAN_KIND, queue_body_deletes,
    queue_contact_body_deletes_now, register_body_deletes, run_body_delete, schedule_body_scan,
};
pub use crate::quote_text_sent::{QUOTE_TEXT_TEMPLATES, QuoteTextSent, last_quote_text};
pub use crate::quote_text_sent::{pending_job_text, untold_first_quote_email};
pub use crate::receipt_email::{
    CHARGE_REPLY_TEMPLATE, RECEIPT_EMAIL_KIND, RECEIPT_TEMPLATE, ReceiptFacts, ReceiptSender,
    WHY_CHARGED_PREFIX, render_receipt, run_receipt_email,
};
pub use crate::replay_sent::{
    CLOCK_SKEW, ListedText, NO_BODY_WINDOW, ReplayError, ReplayMatch, ReplayRefusal, ReplaySent,
    ReplayWindow, confirm_not_sent, hold_for_recovery, mark_replayed_sent, replay_match,
    replay_window,
};
pub use crate::retention::{
    BODY_KEPT_FOR, CUT_KIND, LogEntry, cut_bodies, message_log, queued_consent_digest, run_cut,
    run_cut_at, schedule_cut,
};
pub use crate::retries::{
    CALL_BACK_ALERT, GaveUp, IMPORTANT_TEMPLATES, NO_RUSH_CALL_BACK, RETRY_AFTER, Reach, Step,
    TEXT_FAILED_EMAIL, Urgency, call_back_due, give_up, next_step, record_failure,
};
pub use crate::rules::{
    APP_OPT_OUT_WORDS, AreaCodes, CONFIRM_WITHIN, CONFIRMATION_TEMPLATE, Channel, Classified,
    Decision, Detected, HELP_TEMPLATE, Held, Kind, Listing, OPT_OUT_PHRASES, Outgoing,
    PROVIDER_OPT_OUT_WORDS, ProviderKeyword, QuietHoursError, RESUBSCRIBE_WORDS, Release,
    SPANISH_OPT_OUT_WORDS, classify, classify_detected, decide, detect_opt_out, may_send_to,
    plan_release, retry,
};
pub use crate::safety_timing::{SAFETY_LATE_ALERT, SAFETY_WITHIN, sent_in_time};
pub use crate::scorecard_inputs::{
    DEFERRAL_ALERT, DEFERRAL_CHECK_KIND, DEFERRAL_LIMIT_PERCENT, EmailDay, WINDOW_DAYS,
    check_deferrals, email_days, register_deferral_check, schedule_deferral_check,
};
pub use crate::send_window::{SendWindow, outside_text_area, send_window, window};
pub use crate::sender_held::{sender_drop_held, sender_hold, sender_release};
pub use crate::sender_pending::{sender_line, sender_put_pending};
pub use crate::service::{
    ANY_HOUR_TEMPLATES, Exemption, NewText, Relation, SEND_ACTION, To, delivery_status, enqueue,
    enqueue_exempt, latest_homeowner_prompt, may_text, send, sender_add, sender_business,
    sender_remove,
};
pub use crate::signin_mail::{LINK_MARK, SIGNIN_LINK_TEMPLATE, SignInLinkSender};
pub use crate::spanish_switch::{
    Missing, SPANISH_SWITCH_ACTION, SpanishChange, SpanishInForce, SpanishRecords, SpanishSwitch,
    SpanishSwitchError, missing, spanish_switch, spanish_template_versions, template_version,
    turn_spanish_off, turn_spanish_on,
};
pub use crate::status::DeliveryStatus;
pub use crate::suppression_backlog::{sender_line_backlog, suppression_backlog};
pub use crate::suppression_recovery::{
    SUPPRESSION_RECOVERY_KIND, defer_suppression, run_suppression_recovery,
};
pub use crate::suppression_rekey::{
    INDEX_VERSION_RETIRED_ACTION, RekeyError, rekey_suppression_batch, retire_index_version,
};
pub use crate::suppression_versions::{SuppressionVersionsError, check_suppression_versions};
pub use crate::templates::{
    Audience, Encoding, Language, Registry, Segments, TemplateError, Text, count_segments,
};
pub use crate::update_emails::{
    CARDS_OUT_WEB_EMAIL, DATA_REQUEST_TEMPLATE, DataLinkKind, LinkEmail, TEXT_ONLY_UPDATES,
    UPDATE_EMAIL_PREFIX, UPDATE_TEMPLATES, cards_out_email_ready, queue_cards_out_email,
    queue_data_request_link, queue_page_pick_done_email, queue_update_email, set_update_footer,
};
use laftly_core::api::database_failure;

/// Renders template `id` for a person whose wanted language is `wanted`, filling each `{name}` from
/// `values`. Spanish is used only while `spanish_conversations_on` is true (TXT-039, the owner-portal
/// setting) or the Spanish template is marked `spanish_stays_on`; a Spanish text is marked a draft
/// (TXT-003). The language is the person's own, so an owner phone in English and a team phone in
/// Spanish are rendered separately (BIZ-018, TXT-002).
///
/// Spanish is used only when the caller says Spanish conversations are on for this text;
/// some safety and opt-out texts stay in Spanish even when they are off. The caller
/// passes every value the template names: a missing one is an error, never a blank in the
/// text.
///
/// # Errors
///
/// [`TemplateError::Unknown`] for an ID not in the registry, [`TemplateError::MissingValue`] when a
/// placeholder has no value, [`TemplateError::Invalid`] if the compiled-in files are broken.
pub fn render(
    id: &str,
    wanted: Language,
    spanish_conversations_on: bool,
    values: &[(&str, &str)],
) -> Result<Text, TemplateError> {
    Registry::embedded()?.render(id, wanted, spanish_conversations_on, values)
}

/// Used only by tests. Every template ID in the compiled-in registry, sorted (TXT-001).
///
/// Used only by tests, to check that no template is left without a sender or a purpose.
/// It reads the registry built into the program, so it can't fail in a release that
/// passed its tests.
///
/// # Errors
///
/// [`TemplateError::Invalid`] if the compiled-in files are broken.
pub fn template_ids() -> Result<Vec<String>, TemplateError> {
    Ok(Registry::embedded()?.ids())
}

/// `email_layout.html` with one paragraph per line: a business account email.
#[derive(askama::Template)]
#[template(
    ext = "html",
    source = r#"{% extends "email_layout.html" %}{% block content %}
{% for line in lines %}<p>{{ line }}</p>
{% endfor %}{% endblock %}"#
)]
struct AccountView<'a> {
    lang: &'a str,
    subject: &'a str,
    lines: &'a [String],
    why: &'a str,
    manage_url: &'a str,
    manage_label: &'a str,
    legal: &'a str,
    postal: &'a str,
}

/// CON-020, BIZ-017, SEC-018, SEC-028: queues one business account email, `lines`
/// as paragraphs under `subject` in the shared layout with the business footer and the checked
/// `postal` line, keyed by `template_id`, the `mailbox` ID and the sorted `subject_ids`; a repeat
/// stores nothing. Returns the row ID and whether this call created it; [`send_email`] sends it.
///
/// Every business account email goes through here, so all of them share one layout, one
/// sender and one kind of key. The why-line in the footer says it is an account notice.
///
/// # Errors
///
/// [`EmailError::PostalAddress`], [`EmailError::Template`] or [`EmailError::Database`].
pub async fn queue_account_email(
    db: &mut sqlx::PgConnection,
    keys: (&secrecy::SecretString, (&str, MailboxKind)),
    ids: (&str, sqlx::types::Uuid, &[sqlx::types::Uuid]),
    words: (&str, &[String]),
    now: jiff::Timestamp,
) -> Result<(sqlx::types::Uuid, bool), EmailError> {
    queue_account_email_in(db, Language::En, keys, ids, words, now).await
}

/// BIZ-018: [`queue_account_email`] for a person whose words are in `language`: the page language, the
/// footer and the legal line are in it too, so a screen reader reads the whole email in one voice.
/// The key is the same in either language, so a repeat still stores nothing.
///
/// # Errors
///
/// As [`queue_account_email`].
pub async fn queue_account_email_in(
    db: &mut sqlx::PgConnection,
    language: Language,
    (secret, (postal, kind)): (&secrecy::SecretString, (&str, MailboxKind)),
    (template_id, mailbox, subject_ids): (&str, sqlx::types::Uuid, &[sqlx::types::Uuid]),
    (subject, lines): (&str, &[String]),
    now: jiff::Timestamp,
) -> Result<(sqlx::types::Uuid, bool), EmailError> {
    use askama::Template;
    PostalAddress::new(postal, kind)?;
    let (why, manage_label) = crate::email::footer_lines(Audience::Business, language);
    let (portal, legal) = (
        OnDomain("/b").to_string(),
        crate::email::legal_name(language),
    );
    let view = AccountView {
        lang: match language {
            Language::En => "en",
            Language::Es => "es",
        },
        subject,
        lines,
        why: &why,
        manage_url: &portal,
        manage_label,
        legal,
        postal: postal.trim(),
    };
    let html = view.render().map_err(|_| EmailError::Template)?;
    let plain = format!(
        "{}\n\n--\n{why}\n{manage_label}: {portal}\n{legal}, {}\n",
        lines.join("\n"),
        postal.trim()
    );
    let rendered = Rendered {
        subject: subject.to_owned(),
        html,
        plain,
    };
    let mut sorted = subject_ids.to_vec();
    sorted.sort_unstable();
    let parts: Vec<String> = [template_id.to_owned(), mailbox.to_string()]
        .into_iter()
        .chain(sorted.iter().map(ToString::to_string))
        .collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let key = laftly_adapters::api::IdempotencyKey::derive(secret, EMAIL_ACTION, &parts);
    let ids = (template_id, mailbox, subject_ids);
    let kind = crate::email::audience_kind(Audience::Business);
    crate::models::insert_email(db, (key.as_str(), ids, kind, false), &rendered, now).await
}

/// TXT-012: the MessageSid and arrival time of inbox row `id`, if it exists, for
/// the bounded retry of a text a module error stopped. The inbox holds no words (PRIV-002).
///
/// # Errors
///
/// [`InboxError::Database`].
pub async fn inbox_message(
    db: &mut sqlx::PgConnection,
    id: sqlx::types::Uuid,
) -> Result<Option<(String, jiff::Timestamp)>, InboxError> {
    let row = sqlx::query!(
        "SELECT message_sid, received_at FROM messaging.inbox WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(InboxError::Database))?;
    Ok(row.map(|r| (r.message_sid, r.received_at.to_jiff())))
}

/// TXT-012: the ID and MessageSid of every inbox row that arrived after `after`,
/// newest first, at most `limit`, so the retry can ask whether its sender wrote again since.
///
/// # Errors
///
/// [`InboxError::Database`].
pub async fn inbox_after(
    db: &mut sqlx::PgConnection,
    after: jiff::Timestamp,
    limit: i64,
) -> Result<Vec<(sqlx::types::Uuid, String)>, InboxError> {
    use jiff_sqlx::ToSqlx as _;
    let rows = sqlx::query!(
        "SELECT id, message_sid FROM messaging.inbox WHERE received_at > $1 \
         ORDER BY received_at DESC, id LIMIT $2",
        after.to_sqlx() as _,
        limit
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(InboxError::Database))?;
    Ok(rows.into_iter().map(|r| (r.id, r.message_sid)).collect())
}

/// CON-028, PRIV-004: whether homeowner `contact` has an email on file, read under
/// `messaging`'s send grant and dropped at once, so a module above can store an email "only when
/// one is on file" without seeing the address. Call it outside a transaction (the vault refuses a
/// read inside one).
///
/// # Errors
///
/// [`EmailError::AddressUnread`] when the contact cannot be read, [`EmailError::NoAddress`] when it
/// does not exist; the caller retries.
pub async fn homeowner_has_email(
    db: &mut sqlx::PgConnection,
    vault: &laftly_privacy::api::Vault,
    contact: sqlx::types::Uuid,
) -> Result<bool, EmailError> {
    crate::email::homeowner_email(db, vault, contact)
        .await
        .map(|email| email.is_some())
}

/// BIZ-040, SEC-024: the mailbox ID of every business email neither sent
/// nor dropped and queued within the 7 days before `now`, so the contact sweep keeps the address
/// it goes to (an old address must still get its change notice and a bounce must still find its
/// mailbox); a row stuck in `sending` keeps no address past that week. IDs only, each once.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn unsent_business_mailboxes(
    db: &mut sqlx::PgConnection,
    now: jiff::Timestamp,
) -> Result<Vec<sqlx::types::Uuid>, EmailError> {
    use jiff_sqlx::ToSqlx;
    let week = now
        .checked_sub(jiff::SignedDuration::from_hours(7 * 24))
        .map_err(|_| EmailError::Database)?;
    sqlx::query_scalar!(
        "SELECT DISTINCT recipient_id FROM messaging.email_outbox WHERE recipient_kind = 'business' \
         AND status NOT IN ('sent', 'dropped') AND queued_at > $1::timestamptz",
        week.to_sqlx() as _
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(EmailError::Database))
}

pub use crate::purge::recover_body_delete_alerts;

/// TXT-012, TD-TXT-32: live texts share admission while retries require exclusive access.
#[derive(Clone, Copy)]
pub enum InboundDelivery {
    /// An inbound webhook, which may race another first delivery.
    Webhook,
    /// A retry that must recheck newer committed messages before applying intake.
    Retry,
}

/// TXT-012: serialize retries with webhooks for the sender
/// through the caller's transaction. Use every active blind index in stable
/// order and a separate namespace from opt-out locks. Invalid senders continue
/// to the normal refusal path so the inbox and retry evidence are preserved.
///
/// # Errors
/// [`InboxError::Database`] when the indexes or lock are unavailable.
pub async fn lock_inbound_sender(
    db: &mut sqlx::PgConnection,
    vault: &laftly_privacy::api::Vault,
    delivery: InboundDelivery,
    from: &str,
) -> Result<(), InboxError> {
    let digests = match crate::optout::digests(vault, from) {
        Ok(digests) => digests,
        Err(OutboxError::BadPhone) => return Ok(()),
        Err(_) => return Err(InboxError::Database),
    };
    let mut keys: Vec<_> = digests.into_iter().map(|(_, key)| key).collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        match delivery {
            InboundDelivery::Webhook => sqlx::query!(
                    "SELECT pg_advisory_xact_lock_shared(hashtextextended(encode($1::bytea, 'hex'), 14142))",
                    &key[..]
                )
                .execute(&mut *db)
                .await,
            InboundDelivery::Retry => sqlx::query!(
                    "SELECT pg_advisory_xact_lock(hashtextextended(encode($1::bytea, 'hex'), 14142))",
                    &key[..]
                )
                .execute(&mut *db)
                .await,
        }
        .map_err(database_failure(InboxError::Database))?;
    }
    Ok(())
}

/// Recovery of a final callback received before its text was marked sent.
pub use crate::handlers::{DELIVERY_REFRESH_KIND, run_delivery_refresh};

/// The recorded state of a missed-call notice, including the email copy (BIZ-035).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeDelivery {
    /// Neither channel has a notice for this pick.
    Absent,
    /// Waiting for a send or an answer from the provider.
    Pending,
    /// At least one channel sent it with no reported failure.
    Sent,
    /// All recorded attempts failed.
    Failed,
}

/// BIZ-035, TXT-030. Check only the notice to this recipient for this pick.
/// An email can replace the text directly or follow a failed outbox row.
/// Return no message content, provider IDs or addresses.
///
/// # Errors
/// [`OutboxError::Database`] when the delivery records cannot be read.
pub async fn notice_delivery(
    db: &mut sqlx::PgConnection,
    recipient: sqlx::types::Uuid,
    pick: sqlx::types::Uuid,
    template: &str,
) -> Result<NoticeDelivery, OutboxError> {
    let rank = sqlx::query_scalar!(
        r#"WITH texts AS (
             SELECT id, status, provider_sid FROM messaging.outbox
             WHERE recipient_id = $1 AND $2 = ANY(subject_ids) AND template_id = $3
           ), attempts AS (
             SELECT CASE WHEN status IN ('blocked','failed','expired') OR EXISTS (
               SELECT 1 FROM messaging.delivery_event d WHERE d.provider_sid = t.provider_sid
               AND d.status IN ('failed', 'undelivered')) THEN 1
               WHEN status = 'sent' THEN 3 ELSE 2 END AS rank FROM texts t
             UNION ALL
             SELECT CASE WHEN status = 'dropped' OR EXISTS (
               SELECT 1 FROM messaging.email_event v WHERE v.provider_id = e.provider_id
               AND v.kind IN ('email.bounced','email.failed','email.suppressed')) THEN 1
               WHEN status = 'sent' THEN 3 ELSE 2 END FROM messaging.email_outbox e
             WHERE recipient_id = $1 AND (
               ($2 = ANY(subject_ids) AND template_id IN ($3, 'update.' || $3))
               OR (template_id = $4 AND EXISTS (SELECT 1 FROM texts t WHERE t.id = ANY(e.subject_ids))))
           ) SELECT max(rank) AS "rank?" FROM attempts"#,
        recipient, pick, template, crate::retries::TEXT_FAILED_EMAIL
    ).fetch_one(db).await.map_err(database_failure(OutboxError::Database))?;
    Ok(match rank {
        Some(3) => NoticeDelivery::Sent,
        Some(2) => NoticeDelivery::Pending,
        Some(_) => NoticeDelivery::Failed,
        None => NoticeDelivery::Absent,
    })
}
