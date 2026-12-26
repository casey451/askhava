//! The public face of `laftly-intake`: everything other crates may call (D-481).
//!
//! The first reply to a request (CON-001 to CON-004, CON-026, CON-027, CON-031): [`receive_text`]
//! opens a request with its consent text, after the 911 text on a 911-list match, and hands every
//! later reply to the conversation; its consent record and the gates on cards and texts (CON-005,
//! CON-007, CON-021); the homeowner terms acceptance at a pick (TERMS-001, TERMS-016, TERMS-033);
//! the row types of the `intake` tables (D-492, D-493); the one INT-004 911 text, sent at any hour
//! within [`SAFETY_WITHIN`] (D-436); the 911-list screen on every message, the SAFE hold, the
//! INT-037 question, "How soon?", the INT-033 night count and the emergency-or-regular choice and
//! release (INT-002 to INT-006, INT-024 to INT-026, INT-029, INT-030, INT-033, INT-037); the
//! keyword second opinion, the trade question and INT-032's two trades (AI-011, INT-012, INT-013,
//! INT-015, INT-032, T042); "Which fits best?" and its reply (INT-014, CARD-001, T183); the
//! no-reply reminder and close, the LIST reply and the call-back clock (INT-019, INT-021, INT-023,
//! TXT-031, T048); closing a job on CLOSE, the close button or a cancel-intent message, and
//! "Close which?" (JOB-018 to JOB-023, T049); an opt-out's live jobs: no status change, the CANCEL
//! pause and the CON-028 event (CON-012, CON-028, CON-029, JOB-020, T050); the "<number> YES" text
//! pick handed to `picks` with its terms acceptance, and the pause's pick withdrawal (PICK-015,
//! PICK-016, PICK-031, T054); the question set one question at a time, routing confidence and
//! the stored golden runs (INT-039, INT-040, CARD-007, OPS-040, T156); the card approval step:
//! the card shown by text or link, EDIT or SEND, the auto-send and the approved-card check
//! (INT-041, CARD-007, T208); the sender of `jobs`' homeowner job texts with the two-zone send
//! window (JOB-010 to JOB-012, TXT-042, QH-001, QH-006, QH-007, T240); the dispatcher of a reply
//! inside an open request, [`receive_reply`] (TXT-031, INT-019, D-999, T241); the rate limits:
//! [`admit_new_request`] and the shared [`admit`] (SEC-014, SEC-015, SEC-040, T089); the
//! accepted-quote email after a Confirm, [`run_accepted_quote`] (PICK-042, T388); the handler of the
//! opt-out event, [`run_opted_out_live`]: a CANCEL's waiting picks withdrawn and the "still open"
//! email (CON-028, CON-029, T330).

