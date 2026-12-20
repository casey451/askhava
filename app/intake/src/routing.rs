//! What happens right after the ZIP and area check: a town outside the service area closes the
//! request early, a trade that is not open, a move that starts or ends outside Arizona and a home
//! watch request for rent collection or leasing all move it to Not covered (INT-016, INT-017,
//! INT-018, INT-022, LIC-017, LIC-018; rust brain R1, R5, R11).
//!
//! [`route`] is the pure decision; [`apply`] carries it out in one transaction: the request closes,
//! eligible jobs move to `ClosedEarly` or `NotCovered`, the one reply is queued, a request nobody
//! covers yet is logged as recruiting demand (OPS-041 reads it) and an audit row is written.
//!
//! T184 (D-1020): once the trade check passes, [`tell_coverage`] takes the `quotes::api::coverage`
//! count (as CARD-001 and CARD-004 would send the card then) and queues the INT-017 count line, the
//! INT-032 SPLIT offer, or moves the request to Not covered when no active business in the town
//! covers it ([`Why::NobodyCovers`], logged as recruiting demand; only the told job when another
//! job of the request is still live). [`split_request`] opens the second trade's job on a SPLIT or
//! DIVIDIR reply, so each trade goes out as its own request.
//!
//! T215 (D-3332, D-3333): every recruiting-demand row also queues one [`NOT_COVERED_KIND`] task in
//! the same transaction, holding the trade, the town, the request number and the count of
//! requests not covered so far this Arizona month, never a homeowner detail; `businesses`'
//! `coverage_notice` emails it to the owner inbox (OPS-041). With pest control switched off
//! (LIC-012, D-402), a pest request closes early with the fee-free pointer to the Department's
//! license search ([`Why::PestSwitchedOff`], [`PEST_OFF_TEMPLATE`]), logging no demand.

use askhava_catalog::api::is_enabled;
use askhava_core::api::{NewTask, arizona, brand, enqueue as enqueue_task};
use askhava_jobs::api::{JobStatus, current, job_number, move_to};
use askhava_messaging::api::{Language, render};
use askhava_ops::api::{Actor, AuditEntry, Change, audit};
use askhava_quotes::api::Coverage;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::conversation::{JobStart, Opened, begin_job};
use crate::handlers::{PageReply, page_reply, queue_body};
use crate::models::{self, IntakeError, RecruitingDemandRow};
use crate::rules::fold;
use crate::service::{Queued, TextIn};

/// The INT-017 not-covered reply (`{trade}`).
pub const NOT_COVERED_TEMPLATE: &str = "not_covered";
/// The INT-017 count line for 2 or more businesses (`{count}`, `{trade}`).
pub const COUNT_MANY_TEMPLATE: &str = "coverage_count_many";
/// The INT-017 count line for 1 business (`{trade}`).
pub const COUNT_ONE_TEMPLATE: &str = "coverage_count_one";
/// The INT-032 SPLIT offer (DIVIDIR in Spanish).
pub const SPLIT_TEMPLATE: &str = "split_offer";
/// The reply to a request from a town outside the towns list (INT-022).
pub const OUT_OF_AREA_TEMPLATE: &str = "out_of_area";
/// The `core.task` kind of one not-covered request's owner-inbox email (OPS-041, D-3332).
pub const NOT_COVERED_KIND: &str = "intake.not_covered";
/// The reply when pest control is switched off: the fee-free pointer to the Department of
/// Agriculture's license search (LIC-012, D-402).
pub const PEST_OFF_TEMPLATE: &str = "pest_switched_off";
/// The catalog code of pest control (LIC-012).
pub const PEST_CONTROL: &str = "pest_control";
/// The [`PEST_OFF_TEMPLATE`] words after the brand's opening, English then draft Spanish. Fixed
/// here, not in the template files, whose homeowner-text registry `quotes`' update-text scan
/// lists in full (D-3333, as `zip_step`'s texts, D-3179); no link: texts carry none off-domain.
const PEST_OFF_WORDS: (&str, &str) = (
    "We aren't taking pest control jobs right now. To find a licensed pest control business, \
     search online for the Arizona Department of Agriculture's license list. No charge from us. \
     Text us for any other home job.",
    "Por ahora no tomamos trabajos de control de plagas. Para encontrar un negocio de control de \
     plagas con licencia, busque la lista de licencias del Departamento de Agricultura de \
     Arizona. No le cobramos nada. Escríbanos para otros trabajos de su casa.",
);
/// The moving category a LIC-017 state check applies to.
const MOVING: &str = "local_moving";
/// The catalog's refused moving job type (`docs/catalog/categories.yaml`, LIC-017).
const MOVE_LEAVING_ARIZONA: &str = "move leaving Arizona";
/// The categories whose requests may not ask for rent collection or leasing (LIC-018).
const HOME_WATCH: [&str; 2] = ["home_watch", "turnover_cleaning"];

