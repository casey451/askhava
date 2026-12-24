//! The public face of `laftly-businesses`: everything other crates may call (D-481).
//!
//! The business account and its status moves (BIZ-009, BIZ-003, BIZ-016), the towns and the
//! job-type checklist within the license (BIZ-004, BIZ-010), the overflow switch, the Spanish
//! tick, the business-reported insurance answer and the after-hours tick (BIZ-005 to BIZ-008), and
//! the night count for INT-033 (D-491); the self-pause and own quiet times (BIZ-010, D-085); team
//! members with their roles, the main and staff phones kept in `messaging`'s sender directory, and
//! `notice_addresses` (BIZ-023, CALL-012, D-491, D-492); sign-up, the identity chain and activation,
//! the About us screen and the business terms acceptance (BIZ-001 to BIZ-003, BIZ-016, BIZ-019 to
//! BIZ-022, BIZ-053, FEE-011, TERMS-016, TERMS-033; T081); the sign-up screens' records: the
//! masked record contact, the "That number is old" wait and resume, the review target, the fee
//! summary, the trade count and the launch notice's sent-once claim (BIZ-024, BIZ-026, BIZ-027,
//! BIZ-030, BIZ-031; T193); the E-SIGN consent box and records, the welcome request and gate, the
//! business STOP email request, the auto-reply rule and the recruiting-email rules (CON-019,
//! CON-020, BIZ-017, BIZ-032, BIZ-048; T082); complaints with the homeowner's reply, the business's
//! 5-day reply box, the 3-in-90-days pause and the digest listing, and the owner's email request
//! when another member links a phone (BIZ-011, BIZ-012, BIZ-029, BIZ-033; T083); the sign-up inbox check,
//! the sample card and sample pick, and each person's backup notice address, which
//! `notice_addresses` adds (BIZ-042, BIZ-043; T149); the "Emergency emails at any hour" switch,
//! its test emergency email, the after-hours tick's conditions and the covered night count
//! (BIZ-007, BIZ-037, BIZ-042, INT-033; T150); the licensing holder read, [`holding`] (LIC-019,
//! BIZ-049, CARD-001; T374); the business's own names and its checked Google and Yelp links
//! (BIZ-022, BIZ-052, PICK-041, SEC-041; T165); the public business name read for the LIST reply
//! and the who's-calling text, [`public_names`] (PICK-041, BIZ-022, TXT-031, D-2943; T316);
//! leaving and the optional BIZ-054 reason (BIZ-051, BIZ-054; T228); the sign-up read of the
//! business's own record, [`signup_record`] (BIZ-002, BIZ-016, LIC-008, LIC-011; T385, D-2954); the free first
//! win's join facts, [`join_facts`] (FEE-010, D-152, D-3779; T486); the `g` code registry,
//! [`resolve_source_code`] and [`register_source_code`] (BIZ-053, INT-047, D-6342; T977).

use std::collections::BTreeMap;

use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