pub use crate::accepted_quote::run_accepted_quote;
pub use crate::address_wait::{
    ADDRESS_IN_KIND, AskedAgain, ask_again, run_address_needed, run_address_needed_at,
};
pub use crate::ai_on::ai_on;
pub use crate::ai_turn::{
    AI_TURN_KIND, AiPick, AiReader, BACKSTOP_AFTER, HandOff, ReadingFuture, SharedAi, TurnClient,
    apply_page, handing_off, overdue_page, page_handing_off, read_page, register_ai_turn,
    run_ai_turn, run_ai_turn_at,
};
pub use crate::cards_out::{
    CARDS_OUT_TEMPLATE, CARDS_OUT_WEB_TEMPLATE, CardsOutKeys, CardsSent, HOLD_RECHECK,
    run_cards_approved, run_cards_approved_at, run_emergency_released, run_emergency_released_at,
    send_approved, send_emergency, send_emergency_job,
};
pub use crate::chat_purge::purge_chat_sessions;
pub use crate::closing::{
    CLOSE_MENTION_TEMPLATE, CLOSE_WHICH_TEMPLATE, Closing, JOB_CLOSED_TEMPLATE,
    JOBS_CLOSED_TEMPLATE, answer_close, answer_close_for_page, close_from_page,
};
pub use crate::consent_guard::{Delivery, TextKind, request_text};
pub use crate::consent_purge::{
    CONSENT_PURGED, CONSENT_SWEEP_KIND, DueNumber, SweepStep, due_number, run_consent_sweep_at,
    schedule_consent_sweep, sweep_consent, sweep_number,
};
pub use crate::contact_records::{contact_has_request, contact_in_open_chat};
pub use crate::conversation::{
    AGE_STOP_JOB_OPEN, Answer, JobStart, Opened, Recorded, Taken, ask_name_address, begin_job,
    hear, joining_job, record_answer, stop_if_under_18, take_name_address,
};
pub use crate::conversation::{AfterQuestions, after_questions};
pub use crate::conversation::{BUSINESS_SIGNUP_TEMPLATE, shows_business_intent};
pub use crate::conversation::{
    ask_name_address_for_page, name_address_open, stop_if_under_18_for_page,
};
pub use crate::design::{
    CONCEPT_OFFER_TEMPLATE, CONCEPT_QUESTION, ConceptStep, LOOK_ASK_TEMPLATE,
    LOOK_DESCRIBE_TEMPLATE, concept_step, is_design_category,
};
pub use crate::emergency::{SAFETY_CALL_KIND, SafetyCallAsk, enqueue_safety_call};
pub use crate::emergency_count::{
    CHOICE_TEMPLATE, NIGHT_MANY_TEMPLATE, NIGHT_NONE_TEMPLATE, NIGHT_ONE_TEMPLATE, Offer, count,
    is_night, offer,
};
pub use crate::flag_inputs::repeat_requesters;
pub use crate::golden_run::{
    GoldenRow, catalog_version, golden_rows, latest_golden_result, reaches, run_golden,
    run_golden_for, score,
};
pub use crate::handlers::{
    CALL_BACK_ALERT, CALL_BACK_DAYS, CALL_BACK_URGENT_ALERT, CHARGE_QUESTION, CLOSE_AFTER,
    CLOSED_TEMPLATE, CallBack, HEAR_BACK_WITHIN, HELP_DUE, ListAsk, NO_REPLY_KIND, NoReply,
    REMIND_AFTER, REMINDER_TEMPLATE, Wait, answer_list, business_help, call_back_due,
    counts_urgent, help_answered, help_follow_up, list_ask, no_reply_step, note_help,
    queue_call_back, receive_help_email, run_help_request_opened, run_no_reply, run_no_reply_at,
    texting_window,
};
pub use crate::handlers::{PageReply, page_reply};
pub use crate::job_answers::{JobAnswer, job_answers, job_answers_of};
pub use crate::job_consent::job_sms_consented;
pub use crate::job_language::job_language;
pub use crate::job_texts::run_job_text_at;
pub use crate::job_texts::{
    ALL_QUOTES_IN_TEMPLATE, CHECK_IN_MORE_TEMPLATE, EMAILED_QUESTION_TEMPLATE, JOB_TEXT_TEMPLATES,
    JobHomeowner, JobText, JobTextKeys, JobTextSkip, JobTextStep, PICK_LAPSED_EMAIL,
    UNREACHABLE_CLOSED_TEMPLATE, job_homeowner, job_text_body, job_text_step, parse_job_text,
    paused_under_lock, run_job_text,
};
pub use crate::limits::PRE_CODE_TURNS;
pub use crate::limits::{
    ALERT_TRIES, Admission, Key, Limit, LimitError, REQUESTS_ALL, REQUESTS_PER_IP,
    REQUESTS_PER_PHONE, Window, admit, admit_new_request, admit_with, count_emergency_request,
};
pub use crate::limits::{CODE_TRIES_PER_NUMBER, WEB_CHATS_PER_IP};
pub use crate::link_shutoff::{locked_jobs_of, replace_quote_links};
pub use crate::matching::{
    Candidates, FitStep, KeywordReading, Opinion, PairKind, Reading, TradeAnswer, TradeQuestion,
    TradeStep, candidates, job_types_of, keyword_reading, pair_kind, second_opinion, starts_second,
    trade_label, two_trades,
};
pub use crate::models::{
    ConsentRecordRow, ConversationRow, EmergencyEventRow, GoldenResultRow, HomeownerRow,
    IntakeAnswerRow, IntakeError, PropertyRow, RecruitingDemandRow, TermsAcceptanceRow,
};
pub use crate::not_covered_counts::{NotCoveredCount, not_covered_by_trade};
pub use crate::opted_out_live::{STILL_OPEN_EMAIL, StillOpenSender, run_opted_out_live};
pub use crate::order::TRADE_QUESTION_TEMPLATE;
pub use crate::order::{
    CardIn, Path, SPANISH_NOT_YET_TEMPLATE, Step, answer_narrowing, choose_with_card, keep_words,
    order, show_built_card, spanish_line,
};
pub use crate::order::{ask_last_question, ask_last_question_for_page, show_built_card_for_page};
pub use crate::order_dispatch::run_card_timer_next_at;
pub use crate::order_dispatch::{PageCard, hold_911_for_page, show_card_step_for_page};
pub use crate::order_dispatch::{TRADE_ASK_TEMPLATE, WHICH_FITS_TEMPLATE};
pub use crate::photos::lock_photo_upload;
pub use crate::photos::{
    LEAVE_OUT_LINE, MAX_PHOTO_ASKS, NO_PHOTO_LINE, PHOTO_ASK_TEMPLATE, PHOTO_CHECK_TEMPLATE,
    PHOTO_HEIC_TEMPLATE, PHOTO_OK, PHOTO_PENDING, PHOTO_REASK_TEMPLATE, PhotoPress, PhotoStep,
    PhotoText, UPLOAD_PATH, after_photo, card_went_out, confirmed_photos, left_off_note,
    note_picture_text, photo_answer, photo_body, photo_job_is_hers, photo_text, press_photo,
};
pub use crate::picture_text::{
    HOLD_EVERY, HOLD_FOR, MAX_PICTURES, PICTURE_DELETE_KIND, PICTURE_TEXT_KIND, PictureKeys,
    PictureSource, media_tail, picture_payload, queue_picture_text, run_picture_delete,
    run_picture_text_at,
};
pub use crate::purge::{
    REQUEST_PURGE_KIND, jobs_of_contact, purge_answers, run_purge, run_purge_at, run_request_purge,
    run_request_purge_at, run_request_sweep, run_request_sweep_at, sweep_requests,
};
pub use crate::question_bank::{
    AiTurn, BankRun, BankSettings, Given, Heard, MAX_ASKED, NOT_SURE, Next, Prompt, SMELL_EN,
    SMELL_ES, asks_smell_kind, keyword_answer, starts_now,
};
pub use crate::quote_updates::{QuoteUpdateStep, quote_update_step, run_quote_update_at};
pub use crate::replies::{
    PageNameAddress, RawReply, answer_name_address_for_page, auto_answer_for_page,
    hides_as_address, reads_as_address, receive_raw_reply,
};
pub use crate::replies::{Reply, receive_reply};
pub use crate::request_wait::register_request_wait;
pub use crate::resubscribe::{StartResult, on_start, pause_on_repeat_cancel, restart_after_start};
pub use crate::routing::{
    COUNT_MANY_TEMPLATE, COUNT_ONE_TEMPLATE, NOT_COVERED_KIND, NOT_COVERED_TEMPLATE,
    OUT_OF_AREA_TEMPLATE, Outcome, PEST_CONTROL, PEST_OFF_TEMPLATE, Request, Routing,
    SPLIT_TEMPLATE, Town, TownRefused, Why, apply as apply_routing, apply_for_page,
    asks_property_management, check_towns, is_split_reply, move_refused, pest_off_body,
    recruiting_demand, route, split_request, tell_coverage, tell_coverage_for_page, trade_is_open,
};
pub use crate::routing_confidence::{
    ASK_CONFIDENCE, Decision, HIGH_CONFIDENCE, NOT_CERTAIN, Outgoing, Scored, UnsureReach,
    after_fit, decide, keyword_scored, unsure_reach,
};
pub use crate::safe_again::{SAFE_AGAIN_TEMPLATE, SAFE_REMINDER_TEMPLATE};
pub use crate::safety_text::{
    SAFETY_WITHIN, open_request_language, safety_outgoing, safety_template_of, safety_text,
    sent_in_time,
};
pub use crate::scorecard_inputs::{
    CardApprovals, IntakeCompletion, SourceCount, StopCount, cards_approved, intake_completion,
    requests_by_source,
};
pub use crate::service::may_text_request;
/// The first-reply step without the consent record, for this crate's own tests only.
#[cfg(test)]
pub(crate) use crate::service::on_text;
pub use crate::service::{
    Answered, Asked, BEEP_TEMPLATE, EMERGENCY_RELEASED_KIND, HOW_SOON_TEMPLATE, Handled,
    NEEDED_BY_TEMPLATE, OPTED_OUT_LIVE_KIND, OptOutJobs, PublishedTerms, Queued, Screened,
    TermsAcceptance, TermsChannel, TextIn, Trade, answer_choice, answer_how_soon, answer_text_pick,
    ask_how_soon, card_allowed, consent_records, consent_records_of, conversation, conversations,
    disclosure, emergency_events, how_soon, may_text, offer_emergency_choice, on_opt_out,
    paused_by_homeowner, receive_answer, receive_text, record_terms_acceptance, release_emergency,
    safe_hold, sole_cancel, terms_acceptances,
};
pub use crate::service::{MessageCall, MessageReading, read_message};
pub use crate::service::{
    PageAnswered, PageScreened, SAFETY_CALL_BACK_KIND, answer_how_soon_for_page,
    ask_how_soon_for_page, offer_emergency_choice_for_page, page_warned, run_safety_call_back,
    screen_for_page,
};
pub use crate::summary_step::{
    APPROVED_ACTION, AUTO_SEND_AFTER, AUTO_SENT_ACTION, CARD_EDIT_TEMPLATE, CARD_LINK_TEMPLATE,
    CARD_SHOWN_TEMPLATE, CARD_SLOT, CARD_TIMER_KIND, CARDS_APPROVED_KIND, CardReply, CardStep,
    CardTimer, MAX_CARD_SEGMENTS, PAGE_CARD_TIMER_KIND, PageCardTimer, Preview, RECHECK_AFTER,
    Shown, answer_card, approved_card, card_digest, card_reply, card_timer_step,
    page_card_timer_step, preview_text, run_card_timer, run_card_timer_at, run_page_card_timer_at,
    show_card,
};
pub use crate::text_failed_urgency::contact_urgent;
pub use crate::text_pick_reply::answer_opted_out_pick;
pub use crate::web_chat::ChatAdmit;
pub use crate::web_chat::ChatBrowser;
pub use crate::web_chat::ChatPost;
pub use crate::web_chat::admit_chat;
pub use crate::web_chat::{
    ChatAnswer, ChatError, ChatIn, ChatSettings, ChatStep, Checked, CodeStep, MAX_CODE_TRIES,
    chat_message, check_code, check_code_replay, check_code_replay_pooled, request_source,
    screen as web_chat_screen, send_code, send_code_pooled, start_chat, web_chat_consent_text,
    web_chat_order,
};
pub use crate::web_chat::{
    ChatRaw, EXISTING_TEXT_TEMPLATE, chat_contact, chat_existing_text, chat_opt_out,
    chat_raw_message, chat_web_open, lock_chat_page, lock_homeowner_of,
};
pub use crate::web_dispatch::{
    PagePhoto, PagePhotoAction, PagePhotoPost, PageRetry, PageUpload, WEB_DESCRIBE_AGAIN_TEMPLATE,
    WebTurn, page_retry, reshow_page_card, web_dispatch, web_dispatch_rendered,
    web_dispatch_rendered_with_number, web_dispatch_with_secret, web_photo_turn,
};
pub use crate::web_update_store::{
    WebUpdateMark, has_web_update_mark, mark_web_update, store_web_update_address,
};
pub use crate::zip_step::{
    ZIP_AGAIN_TEMPLATE, ZIP_QUESTION_TEMPLATE, ZipPlace, ZipStep, answer_zip, answer_zip_for_page,
    ask_zip, ask_zip_for_page, place_zip, read_zip, zip_body,
};