/// The catalog `property management` phrases, English and Spanish, folded (LIC-018, D-485): rent
/// collection, finding or screening tenants, showing the home to renters and leasing. Bare nouns
/// such as "renters" are not here: "clean after the renters check out" is turnover cleaning.
const PROPERTY_MANAGEMENT: [&str; 41] = [
    "collect rent",
    "collecting rent",
    "collect the rent",
    "rent collection",
    "find tenants",
    "find a tenant",
    "find renters",
    "find a renter",
    "screen tenants",
    "screening tenants",
    "tenant screening",
    "screen renters",
    "show the home to renters",
    "show the house to renters",
    "show it to renters",
    "showing the home to renters",
    "showing the house to renters",
    "show the home to tenants",
    "show the house to tenants",
    "lease it out",
    "lease the home",
    "lease the house",
    "leasing",
    "leased out",
    "rent it out",
    "renting out",
    "cobrar la renta",
    "cobrar renta",
    "cobro de renta",
    "cobrar el alquiler",
    "buscar inquilinos",
    "buscar un inquilino",
    "encontrar inquilinos",
    "encontrar un inquilino",
    "filtrar inquilinos",
    "mostrar la casa a inquilinos",
    "mostrar la casa a los inquilinos",
    "arrendar",
    "rentar la casa",
    "rentar mi casa",
    "alquilar la casa",
];

/// A town in the service-area list with its state (INT-022, D-382).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Town<'a> {
    /// The town's name.
    pub name: &'a str,
    /// Its two-letter state.
    pub state: &'a str,
}

/// A towns-list entry the settings check refuses.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TownRefused {
    /// The town is outside Arizona.
    #[error("{name}, {state} needs a new legal review (D-382)")]
    NotArizona {
        /// The town's name.
        name: String,
        /// Its state.
        state: String,
    },
}

/// The settings check for the towns list: Arizona towns only (INT-022, D-382).
///
/// # Errors
///
/// [`TownRefused::NotArizona`] for the first town whose state is not AZ.
pub fn check_towns(towns: &[Town<'_>]) -> Result<(), TownRefused> {
    match towns.iter().find(|t| !is_arizona(t.state)) {
        Some(t) => Err(TownRefused::NotArizona {
            name: t.name.to_owned(),
            state: t.state.to_owned(),
        }),
        None => Ok(()),
    }
}

fn is_arizona(state: &str) -> bool {
    state.trim().eq_ignore_ascii_case("AZ")
}

/// A move that starts or ends outside Arizona is refused (LIC-017, D-082).
#[must_use]
pub fn move_refused(from_state: &str, to_state: &str) -> bool {
    !(is_arizona(from_state) && is_arizona(to_state))
}

/// True when a home watch or turnover cleaning request asks for rent collection, finding or
/// screening tenants, showing the home to renters or leasing, in English or Spanish (LIC-018).
#[must_use]
pub fn asks_property_management(words: &str) -> bool {
    let folded = format!(" {} ", fold(words));
    let mut phrases = PROPERTY_MANAGEMENT.iter().chain(PLACEMENT);
    let matched = |phrase: &&str| folded.contains(&format!(" {phrase} "));
    phrases.any(matched) || asks_to_lease(&folded)
}

/// What the routing step needs to know about a request.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// The town code from the ZIP and area check.
    pub town: &'a str,
    /// The towns list: the town codes the service covers (INT-022).
    pub area: &'a [&'a str],
    /// The catalog category code of the request, such as `local_moving`.
    pub trade: &'a str,
    /// The category is on and open (LIC-002, LIC-003).
    pub trade_open: bool,
    /// The scrubbed words of the description and answers.
    pub words: &'a str,
    /// The states a move starts and ends in, for a moving request (LIC-017).
    pub move_states: Option<(&'a str, &'a str)>,
    /// The candidate job types found so far, such as `move leaving Arizona` (LIC-017).
    pub job_types: &'a [&'a str],
}