pub use crate::about_us::{
    ABOUT_US_MAX, AboutUsRefusal, screen as screen_about_us, screen_public_name, set_about_us,
};
pub use crate::account_emails::{
    AccountDirectory, AccountMailer, NO_ACCOUNT_SENDER, PHONE_STOPPED_EMAIL, WELCOME_EMAIL,
    run_phone_stopped, run_welcome,
};
pub use crate::active_count::active_in_category;
pub use crate::away_busy::{
    BUSY_END_KIND, away_until, busy_until, run_busy_end, set_away, set_busy,
};
pub use crate::backup_address::{
    BACKUP_CHANGED_KIND, NoticeMailbox, backup_changed_words, confirm_backup, notice_addresses,
    notice_mailboxes, remove_backup, request_backup,
};
pub use crate::call_back_lines::call_back_lines;
pub use crate::capability::{
    Capability, CapabilityAnswers, CapabilitySaved, LARGEST_JOB_MAX_CENTS, LICENSE_CHANGE_KIND,
    LargestJob, OfferRow, Reapplied, TradeOffer, capabilities, checklist_offer, holder_offer,
    is_recurring, kept_ticks, license_change, license_change_words, offer_for, pre_ticked,
    reapply_license, save_capability, save_job_types, stored_enabled, whole_dollars,
};
pub use crate::channel_preference::{
    ChannelError, NoticeChannel, NoticeRecipient, notice_channel, notice_recipients,
    set_notice_channel,
};
pub use crate::complaint_holds::{
    COMPLAINT_HOLD_KIND, queue_complaint_holds, run_complaint_holds, run_complaint_holds_at,
};
pub use crate::complaints::{
    BOX_CLOSED_KIND, CaseyView, Complaint, ComplaintError, DIGEST_ALERT, NewComplaint, PAUSE_COUNT,
    PAUSE_WINDOW_DAYS, PHONE_LINKED_KIND, REPLY_BOX, REPLY_MAX, Recorded, ReplyFacts, SAFETY_ALERT,
    complaints, for_casey, has_safety_word, list_closed, phone_linked_line, record_complaint,
    reply, run_box_closed, run_box_closed_at,
};
pub use crate::confirm_terms::{
    BUSINESS_TERMS_DOCUMENT, ConfirmTerms, confirm_assent_line, record_confirm_terms,
};
pub use crate::consent::{
    AUTO_REPLY_TEMPLATE, CONSENT_VERSION, CONTACT_CARD_PATH, ConsentBox, ConsentChannel,
    ConsentError, PHONE_STOPPED_KIND, RecruitingEmail, WELCOME_KIND, advertisement_line,
    auto_reply_due, consent_box, consent_wording, may_get_cards, may_recruit, may_text,
    no_calls_line, phone_stopped, phone_version, record_consent, record_consent_for,
    recruiting_email, request_welcome, stop_recruiting, stopped_email_line, welcome_card_line,
    welcome_lines, welcome_sent,
};
pub use crate::contact_ids::{ContactIds, contact_ids_in_use};
pub use crate::coverage_notice::{
    BAD_COVERAGE_PAYLOAD, CoverageMailer, NO_COVERAGE_SENDER, run_coverage_notice,
};
pub use crate::deliverability_check::{
    EmailCheck, InboxAnswer, PICK_ALERT_YES_LIFE, SAMPLE_CARD_KIND, SAMPLE_PICK_KIND, email_check,
    offer_sample_pick, queue_pick_retests, record_inbox_answer, record_ok_reply, record_pick_alert,
    sample_card_words, sample_pick_words, send_sample_card, send_sample_pick,
};
pub use crate::digest_counts::{LeavingAnswer, leaving_answers, license_paused};
pub use crate::email_verification::{
    ACTED_BY_ACTION, CHANGED_KIND, CHECK_TRIES, CODE_LIFE, EmailCheckError, RETURNED_KIND,
    Returned, SOFT_SPAN_DAYS, STEP_UP_LIFE, confirm as confirm_mailbox,
    confirm_change_for as confirm_notice_change, log_notice_change, mark_returned, may_get_notices,
    record_session_step_up, record_step_up, request_change as request_notice_change, returned_line,
    returned_mailboxes, signup_mailbox, start_signup_check, step_up_record, verified_by_link,
};
pub use crate::emergency_switch::{
    AFTER_HOURS_OFF_KIND, AfterHoursTick, EMERGENCY_TEST_KIND, EMERGENCY_YES_LIFE, MISSED_IN_A_ROW,
    NightPerson, OFF_REMOVED, OFF_SUSPENDED, SwitchError, SwitchState, VISIT_WITHIN,
    after_hours_box, covered, emergency_test_words, missed_in_a_row,
    night_count as covered_night_count, night_people, queue_emergency_retests, recheck_after_hours,
    record_alert_answer, send_emergency_test, set_after_hours, set_emergency_emails,
    suspend_after_hours, switch_off_warns, switch_state, yes_current,
};
pub use crate::holding::{HANDYMAN_CATEGORY, Known, holding};
pub use crate::identity::{
    Flag, IDENTITY_CODE_TRIES, RecordContacts, Step, approve, check_code, episode_letter_code,
    letter_code, next_step, record_match, send_code, send_code_pooled, send_code_seen, settle,
};
pub use crate::join_date::{JoinFacts, join_facts};
pub use crate::leaving::{
    AskedBy, LeaveReason, OTHER_MAX, PAUSE_ASK_AFTER_DAYS, ReasonAnswer, leave, pause_ask_due,
    reason_asked, record_pause_reason, record_reason,
};
pub use crate::license_reapply::{
    BATCH as REAPPLY_BATCH, LIST_APPLIED, REAPPLY_KIND, RUN_HOUR, apply_lists, run_reapply,
    schedule_reapply,
};
pub use crate::license_standing::{
    LAG as STANDING_LAG, LICENSE_UNKNOWN_KIND, STANDING_KIND, WARNED_ACTION, apply_standing,
    run_active_check, run_standing, schedule_standing, standing_at,
};
pub use crate::links::{
    BusinessNames, CITY_LICENSE_MAX, GOOGLE_HOSTS, GOOGLE_SHAPES, GuardedOpener, LINK_MAX,
    LinkOpener, LinkRefusal, LinksError, NAME_MAX, NameRefusal, ReviewLinks, ReviewSite,
    YELP_HOSTS, YELP_SHAPES, business_names, check_links, on_site, review_links,
    save_business_name, save_review_links, screen_names,
};
pub use crate::models::{Business, BusinessesError, Insurance};
pub use crate::notice_emails::{
    NOTICE_KINDS, NoticeParts, address_changed_words, after_hours_off_words, license_unknown_words,
    phone_linked_words, returned_words, run_notice_email,
};
pub use crate::open_cards_times::{
    OpenCardsTime, OpenCardsTimes, open_cards_times, set_open_cards_times,
};
pub use crate::pest_identity::{PestIdentity, pest_identity, record_pest_match};
pub use crate::phone_approval::{
    WaitingPhone, approve_phone, phone_standing, reject_phone, waiting_phones,
};
pub use crate::problem_complaint::{
    Counted, PROBLEM_COUNTED_ACTION, PROBLEM_KINDS, count_problem, counted_jobs,
};
pub use crate::public_name::{PUBLIC_NAME_ALERT, public_names};
pub use crate::record_resume::{
    RESUME_BATCH, RESUME_BATCH_KEY, RESUME_KIND, RESUME_LAG, RESUME_ONE_KIND, ResumeParts,
    arizona_hold, queue_resumes, resume_batch, run_record_resume, run_resume_one,
    schedule_record_resume,
};
pub use crate::reply_link::{PendingPhone, is_main_phone, link_by_reply, link_pending_phone};
pub use crate::retest_run::{RETEST_HOUR, RETEST_KIND, run_retests, schedule_retests};
pub use crate::review_queue::{ReviewWaiting, needs_review_signups};
pub use crate::rules::JobTypeChoice;
pub use crate::rules::{Checks, Event, OwnHours, Widens};
pub use crate::scorecard_inputs::{
    SignupRoutes, SignupSource, complaints_for_jobs, signup_routes, signups_by_source,
};
pub use crate::service::{
    BECAME_ELIGIBLE_KIND, Ticks, apply, create, night_count, own_hours, pause_for_rule, pause_self,
    queue_eligible, resume_self, set_job_types, set_own_hours, set_ticks, set_towns,
};
pub use crate::service_area::{
    MAX_RADIUS_MILES, MIN_RADIUS_MILES, ServiceArea, ServiceAreaProblem, StoredServiceArea,
    businesses_in_towns, save_service_area, save_signup_area, service_area, service_areas,
};
pub use crate::sign_in_lines::{SignInLines, sign_in_lines};
pub use crate::signup::{
    ContactKind, EntityValues, FeeNumbers, HeardFrom, LIST_DELAY_KEY, MaskedContact,
    NUMBER_OLD_BUTTON, RECORD_UPDATED_TEMPLATE, REPEAT_FREE_DAYS, REVIEW_TARGET_KEY, RecordSeen,
    SOMEONE_ELSE_LINE, STOP_FIX_BUTTON, SignUpForm, SignedUp, SignupError, SignupSettings,
    TermsShown, accept_terms, business_statement, category_list, claim_launch_notice, fee_summary,
    fix_record_lines, hand_entity_keys, number_is_old, resume_on_new_record, review_due,
    review_target, review_target_line, review_told, sign_up, stored_category_list, trade_count,
    waiting_on_record, waitlist_line, waitlisted,
};
pub use crate::signup_record::{RecordFound, SignupRecord, signup_record};
pub use crate::signup_view::{SignupProgress, same_pending_signup, signup_progress};
/// BIZ-053, INT-047, D-6342 (T977): the `g` code registry, registered here, not in `lib.rs`.
#[path = "source_codes.rs"]
mod source_codes;
pub use crate::status::{AccountStatus, PauseReason, Refused};
pub use crate::team::{
    Acting, MEMBER_REMOVED_KIND, NoticePurpose, Roles, SenderLink, TeamError, TeamMember,
    add_member, add_owner, members, remove_member, set_roles, unlink_phone,
};
pub use crate::text_lines::{MemberTextLine, member_text_lines};
pub use crate::texting_switch::business_texting_on;
pub use crate::texting_switch::homeowner_texting_number;
pub use source_codes::{WEB_SOURCE, register_source_code, resolve_source_code};