/// The pure first-reply rules, for the rules bridge and other crates' property tests.
pub mod rules {
    pub use crate::emergency::{
        Check, Choice, Hazard, Urgency, beep_is_alarm, check, choice, is_safe_reply,
        safety_call_trigger, urgency,
    };
    pub use crate::rules::{
        AgeStop, CONSENT_CALL_TEMPLATE, CONSENT_TEMPLATE, CloseReading, CloseTarget,
        DISCLOSURE_TEMPLATE, HURT_TEMPLATE, Inbound, JOIN_SHARE_PERCENT, JOIN_WINDOW,
        NAME_ADDRESS_TEMPLATE, Plan, SAFETY_TEMPLATE, Send, Settings, Then, UNDER_18_TEMPLATE,
        accepts_word_answer, age_stop, asks_who, cancel_like, close_reading, consent_language,
        consent_template, follow_up_joins, is_safety_template, joins_open_job, language_code,
        language_from_code, number_named, opens_job, pick_option, plan, reads_spanish,
        shares_words, split_name_address, wanted_language,
    };
    pub use crate::safety_text::safety_language;
}

/// PRIV-011, D-3189: every request (open or closed) of the homeowner whose vault contact is
/// `contact`, so "Delete my data" deletes the job text stored under each (T411).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn conversations_of_contact(
    db: &mut sqlx::PgConnection,
    contact: sqlx::types::Uuid,
) -> Result<Vec<sqlx::types::Uuid>, IntakeError> {
    sqlx::query_scalar!(
        "SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id
         WHERE h.contact_id = $1 ORDER BY c.opened_at, c.id",
        contact,
    )
    .fetch_all(db)
    .await
    .map_err(|_| IntakeError::Database)
}