/// Why a request is not covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// No category is open for it (INT-017).
    TradeNotOpen,
    /// A move starts or ends outside Arizona (LIC-017).
    MoveOutsideArizona,
    /// A home watch request asks for rent collection or leasing (LIC-018).
    PropertyManagement,
    /// No active business in the town covers the job (INT-017, from `quotes::api::coverage`).
    NobodyCovers,
    /// Pest control is switched off (LIC-012, D-402): [`apply`] closes the request early with
    /// the fee-free pointer to the Department's license search, not as Not covered (D-3333).
    PestSwitchedOff,
}

/// The routing decision (INT-016).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing here stops the request; the next question follows.
    Continue,
    /// The town is outside the towns list: Intake to Closed early (INT-022).
    OutOfArea,
    /// Intake to Not covered with the INT-017 reply.
    NotCovered(Why),
}

/// Decides the first outcome that applies, area check first (INT-016, INT-022, LIC-017,
/// LIC-018; LIC-012 for pest control switched off).
#[must_use]
pub fn route(req: &Request<'_>) -> Outcome {
    if !req.area.contains(&req.town) {
        return Outcome::OutOfArea;
    }
    if req.trade == MOVING && leaves_arizona(req) {
        return Outcome::NotCovered(Why::MoveOutsideArizona);
    }
    if HOME_WATCH.contains(&req.trade) && asks_property_management(req.words) {
        return Outcome::NotCovered(Why::PropertyManagement);
    }
    if !req.trade_open && req.trade == PEST_CONTROL {
        return Outcome::NotCovered(Why::PestSwitchedOff);
    }
    if !req.trade_open {
        return Outcome::NotCovered(Why::TradeNotOpen);
    }
    Outcome::Continue
}

/// Checks the codes `apply` writes: the town always, the trade only for Not covered (an
/// out-of-area request may have no trade yet).
fn check_request(req: &Request<'_>, outcome: Outcome) -> Result<(), IntakeError> {
    if matches!(outcome, Outcome::NotCovered(_)) {
        check_code(req.trade, IntakeError::BadTrade)?;
    }
    check_code(req.town, IntakeError::BadTown)
}

fn leaves_arizona(req: &Request<'_>) -> bool {
    req.job_types.contains(&MOVE_LEAVING_ARIZONA)
        || req.move_states.is_some_and(|(a, b)| move_refused(a, b))
}

/// The request, its homeowner message and the language to answer in.
#[derive(Debug, Clone, Copy)]
pub struct Routing<'a> {
    /// The request.
    pub conversation: Uuid,
    /// The message that triggered the check.
    pub msg: &'a TextIn<'a>,
    /// The language of the reply.
    pub language: Language,
    /// Spanish conversations are on (TXT-039).
    pub spanish_on: bool,
    /// The trade as the reply names it, such as `boat lift`.
    pub label: &'a str,
    /// The job type code, if known, for the recruiting-demand row.
    pub job_type: Option<&'a str>,
}

/// Whether category `trade` is on (INT-017, LIC-003).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn trade_is_open(db: &mut PgConnection, trade: &str) -> Result<bool, IntakeError> {
    is_enabled(db, trade)
        .await
        .map_err(|_| IntakeError::Database)
}