/// SEC-038, D-480, D-5314: whether `by`, a current member of `by.business`, passed a Verify code
/// (to their verified phone, or email without a texting phone) in the portal session `session`
/// (its `portals.session` row ID) no more than [`STEP_UP_LIFE`] before `now`; a code passed in
/// another session of the same member, or bound to none, is not fresh, nor is a time after `now`
/// (T085, D-1850, T813).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn has_fresh_step_up(
    conn: &mut PgConnection,
    by: Acting,
    session: Uuid,
    now: Timestamp,
) -> Result<bool, BusinessesError> {
    let q = sqlx::query_scalar!(
        "SELECT step_up_at FROM businesses.team_member \
         WHERE id = $1 AND business_id = $2 AND removed_at IS NULL AND step_up_session = $3",
        by.member,
        by.business,
        session
    );
    let at = q
        .fetch_optional(conn)
        .await
        .map_err(|_| BusinessesError::Database)?
        .flatten()
        .map(|t| t.to_jiff());
    Ok(at.is_some_and(|at| at <= now && now.duration_since(at) <= STEP_UP_LIFE))
}

/// SEC-004, PICK-024, BIZ-051, D-1761, C06: the businesses where `mailbox` (a sign-in email's
/// opaque ID) is a current team member, in ID order, leaving out a business that left (`removed`;
/// its member rows stay until retention). Notice links (T269) and the sign-in form (T931) ask it.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn businesses_of_mailbox(
    conn: &mut PgConnection,
    mailbox: Uuid,
) -> Result<Vec<Uuid>, BusinessesError> {
    sqlx::query_scalar!(
        "SELECT m.business_id FROM businesses.team_member m \
         JOIN businesses.business b ON b.id = m.business_id AND b.status <> 'removed' \
         WHERE m.mailbox_id = $1 AND m.removed_at IS NULL ORDER BY m.business_id",
        mailbox
    )
    .fetch_all(conn)
    .await
    .map_err(|_| BusinessesError::Database)
}

