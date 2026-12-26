//! The public face of `laftly-picks`: everything other crates may call (D-481).
//!
//! T054: [`send_code`] and [`check_code`] are the page pick's Verify code (PICK-013, PICK-014,
//! PICK-055); [`text_pick`] handles a "<number> YES" text inside `intake`'s transaction (PICK-015,
//! PICK-016, PICK-031, PICK-032, PICK-036); [`withdraw_paused`] withdraws a paused job's waiting
//! pick (CON-029); [`terms_line_sent`] and [`record_terms_line`] read and write the PICK-016 Terms
//! line record, keyed by [`template_version`]; [`terms_line`] is the assent line a text pick accepts.
//!
//! T062: [`run_card_fix_notice`] turns `payments`' card-fix event into the business's notice
//! (FEE-020, D-492); T068: [`run_receipt_notice`] turns its receipt event into the receipt email
//! request (FEE-031).
//!
//! T063: [`run_pick_notice`] queues the pick notice (PICK-037); [`notice_sent`] starts the Confirm
//! window from the notice's real send and [`run_confirm_ends`] ends it (PICK-019);
//! [`check_at_pick`] and [`check_at_confirm`] are the license and account re-checks (PICK-020);
//! [`fee_line`] the recurring fee line (PICK-034); [`read_business_word`] and [`business_reply`]
//! the answer to a business's YES or CONFIRM text (PICK-033, PICK-035).
//!
//! T190: [`hold`] and [`hold_allowed`] (PICK-043), [`away_until`], [`away_for`] and
//! [`window_start`] (BIZ-034), [`emergency_plan`] and [`emergency_fix_by`] (PICK-044), and
//! [`read_time_word`] for HOLD, ESPERA, AWAY and AUSENTE texts, with [`WindowRules`] lengths.
//!
//! T197: [`reminders`] and [`emergency_reminders`] time the Confirm reminders, sent once through
//! [`claim_reminder`] with [`reminder_lines`]; [`bounce_grace`] and [`extend_once`] extend a window
//! once (PICK-019, PICK-037, PICK-043); [`lapse_plan`] and [`lapse_text`] are the PICK-046 text;
//! [`owner_told`] and [`member_confirmed_line`] the BIZ-033 email; [`window_open`] the Confirm edge.
//! T150: [`emergency_pick_plan`] sends an emergency pick at night only to people with "Emergency
//! emails at any hour" on, under [`emergency_pick_subject`] (PICK-044, BIZ-037, CARD-021).
//!
//! T069: [`release`] shows a proven pick's details in the portal once and queues the
//! [`release_notice`] (PICK-022 to PICK-024, PRIV-005, BIZ-014); [`plan_release`] is its pure rule
//! (INT-029).
//!
//! T253: [`released_view`] shows a released pick's details again to its signed-in business owner
//! or "Confirm and billing" member, read from the vault at each view and stored nowhere; [`may_view`]
//! is its pure rule (PICK-024, PRIV-005, D-1739).
//!
//! T246: [`page_pick`] stores the quote page's pick on the text pick's core (PICK-012, PICK-032,
//! PICK-045); [`send_page_code`] and [`check_page_code`] send and check its Verify code to the
//! homeowner's vaulted phone, which they read themselves (PICK-013, PRIV-003, D-1516).
//!
//! T070: [`lost_notices`] queues the loss notice to every other quoter once the pick is paid or
//! free, worded by [`compare`] and [`loss_template`] (PICK-026, PICK-038); [`no_longer_active`]
//! and [`refused_after_confirm`] send "This job is no longer active." once; [`live_pick_reply`]
//! answers a business asking about its live pick (PICK-027).
//!
//! T095: [`code_route`] and [`send_email_code`]/[`check_email_code`] send and check the pick code
//! by email to a [`ConversationEmail`] when texting is off (PICK-029); [`opted_out_yes`] takes an
//! opted-out homeowner's "<number> YES" with no text back (PICK-030).
//!
//! T157: [`choose_backup`] stores the backup asked for on the pick review step, [`bind_backup`]
//! binds it to the pick after her code passed and [`backup_changed`] says a change needs one;
//! [`backup_choice`]
//! moves an ended pick to it at once ([`Backup`], [`backup_target`]), and [`lapse`] and
//! [`refused_at_confirm`] call it on a lapse and a refused Confirm; [`backup_text`] is her text
//! (PICK-020, PICK-046, PICK-047, D-400).
//!
//! T191: [`decide_at_96_hours`] refunds through `payments` and closes the job (FEE-022, JOB-027);
//! [`missed_call_text`] and [`queue_reminders`] send TXT-030 and TXT-026; [`no_call_at_72_hours`]
//! returns a call-contact job (JOB-013); [`dispute_auto_submit`] (FEE-050) and [`fraud_warning`]
//! (FEE-052).
//! T281: [`run_unreachable_step`] runs those steps from the queue ([`UNREACHABLE_STEP_KIND`],
//! [`schedule_steps`] at the release, [`step_task`] for T271 and T277) and [`run_fraud_warning`]
//! runs `payments`' `picks.fraud_warning` task (D-1845).
//!
//! T209: [`auto_confirm`] makes the PICK-048 off-session charge for a pick proven by a Verify code
//! or a portal session ([`PickProof`]) of a ticked quote, by the pure [`auto_confirm_plan`], or
//! voids the tick with its [`AUTO_CONFIRM_VOID_KIND`] event (PICK-048, PICK-056).
//!
//! T266: [`record_contact_choice`] stores the PICK-018 choice with the page pick and
//! [`contact_choice`] answers the release ([`ContactChoice`], D-1761).
//! T214: [`tick_share`], [`share_ticked`] and [`bind_share`] log the PICK-049 share box;
//! [`cant_take_job`] and [`cant_take`] end a pick at once with no fee, [`cant_take_link`] is its
//! page (PICK-050).
//!
//! T330: [`run_pick_withdrawn`] tells the business its waiting pick was withdrawn, once per pick,
//! with [`WITHDRAWN_TEMPLATE`] (PICK-032, CON-029).
//!
//! T228: [`waiting_picks_of`] and [`end_for_leaving`] end a leaving business's waiting picks with
//! no fee and move each to the homeowner's backup (BIZ-051, PICK-047).