/// In one transaction, closes `req` once, moves eligible jobs to Closed early or Not covered,
/// queues the reply and writes the audit row (OPS-041). Recruiting demand includes trades nobody
/// covers yet and excludes refused move and home watch requests (D-1008). Returns the reply, or
/// `None` for [`Outcome::Continue`] and for a request that was already closed.
///
/// # Errors
///
/// [`IntakeError::BadTrade`], [`IntakeError::BadTown`], [`IntakeError::UnknownRequest`],
/// [`IntakeError::Job`], [`IntakeError::Template`], [`IntakeError::Outbox`],
/// [`IntakeError::Audit`] or [`IntakeError::Database`]; nothing is kept on an error.
pub async fn apply(
    db: &mut PgConnection,
    secret: &SecretString,
    (req, outcome): (&Request<'_>, Outcome),
    routing: &Routing<'_>,
) -> Result<Option<Queued>, IntakeError> {
    apply_with(db, &ToOutbox(secret), (req, outcome), routing).await
}

/// [`apply`] for a web chat request (TXT-034, CON-005, D-5848): the same close, demand and audit
/// effects in one transaction, but the reply is returned for the page of chat session `session`
/// and nothing is queued.
///
/// # Errors
///
/// As [`apply`] (without the outbox); [`IntakeError::UnknownRequest`] for a request that is not
/// session `session`'s web request, which keeps nothing.
pub async fn apply_for_page(
    db: &mut PgConnection,
    session: Uuid,
    (req, outcome): (&Request<'_>, Outcome),
    routing: &Routing<'_>,
) -> Result<Option<PageReply>, IntakeError> {
    apply_with(db, &ToPage(session), (req, outcome), routing).await
}

/// [`apply`] with the reply handed to `sink`.
pub(crate) async fn apply_with<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (req, outcome): (&Request<'_>, Outcome),
    routing: &Routing<'_>,
) -> Result<Option<S::Out>, IntakeError> {
    apply_scoped(db, sink, (req, outcome), routing, None).await
}

/// INT-017, INT-032, L-1865: a refusal, its demand record and the guarded reply
/// commit together. A stale single-job decision has no effects.
async fn apply_scoped<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (req, outcome): (&Request<'_>, Outcome),
    routing: &Routing<'_>,
    target: Option<Uuid>,
) -> Result<Option<S::Out>, IntakeError> {
    let Some((status, template, action)) = effect(outcome) else {
        return Ok(None);
    };
    check_request(req, outcome)?;
    let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;
    let Some(jobs) = route_jobs(&mut tx, routing, target, status).await? else {
        return Ok(None);
    };
    if logs_demand(outcome) {
        log_demand(&mut tx, req, routing, &jobs).await?;
    }
    let queued = queue(&mut tx, sink, template, routing, None).await?;
    let entry = AuditEntry {
        actor: Actor::System,
        action,
        subject_kind: "intake.conversation",
        subject_id: routing.conversation,
        change: Change::Action,
    };
    audit(&mut tx, &entry)
        .await
        .map_err(|_| IntakeError::Audit)?;
    tx.commit().await.map_err(|_| IntakeError::Database)?;
    Ok(Some(queued))
}

/// What [`apply`] does for `outcome`: the jobs' new status, the reply and the audit action;
/// `None` for [`Outcome::Continue`]. Pest control switched off closes early (LIC-012, D-3333).
fn effect(outcome: Outcome) -> Option<(JobStatus, &'static str, &'static str)> {
    Some(match outcome {
        Outcome::Continue => return None,
        Outcome::OutOfArea => (
            JobStatus::ClosedEarly,
            OUT_OF_AREA_TEMPLATE,
            "intake.out_of_area",
        ),
        Outcome::NotCovered(Why::PestSwitchedOff) => (
            JobStatus::ClosedEarly,
            PEST_OFF_TEMPLATE,
            "intake.pest_switched_off",
        ),
        Outcome::NotCovered(_) => (
            JobStatus::NotCovered,
            NOT_COVERED_TEMPLATE,
            "intake.not_covered",
        ),
    })
}

/// INT-017, INT-032, CARD-001: tells the homeowner the coverage `quotes::api::coverage` counted
/// for `job`, one job of the request: "We'll send this to the <N> <trade> businesses" (the
/// singular for 1), the SPLIT offer, or, when nobody covers it, Not covered for that job alone
/// ([`Why::NobodyCovers`]; the request closes only when no other job of it is
/// still live, so a SPLIT's other trade is never touched, D-1020). A request that was already
/// closed, or a `job` already final, gets nothing. Returns the queued reply.
///
/// # Errors
///
/// As [`apply`]; [`IntakeError::Template`] or [`IntakeError::Outbox`] for the count line.
pub async fn tell_coverage(
    db: &mut PgConnection,
    secret: &SecretString,
    (req, coverage, job): (&Request<'_>, Coverage, Uuid),
    routing: &Routing<'_>,
) -> Result<Option<Queued>, IntakeError> {
    tell_coverage_with(db, &ToOutbox(secret), (req, coverage, job), routing).await
}

/// INT-017, INT-032, TXT-011: coverage for a named secondary job. Keep the existing
/// request and inbox subjects and add the job ID before the usual consent/outbox sink.
pub(crate) async fn tell_linked_coverage(
    db: &mut PgConnection,
    secret: &SecretString,
    (req, coverage, job): (&Request<'_>, Coverage, Uuid),
    routing: &Routing<'_>,
) -> Result<Option<Queued>, IntakeError> {
    let sink = LinkedOutbox { secret, job };
    tell_coverage_with(db, &sink, (req, coverage, job), routing).await
}

/// [`tell_coverage`] for a web chat request (TXT-034, CON-005, D-5848): the count line, SPLIT
/// offer or Not covered reply is returned for the page of chat session `session`, nothing is
/// queued.
///
/// # Errors
///
/// As [`tell_coverage`] (without the outbox); [`IntakeError::UnknownRequest`] for a request that
/// is not session `session`'s web request.
pub async fn tell_coverage_for_page(
    db: &mut PgConnection,
    session: Uuid,
    (req, coverage, job): (&Request<'_>, Coverage, Uuid),
    routing: &Routing<'_>,
) -> Result<Option<PageReply>, IntakeError> {
    tell_coverage_with(db, &ToPage(session), (req, coverage, job), routing).await
}

/// [`tell_coverage`] with the reply handed to `sink`.
async fn tell_coverage_with<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (req, coverage, job): (&Request<'_>, Coverage, Uuid),
    routing: &Routing<'_>,
) -> Result<Option<S::Out>, IntakeError> {
    let (template, count) = match coverage {
        Coverage::NotCovered => {
            let outcome = Outcome::NotCovered(Why::NobodyCovers);
            return apply_job(db, sink, (req, outcome, job), routing).await;
        }
        Coverage::Split => (SPLIT_TEMPLATE, None),
        Coverage::Send(1) => (COUNT_ONE_TEMPLATE, None),
        Coverage::Send(n) => (COUNT_MANY_TEMPLATE, Some(n.to_string())),
    };
    if !open_request(db, routing.conversation).await? || status_of(db, job).await?.is_final() {
        return Ok(None);
    }
    queue(db, sink, template, routing, count.as_deref())
        .await
        .map(Some)
}

/// INT-017, INT-032, L-1792: preserve the refusal reason for a single job, including
/// its status, reply and recruiting policy. Only the last live job closes the request.
pub(crate) async fn apply_job<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    (req, outcome, job): (&Request<'_>, Outcome, Uuid),
    routing: &Routing<'_>,
) -> Result<Option<S::Out>, IntakeError> {
    apply_scoped(db, sink, (req, outcome), routing, Some(job)).await
}

/// INT-032, JOB-004: take the homeowner and conversation locks in job-opening order,
/// then all linked jobs in the UUID order of `request_jobs`. The last live job closes
/// the request. Keep the full list for its request number, or just the partial job.
async fn route_jobs(
    tx: &mut PgConnection,
    routing: &Routing<'_>,
    target: Option<Uuid>,
    status: JobStatus,
) -> Result<Option<Vec<Uuid>>, IntakeError> {
    let conversation = routing.conversation;
    if !models::lock_homeowner_request(tx, conversation).await? {
        return Ok(None);
    }
    let jobs = models::request_jobs(tx, conversation).await?;
    if target.is_some_and(|job| !jobs.contains(&job)) {
        return Err(IntakeError::UnknownRequest);
    }
    let mut locked = Vec::with_capacity(jobs.len());
    for &job in &jobs {
        let from = askhava_jobs::api::lock_for_quote_change(tx, job)
            .await
            .map_err(|_| IntakeError::Job)?;
        locked.push((job, from));
    }
    let at = routing.msg.received_at;
    if let Some(job) = target {
        let mut last = true;
        for (id, from) in locked {
            if id != job {
                last &= from.is_final();
            } else if !leave_intake(tx, job, (from, status), at).await? {
                return Ok(None);
            }
        }
        if !last {
            return Ok(Some(vec![job]));
        }
    } else {
        for (job, from) in locked {
            leave_intake(tx, job, (from, status), at).await?;
        }
    }
    Ok(models::close_request(tx, conversation, at)
        .await?
        .then_some(jobs))
}

/// Job `job`'s current status (JOB-001).
async fn status_of(db: &mut PgConnection, job: Uuid) -> Result<JobStatus, IntakeError> {
    Ok(current(db, job).await.map_err(|_| IntakeError::Job)?.status)
}

/// Whether request `conversation` is still open.
async fn open_request(db: &mut PgConnection, conversation: Uuid) -> Result<bool, IntakeError> {
    Ok(models::conversation_state(db, conversation)
        .await?
        .is_some_and(|(_, open)| open))
}

/// True when a reply is SPLIT or DIVIDIR alone (INT-032).
#[must_use]
pub fn is_split_reply(words: &str) -> bool {
    matches!(fold(words).as_str(), "split" | "dividir")
}

/// INT-032, D-1020: on a SPLIT or DIVIDIR reply, opens the job of the request's second trade
/// (`second.trade`, with the request's own description in `second.words`) through the one
/// job-opening path, so each trade is matched and sent as its own request; any other reply opens
/// nothing ([`Opened::Refused`]).
///
/// It trusts its caller: it does not check that a SPLIT offer was made. The conversation wiring
/// must call it only for the reply that follows a [`tell_coverage`] `Coverage::Split` offer of the
/// same request; a SPLIT or DIVIDIR at any other point would open a second job (D-1020).
///
/// # Errors
///
/// As `conversation::begin_job`.
pub async fn split_request(
    db: &mut PgConnection,
    reply: &str,
    second: &JobStart<'_>,
) -> Result<Opened, IntakeError> {
    if !is_split_reply(reply) {
        return Ok(Opened::Refused);
    }
    begin_job(db, second).await
}

/// A request recruiting can fill is logged as demand: a trade not open, or nobody in the town
/// covering it (INT-017, OPS-041, D-1008).
fn logs_demand(outcome: Outcome) -> bool {
    matches!(
        outcome,
        Outcome::NotCovered(Why::TradeNotOpen | Why::NobodyCovers)
    )
}

/// INT-017, OPS-041, D-3332: writes the request's recruiting-demand row and, in the same
/// transaction, queues one [`NOT_COVERED_KIND`] task (one per request and trade) with the trade
/// code and its label, the town code, the request number (the lowest job number of `jobs`, none
/// when no job was opened) and how many requests were not covered this Arizona month, this one
/// included. No contact, words or address go into the payload.
async fn log_demand(
    tx: &mut PgConnection,
    req: &Request<'_>,
    routing: &Routing<'_>,
    jobs: &[Uuid],
) -> Result<(), IntakeError> {
    let at = routing.msg.received_at;
    let found = (req.town, req.trade, routing.job_type);
    models::insert_demand(tx, routing.conversation, found, at).await?;
    let mut numbers = Vec::new();
    for job in jobs {
        numbers.push(job_number(tx, *job).await.map_err(|_| IntakeError::Job)?);
    }
    let payload = json!({
        "conversation": routing.conversation,
        "trade": req.trade,
        "label": routing.label,
        "town": req.town,
        "number": numbers.into_iter().min(),
        "month_count": month_count(tx, at).await?,
    });
    let mut task = NewTask::new(NOT_COVERED_KIND, payload, at);
    let key = format!("{NOT_COVERED_KIND}.{}.{}", routing.conversation, req.trade);
    task.dedupe_key = Some(key);
    enqueue_task(tx, &task)
        .await
        .map(drop)
        .map_err(|_| IntakeError::Database)
}

/// OPS-041: the requests with a recruiting-demand row from the start of `at`'s Arizona month up
/// to `at`, each request once.
async fn month_count(db: &mut PgConnection, at: Timestamp) -> Result<i64, IntakeError> {
    let first = at.to_zoned(arizona()).date().first_of_month();
    let start = first
        .to_zoned(arizona())
        .map_err(|_| IntakeError::Database)?
        .timestamp();
    sqlx::query_scalar!(
        r#"SELECT count(DISTINCT conversation_id) AS "n!" FROM intake.recruiting_demand
           WHERE created_at >= $1 AND created_at <= $2"#,
        start.to_sqlx() as _,
        at.to_sqlx() as _,
    )
    .fetch_one(db)
    .await
    .map_err(|_| IntakeError::Database)
}

/// The recruiting-demand rows of request `conversation` (INT-017, OPS-041).
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn recruiting_demand(
    db: &mut PgConnection,
    conversation: Uuid,
) -> Result<Vec<RecruitingDemandRow>, IntakeError> {
    models::demand_rows(db, conversation).await
}

/// A code stored in `intake.recruiting_demand`: lower case letters, digits and `_`.
fn check_code(code: &str, error: IntakeError) -> Result<(), IntakeError> {
    let valid = !code.is_empty()
        && code.len() <= 64
        && code.starts_with(|c: char| c.is_ascii_lowercase())
        && code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if valid { Ok(()) } else { Err(error) }
}

/// JOB-002, JOB-004: true only for an applied move. Skip a job that progressed beyond
/// this particular destination or lost the guarded move to another writer.
async fn leave_intake(
    db: &mut PgConnection,
    job: Uuid,
    (from, status): (JobStatus, JobStatus),
    at: Timestamp,
) -> Result<bool, IntakeError> {
    if !from.can_move_to(status) {
        return Ok(false);
    }
    move_to(db, job, (from, status), at, Actor::System)
        .await
        .map(|moved| moved.applied().is_some())
        .map_err(|_| IntakeError::Job)
}

/// LIC-012, D-402, D-3333: the pest-switched-off reply in `language` (Spanish only while Spanish
/// conversations are on), opening with the brand's short name: the fee-free pointer to the
/// Department of Agriculture's license list.
#[must_use]
pub fn pest_off_body(language: Language, spanish_on: bool) -> String {
    if language == Language::Es && spanish_on {
        format!("{}: {}", brand().es().short_name(), PEST_OFF_WORDS.1)
    } else {
        format!("{}: {}", brand().short_name(), PEST_OFF_WORDS.0)
    }
}

/// The reply body of `template`: [`pest_off_body`] for [`PEST_OFF_TEMPLATE`], else the template
/// rendered with `{trade}` and `{count}` when given (TXT-004).
fn reply_body(
    template: &str,
    routing: &Routing<'_>,
    count: Option<&str>,
) -> Result<String, IntakeError> {
    if template == PEST_OFF_TEMPLATE {
        return Ok(pest_off_body(routing.language, routing.spanish_on));
    }
    let mut values = vec![("trade", routing.label)];
    values.extend(count.map(|n| ("count", n)));
    render(template, routing.language, routing.spanish_on, &values)
        .map(|r| r.body)
        .map_err(|_| IntakeError::Template)
}

/// One reply a step hands over (TXT-011, TXT-034, D-5848): [`ToOutbox`] queues it through the
/// consent guard, [`ToPage`] returns it for the web chat page and queues nothing.
pub(crate) trait Sink {
    /// What the step returns for the reply.
    type Out;

    /// Hands over the reply `(template, subject, body)` of request and recipient `ids`; the
    /// subject is the outbox's.
    async fn deliver(
        &self,
        db: &mut PgConnection,
        ids: (Uuid, Uuid),
        reply: (&'static str, &[Uuid], String),
    ) -> Result<Self::Out, IntakeError>;
}

/// The text path: the reply goes to the guarded outbox (CON-021, D-5848).
pub(crate) struct ToOutbox<'a>(pub(crate) &'a SecretString);

impl Sink for ToOutbox<'_> {
    type Out = Queued;

    async fn deliver(
        &self,
        db: &mut PgConnection,
        (_, recipient): (Uuid, Uuid),
        (template, subject, body): (&'static str, &[Uuid], String),
    ) -> Result<Queued, IntakeError> {
        queue_body(db, self.0, (recipient, template), subject, &body).await
    }
}

/// TXT-011: only the explicitly linked coverage path uses a job-specific subject.
pub(crate) struct LinkedOutbox<'a> {
    pub(crate) secret: &'a SecretString,
    pub(crate) job: Uuid,
}

impl Sink for LinkedOutbox<'_> {
    type Out = Queued;

    async fn deliver(
        &self,
        db: &mut PgConnection,
        ids: (Uuid, Uuid),
        (template, subject, body): (&'static str, &[Uuid], String),
    ) -> Result<Queued, IntakeError> {
        let mut linked = subject.to_vec();
        linked.push(self.job);
        ToOutbox(self.secret)
            .deliver(db, ids, (template, &linked, body))
            .await
    }
}

/// The page path: the reply is returned for the web chat session `.0`, never queued (TXT-034).
pub(crate) struct ToPage(pub(crate) Uuid);

impl Sink for ToPage {
    type Out = PageReply;

    async fn deliver(
        &self,
        db: &mut PgConnection,
        (conversation, _): (Uuid, Uuid),
        (template, _, body): (&'static str, &[Uuid], String),
    ) -> Result<PageReply, IntakeError> {
        page_reply(db, (conversation, self.0), (template, body)).await
    }
}

/// Renders the reply of `template`, with `{count}` when given, and hands it to `sink` (TXT-011).
async fn queue<S: Sink>(
    db: &mut PgConnection,
    sink: &S,
    template: &'static str,
    routing: &Routing<'_>,
    count: Option<&str>,
) -> Result<S::Out, IntakeError> {
    let body = reply_body(template, routing, count)?;
    let subject = [routing.conversation, routing.msg.inbox_id];
    let ids = (routing.conversation, routing.msg.contact);
    sink.deliver(db, ids, (template, &subject, body)).await
}

/// LIC-018, L-1858: tenant placement and owner requests to let a property.
const PLACEMENT: &[&str] = &[
    "find new tenants",
    "find a new tenant",
    "find new renters",
    "find a new renter",
    "finding tenants",
    "finding new tenants",
    "finding renters",
    "finding new renters",
    "tenant placement",
    "buscar nuevos inquilinos",
    "buscar un nuevo inquilino",
    "buscar inquilinos nuevos",
    "encontrar nuevos inquilinos",
    "encontrar un nuevo inquilino",
    "encontrar inquilinos nuevos",
    "alquilar mi casa",
    "alquilar mi propiedad",
    "alquilar mi apartamento",
    "rentar mi apartamento",
];

/// A homeowner describing a property they rent out may just want it cleaned.
/// A separate request to lease it or place tenants still counts.
fn asks_to_lease(folded: &str) -> bool {
    [
        " lease out ",
        " rent out ",
        " lease my house ",
        " lease my home ",
        " lease my property ",
    ]
    .iter()
    .any(|phrase| {
        folded.match_indices(*phrase).any(|(at, _)| {
            let before = &folded[..at];
            !before.ends_with(" i") && !before.ends_with(" we")
        })
    })
}