/// SEC-014, TXT-031, D-2206, D-3084: the jobs of the open request of the homeowner whose vault
/// contact is `contact` (its first job and every job it linked), or `None` when she has no open
/// request. The inbound text route counts SEC-014's new-request limit only on `None`, and reads
/// the LIST names of these jobs' quoted businesses otherwise; on the caller's connection.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn open_request_jobs(
    db: &mut sqlx::PgConnection,
    contact: sqlx::types::Uuid,
) -> Result<Option<Vec<sqlx::types::Uuid>>, IntakeError> {
    match crate::models::open_conversation(db, contact).await? {
        Some(request) => crate::models::request_jobs(db, request).await.map(Some),
        None => Ok(None),
    }
}

/// WEB-028, D-3144: `quotes::api::home_numbers` for `site`, which may not call `quotes`: the home
/// page's numbers, or `None` below `min_jobs` requests with a card sent.
///
/// # Errors
///
/// `quotes`' error when the card and quote records cannot be read.
pub async fn home_numbers(
    db: &mut sqlx::PgConnection,
    min_jobs: u32,
) -> Result<Option<laftly_quotes::api::HomeNumbers>, laftly_quotes::api::QuotesError> {
    laftly_quotes::api::home_numbers(db, min_jobs).await
}

#[cfg(test)]
mod tests {
    //! PRIV-011, PRIV-031 (TD-PRIV-15, D-1939): `jobs_of_contact` names only her own jobs. Fake
    //! data only.

    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::jobs_of_contact;

    async fn request_with_job(db: &mut PgConnection, contact: Uuid, job: Uuid) {
        let homeowner = sqlx::query_scalar!(
            "INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now()) RETURNING id",
            contact,
        )
        .fetch_one(&mut *db)
        .await
        .expect("homeowner");
        sqlx::query!(
            "INSERT INTO intake.conversation (homeowner_id, job_id, language, first_inbox_id, \
             consent_template, consent_sent_at, opened_at) VALUES ($1, $2, 'en', \
             gen_random_uuid(), 'consent_first', now(), now())",
            homeowner,
            job,
        )
        .execute(&mut *db)
        .await
        .expect("conversation");
    }

    /// TD-PRIV-15 (PRIV-011): a delete in her portal reaches her own jobs only, never another
    /// homeowner's.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn only_her_own_jobs_are_named(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let (her, other) = (Uuid::from_u128(7), Uuid::from_u128(8));
        let (mine, theirs) = (Uuid::from_u128(0x71), Uuid::from_u128(0x81));
        request_with_job(&mut db, her, mine).await;
        request_with_job(&mut db, other, theirs).await;
        let jobs = jobs_of_contact(&mut db, her).await.expect("jobs");
        assert_eq!(jobs, [mine]);
    }
}