pub use crate::address_wait_check::awaiting_address;
pub use crate::aftermath::{
    Comparison, INACTIVE_TEMPLATE, LIVE_PICK_TEMPLATE, LOST_HIGHER_TEMPLATE, LOST_LOWER_TEMPLATE,
    LOST_OTHER_TYPE_TEMPLATE, LOST_SAME_TEMPLATE, LOST_SEVERAL_HIGHER_TEMPLATE,
    LOST_SEVERAL_LOWER_TEMPLATE, LOST_SEVERAL_SAME_TEMPLATE, LOST_TEMPLATE, LiveReply,
    LossSettings, compare, live_pick_reply, loss_template, lost_notices, no_longer_active,
    refused_after_confirm, run_final_status,
};
pub use crate::auto_confirm::{
    AUTO_CONFIRM_VOID_KIND, AutoConfirmed, AutoFacts, AutoPlan, PickProof, Skip, Void, WaiverFacts,
    auto_confirm, auto_confirm_plan,
};
pub use crate::backup_choice::{
    Backup, Browser, Wanted, ask_backup, backup_changed, backup_choice, backup_target, backup_text,
    bind_backup, choose_backup, store_backup,
};
pub use crate::business_left::{end_for_leaving, lock_waiting_picks_on, waiting_picks_of};
pub use crate::business_numbers::{PickNumbers, connections, pick_numbers};
pub use crate::cant_take::end_for_fee_terms;
pub use crate::cant_take::{cant_take, cant_take_job, cant_take_link};
pub use crate::confirm::{
    BusinessWord, ConfirmReply, ConfirmSettings, EXPIRED_TEMPLATE, FEE_REPLY_TEMPLATE, FeeBasis,
    LicenseAtPick, PICK_NOTICE_EMERGENCY_TEMPLATE, PICK_NOTICE_TEMPLATE, Refusal, StoredFacts,
    WINDOW_KEY, business_reply, check_at_confirm, check_at_pick, confirm_by, fee_line,
    license_at_pick, read_business_word,
};
pub use crate::confirm::{EmailOutcome, bounce_grace, refused_at_confirm};
pub use crate::confirm::{
    EmergencyPlan, HoldAsk, NightLine, TimeRefusal, TimeWord, WindowRules, away_for, away_until,
    emergency_fix_by, emergency_plan, hold, hold_allowed, read_time_word, window_start,
};
pub use crate::confirm_refused::{confirm_deadline, refuse_confirm};
pub use crate::confirm_reminders::{
    Extension, LapsePlan, Reminder, claim_reminder, emergency_reminders, extend_once, lapse,
    lapse_plan, lapse_text, member_confirmed_line, owner_told, reminder_lines, reminders,
    window_open,
};
pub use crate::connect::{
    ConfirmMove, HELD_LONG, HELD_LONG_ALERT, HELD_SUCCESS_KIND, PendingEnd, confirm_move,
    end_pending, payment_returned, run_payment_returned,
};
pub use crate::contact_choice::{ContactChoice, contact_choice, record_contact_choice};
pub use crate::contact_records::contact_has_pick;
pub use crate::digest_counts::{NoShow, no_shows};
pub use crate::dispute_steps::run_dispute_opened;
pub use crate::email_code::{
    CodeRoute, ConversationEmail, EmailFrom, OptedOutYes, Texting, check_email_code, code_route,
    conversation_address, opted_out_yes, send_email_code,
};
pub use crate::emergency_emails::{EmergencyPick, emergency_pick_plan, emergency_pick_subject};
pub use crate::fee_shown::{FeeSetBy, FeeShown, fee_shown};
pub use crate::final_status_end::end_for_final;
pub use crate::flag_inputs::{lapsed_businesses, picked_jobs, wins};
pub use crate::handlers::{
    CONFIRM_ENDS_KIND, notice_sent, run_confirm_ends, run_confirm_ends_at, run_pick_notice,
};
pub use crate::handlers::{HOLD_END_TEMPLATE, hold_ask, hold_pick};
pub use crate::missed_cards_run::{
    MISSED_CARDS_EMAIL_KIND, MISSED_CARDS_TEMPLATE, MissedCardsParts, run_missed_cards_email,
    schedule_missed_cards,
};
pub use crate::models::PicksError;
pub use crate::money_notices::{
    BUSINESS_NOTICE_KIND, CARD_APPROVAL_TEMPLATE, CARD_FIX_TEMPLATE, RECEIPT_NO_RECIPIENT_ALERT,
    run_card_fix_notice, run_receipt_notice,
};
pub use crate::open_cards_email::{
    ComposedEmail, OpenCard, WaitingPick, chosen_minutes, missed_cards_line, open_cards_email,
};
pub use crate::open_cards_run::{
    DigestLink, OPEN_CARDS_EMAIL_KIND, OPEN_CARDS_TEMPLATE, OpenCardsLinks, OpenCardsParts,
    run_open_cards_email, schedule_open_cards,
};
pub use crate::pick_ended::PICK_LAPSED_TEMPLATE;
pub use crate::pick_ended::PICK_MOVED_TEMPLATE;
pub use crate::pick_ended::ended_businesses;
pub use crate::pick_ended::run_pick_ended;
pub use crate::pick_ended::{find_pick_business, pick_business};
pub use crate::pick_withdrawn::{WITHDRAWN_TEMPLATE, run_pick_withdrawn};
pub use crate::release::WHOS_CALLING_FAILED_ALERT;
pub use crate::release::claim_still_open;
pub use crate::release::is_released;
pub use crate::release::{
    ADDRESS_NEEDED_KIND, EMAIL_CHOSEN_FIELDS, RELEASE_FIELDS, RELEASE_LINE_FAILED_ALERT,
    RELEASE_NO_RECIPIENT_ALERT, RELEASE_TEMPLATE, RELEASE_TEXT_TEMPLATE, ReleaseFacts, ReleaseStep,
    ReleaseView, Released, check_ins_at_release, plan_release, release, release_notice,
};
pub use crate::release_resend::{
    RELEASE_RESEND_ACTION, ResendPress, Resent, resend_key, resend_release,
};
pub use crate::released_view::{Seat, ViewAnswer, ViewFacts, may_view, released_view};
pub use crate::reminder_run::{CONFIRM_REMINDER_KIND, run_confirm_reminder_at};
pub use crate::scorecard_inputs::{
    confirmed_share, diagnostic_share, picked_requests, picks_per_business,
};
pub use crate::service::FEE_FACTS_ALERT;
pub use crate::service::PACKAGE_TEMPLATE;
pub use crate::service::bound_pick;
pub use crate::service::page_pick_tier;
pub use crate::service::{
    CONFIRMED_TEMPLATE, CodeCheck, CodeSent, CodeTo, DONE_TEMPLATE, NO_QUOTE_TEMPLATE,
    NONE_TEMPLATE, PICK_MADE_KIND, PICK_WITHDRAWN_KIND, PageCodeKeys, PagePick, TERMS_TEMPLATE,
    TextPickDone, TextPickIn, VERIFY_CAP_ALERT, WAITING_TEMPLATE, WHICH_TEMPLATE, check_code,
    check_page_code, page_code_channel, page_pick, record_terms_line, send_code, send_page_code,
    template_version, terms_line, terms_line_sent, text_pick, waiting_quote, withdraw_paused,
};
pub use crate::service::{ChosenTier, TierPick};
pub use crate::service::{page_pick_done_waiting, queue_page_pick_done};
pub use crate::settle::{
    ACCEPTED_QUOTE_KIND, AcceptedPick, LINE_RETRY_KIND, Settled, accepted_pick, calling_release,
    retry_line, settle, settle_at,
};
pub use crate::settled_pick::{SettledPick, settled_pick, settled_picks};
pub use crate::share_consent::{bind_share, share_ticked, tick_share};
pub use crate::unreachable_refund::{
    AtNinetySix, DECISION_TEMPLATES, MISSED_CALL_TEMPLATE, REMINDER_EMAIL_TEMPLATE,
    REMINDER_TEMPLATE, REMINDERS_AFTER, ReleasedPick, UNREACHABLE_CLOSED_TEMPLATE, auto_submits,
    call_record, decide_at_96_hours, decision_template, dispute_auto_submit, fraud_warning,
    missed_call_at, missed_call_text, no_call_at_72_hours, queue_reminders, reminder_template,
    reminder_times, send_at,
};
pub use crate::unreachable_steps::{
    EMAILED_NO_ACTION, EMAILED_QUESTION_TEMPLATE, EMAILED_YES_ACTION, NOTICE_QUEUED_ACTION,
    RELEASE_STEPS, RERUN_AFTER, Step, StepParts, UNREACHABLE_STEP_KIND, run_fraud_warning,
    run_unreachable_step, run_unreachable_step_consented, run_unreachable_step_in, schedule_steps,
    step_task,
};

/// The pure pick rules, for other crates and property tests.
pub mod rules {
    pub use crate::rules::{
        CALL_QUIET_FROM, CALL_QUIET_UNTIL, CALLS_PER_NUMBER, CODE_TRIES, CODE_VALID, COOLDOWN,
        CodeRow, CodeState, CodeVia, JobView, PickCode, Plan, SENDS_PER_JOB, SENDS_PER_NUMBER,
        SendAsk, SendCounts, SendRefused, Stage, TextPick, code_state, parse_code, plan_text_pick,
        read_text_pick, send_allowed,
    };
    /// Every pick status.
    pub use crate::status::PickStatus;
    /// Whether a released pick's status still shows its details (D-1739).
    pub use crate::status::shows_release;
    /// A job status's text-pick stage; its Ready and Waiting equal `JobStatus::takes_pick`
    /// (TD-PICK-45, D-1516).
    pub use crate::status::stage;
}
pub use crate::press_end::end_intent_if_ended;