/// BIZ-051, SEC-004 (T931, C06): whether `business` exists and has not left (status other than
/// `removed`); a plain read, for the session check of every business principal.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn business_not_left(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<bool, BusinessesError> {
    let found = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM businesses.business WHERE id = $1 AND status <> 'removed')",
        business
    )
    .fetch_one(conn)
    .await
    .map_err(|_| BusinessesError::Database)?;
    Ok(found.unwrap_or(false))
}

/// BIZ-051, SEC-004 (T931, C06): in the caller's transaction, share-locks `business`'s row
/// (`SELECT ... FOR SHARE`) and says whether it has not left. Leaving's status change waits on
/// the lock, and a caller waiting on a leave re-reads the committed `removed` row and gets
/// `false`, so a sign-in link or session admitted under it never outlives the leave. Lock order:
/// the business row before any `portals.login_link` row, as leaving takes it.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn lock_business_not_left(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<bool, BusinessesError> {
    Ok(locked_departure(conn, business).await? == Some(false))
}

/// BIZ-051, PICK-001: in the submission transaction, share-lock any existing
/// account before the job lock and report whether it left. Departure retains
/// the account permanently. This is a veto on a sent card, never permission
/// to use a link or a session. Those require [`lock_business_not_left`].
///
/// # Errors
///
/// [`BusinessesError::Database`] if the account cannot be read.
pub async fn locked_business_has_left(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<bool, BusinessesError> {
    Ok(locked_departure(conn, business).await? == Some(true))
}

async fn locked_departure(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<Option<bool>, BusinessesError> {
    sqlx::query_scalar!(
        r#"SELECT status = 'removed' AS "left!" FROM businesses.business WHERE id = $1 FOR SHARE"#,
        business
    )
    .fetch_optional(conn)
    .await
    .map_err(|_| BusinessesError::Database)
}

/// PICK-024, BIZ-043, PRIV-005, D-6238 (T925): in the caller's transaction, share-locks member
/// `member`'s row in `business` (`SELECT ... FOR SHARE`) and returns that current member, or `None`
/// when they are not (removed, or never on its team). A removal or role change waits on the lock,
/// so a released re-view deciding on this seat commits before it or reads the change. Lock order:
/// pick, payment (`pick_intent`), job, member; callers take it last.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn lock_member_seat(
    conn: &mut PgConnection,
    business: Uuid,
    member: Uuid,
) -> Result<Option<TeamMember>, BusinessesError> {
    let row = sqlx::query!(
        "SELECT mailbox_id, is_owner, cards_and_quotes, confirm_and_billing \
         FROM businesses.team_member \
         WHERE id = $1 AND business_id = $2 AND removed_at IS NULL FOR SHARE",
        member,
        business
    )
    .fetch_optional(conn)
    .await
    .map_err(|_| BusinessesError::Database)?;
    row.map(|r| {
        let roles = Roles::new(r.cards_and_quotes, r.confirm_and_billing);
        Ok(TeamMember {
            id: member,
            business,
            mailbox: r.mailbox_id,
            owner: r.is_owner,
            roles: roles.ok_or(BusinessesError::Database)?,
        })
    })
    .transpose()
}

/// LIC-039, D-230, D-2704 (T371): up to `limit` active businesses with an ID after `after`, by
/// ID, each with the ROC license number its latest daily check is under (one never checked is
/// skipped); the `licensing.daily_lists` run's lookups while the ROC list fails.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn active_license_numbers(
    conn: &mut PgConnection,
    after: Option<Uuid>,
    limit: u32,
) -> Result<Vec<(Uuid, String)>, BusinessesError> {
    const PAGE: i64 = 128;
    let mut cursor = after;
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let mut found = Vec::new();
    while found.len() < limit {
        let ids = sqlx::query_scalar!(
            "SELECT id FROM businesses.business WHERE status = $1 AND ($2::uuid IS NULL OR id > $2) \
             ORDER BY id LIMIT $3",
            AccountStatus::Active.code(),
            cursor as Option<Uuid>,
            PAGE,
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|_| BusinessesError::Database)?;
        let Some(&last) = ids.last() else {
            break;
        };
        // Even an entirely unchecked page advances this scan. Callers resume
        // from the last returned match, including when we stop mid-page.
        cursor = Some(last);
        let numbers = laftly_licensing::api::bound_roc_numbers(conn, &ids)
            .await
            .map_err(|_| BusinessesError::Database)?;
        found.extend(numbers.into_iter().take(limit - found.len()));
        if i64::try_from(ids.len()).is_ok_and(|count| count < PAGE) {
            break;
        }
    }
    Ok(found)
}

/// L-0223, D-7423: the sign-up's stores on a caller's transaction, and the Stripe step after it.
pub use crate::signup::{
    RecordedSignUp, check_stored_signup, record_sign_up, record_stored_signup, with_customer,
};

/// The pure status and checklist rules, for the rules bridge and other crates' property tests.
pub mod rules {
    pub use crate::rules::{
        APP_CLOSE_MINUTE, APP_OPEN_MINUTE, checklist, may_notify, may_resume_itself, towns,
    };
    pub use crate::status::next;
}

/// One business's stored record (BIZ-005 to BIZ-009).
///
/// # Errors
///
/// [`BusinessesError::UnknownBusiness`] or [`BusinessesError::Database`].
pub async fn business(db: &mut PgConnection, id: Uuid) -> Result<Business, BusinessesError> {
    crate::models::read(db, id).await
}

/// The "We speak Spanish" tick of each known business in `ids`, in one read (BIZ-006, CARD-012).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn speaks_spanish(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, bool>, BusinessesError> {
    crate::models::read_speaks_spanish(db, ids).await
}

/// The towns a business serves, sorted (BIZ-010).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn towns(db: &mut PgConnection, id: Uuid) -> Result<Vec<String>, BusinessesError> {
    crate::models::towns(db, id).await
}

/// The job types a business ticked, sorted by category then name (BIZ-004).
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn job_types(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Vec<JobTypeChoice>, BusinessesError> {
    crate::models::job_types(db, id).await
}

/// Links a phone as `team::link_phone` does (CALL-012) and, in the same transaction, queues the
/// owner's [`PHONE_LINKED_KIND`] email when the linking member is not the owner (BIZ-033, D-258,
/// D-311). A member's phone waits for the owner's `approve_phone` (T396, D-3081); the owner text
/// is T148's (D-493).
///
/// # Errors
///
/// As `team::link_phone`; [`TeamError::Database`] or `Audit` when the email request fails.
pub async fn link_phone(
    conn: &mut PgConnection,
    dir: &impl SenderLink,
    (by, main): (Acting, bool),
    number: &SecretString,
    now: Timestamp,
) -> Result<Uuid, TeamError> {
    let mut tx = conn.begin().await.map_err(|_| TeamError::Database)?;
    let line = crate::team::link_phone(&mut tx, dir, (by, main), number, now).await?;
    crate::complaints::phone_link_notice(&mut tx, by, line, now)
        .await
        .map_err(|e| match e {
            ComplaintError::Audit => TeamError::Audit,
            _ => TeamError::Database,
        })?;
    tx.commit().await.map_err(|_| TeamError::Database)?;
    Ok(line)
}

/// Changes a phone's number as `team::change_phone` does (CALL-012), at the current time, with
/// the owner email of [`change_phone_at`] (BIZ-033, D-3081, IC-95).
///
/// # Errors
///
/// As [`change_phone_at`].
pub async fn change_phone(
    conn: &mut PgConnection,
    dir: &impl SenderLink,
    (by, line): (Acting, Uuid),
    number: &SecretString,
) -> Result<(), TeamError> {
    let mut tx = conn.begin().await.map_err(|_| TeamError::Database)?;
    crate::team::change_phone(&mut tx, dir, (by, line), number).await?;
    owner_told(&mut tx, by, line, Timestamp::now()).await?;
    tx.commit().await.map_err(|_| TeamError::Database)
}

/// Changes a phone's number as `team::change_phone_at` does (CALL-012) and, in the same
/// transaction, queues a fresh owner [`PHONE_LINKED_KIND`] email for the new number when the
/// member changing it is not the owner, so the owner is told of every number they are asked to
/// approve (BIZ-033, D-3081, IC-95).
///
/// # Errors
///
/// As `team::change_phone_at`; [`TeamError::Database`] or `Audit` when the email request fails.
pub async fn change_phone_at(
    conn: &mut PgConnection,
    dir: &impl SenderLink,
    (by, line): (Acting, Uuid),
    number: &SecretString,
    now: Timestamp,
) -> Result<(), TeamError> {
    let mut tx = conn.begin().await.map_err(|_| TeamError::Database)?;
    crate::team::change_phone_at(&mut tx, dir, (by, line), number, now).await?;
    owner_told(&mut tx, by, line, now).await?;
    tx.commit().await.map_err(|_| TeamError::Database)
}

/// Queues the owner's [`PHONE_LINKED_KIND`] email for phone `line`'s current number in `tx`
/// (BIZ-033), mapping its errors to the team's.
async fn owner_told(
    tx: &mut PgConnection,
    by: Acting,
    line: Uuid,
    now: Timestamp,
) -> Result<(), TeamError> {
    crate::complaints::phone_link_notice(tx, by, line, now)
        .await
        .map(|_| ())
        .map_err(|e| match e {
            ComplaintError::Audit => TeamError::Audit,
            _ => TeamError::Database,
        })
}

pub use crate::missed_cards_switch::{missed_cards_email_on, set_missed_cards_email};
