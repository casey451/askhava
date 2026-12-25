//! The business account event emails (SEC-024, BIZ-033, BIZ-040, BIZ-042, BIZ-007, BIZ-050;
//! T329, D-2287, D-2706, D-3112, D-3687).
//!
//! [`run_notice_email`] handles every kind in [`NOTICE_KINDS`]: it reads only the payload fields
//! that kind needs (any other field is ignored), picks the people
//! its spec line names, renders that kind's words in the person's language (BIZ-018) and queues
//! one email per recipient through `messaging`'s account email outbox (the SEC-028 footer and the
//! one sender), keyed by the template, the mailbox, the business and the task, so a retried or
//! repeated task stores and sends each email once. Recipients: `backup_changed`, `sample_card` and
//! `sample_pick` go to the payload's `to` mailboxes;
//! `notice_address_changed` to the `old` address (SEC-024); `notice_address_returned` to the
//! owner's main and backup addresses that may still get notices, never the returned one (BIZ-040,
//! D-3682); `phone_linked`, `after_hours_off`, `license_change` and `license_unknown` (LIC-008,
//! T655, stored under `license_change`'s template, D-5184) to the owner's account address
//! while it may get notices, else the owner's other addresses that may (`phone_linked` only while
//! its member is on the team and the phone still waits with that number, JOB-006, D-7657);
//! `emergency_test` to a member's
//! main address only while it may get notices, with no fallback (BIZ-040, BIZ-055, D-4052 B30).
//! With no address left nothing is sent. The rows are stored in one transaction rolled back when
//! none is new, so a repeat keeps no second Approve link. Every recipient's address, and
//! `notice_address_returned`'s gone address, is read through [`NoticeParts::address`] on the bare
//! connection before that transaction opens (a vault read refuses inside one, D-752, D-4293).
//! [`NoticeParts`] supplies contact reads, language, links and old-mailbox retention.
//! Only the composition may call `privacy` and `portals` (D-3112). No contacts or links are logged.

use std::future::Future;
use std::sync::Arc;

use jiff::Timestamp;
use laftly_adapters::api::EmailAdapter;
use laftly_core::api::{Claimed, HandlerError, Ran, arizona_time, brand};
use laftly_messaging::api::{
    EmailError, EmailSent, EmailTo, Language, queue_account_email_in, send_email,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::{Connection, PgConnection, PgPool, types::Uuid};

use crate::account_emails::{AccountMailer, NO_ACCOUNT_SENDER};
use crate::backup_address::{BACKUP_CHANGED_KIND, backup_changed_words};
use crate::capability::{LICENSE_CHANGE_KIND, Reapplied, license_change_words};
use crate::complaints::PHONE_LINKED_KIND;
use crate::deliverability_check::{
    SAMPLE_CARD_KIND, SAMPLE_PICK_KIND, sample_card_words, sample_pick_words,
};
use crate::email_verification::{
    CHANGED_KIND, RETURNED_KIND, may_get_notices, returned_line, returned_mailboxes,
};
use crate::emergency_switch::{
    AFTER_HOURS_OFF_KIND, EMERGENCY_TEST_KIND, OFF_REMOVED, OFF_SUSPENDED, emergency_test_words,
};
use crate::license_standing::LICENSE_UNKNOWN_KIND;
use crate::links::business_names;
use crate::phone_approval::waiting_phones;
use crate::rules::JobTypeChoice;
use crate::team::{NoticePurpose, TeamMember, members};

/// Every `core.task` kind [`run_notice_email`] handles; the composition registers each one.
pub const NOTICE_KINDS: [&str; 10] = [
    BACKUP_CHANGED_KIND,
    PHONE_LINKED_KIND,
    SAMPLE_CARD_KIND,
    SAMPLE_PICK_KIND,
    CHANGED_KIND,
    RETURNED_KIND,
    EMERGENCY_TEST_KIND,
    AFTER_HOURS_OFF_KIND,
    LICENSE_CHANGE_KIND,
    LICENSE_UNKNOWN_KIND,
];
const FAILED: HandlerError = HandlerError("business event email failed");
const MALFORMED: HandlerError = HandlerError("business event email payload is malformed");

/// The composition supplies vault reads, retention, language and links.
pub trait NoticeParts: Send + Sync + 'static {
    /// The address of mailbox `mailbox`, if one is on file.
    fn address(
        &self,
        db: &mut PgConnection,
        mailbox: Uuid,
    ) -> impl Future<Output = Result<Option<SecretString>, HandlerError>> + Send;
    /// BIZ-018: whether team member `member` picked Spanish for business notices.
    fn spanish(
        &self,
        db: &mut PgConnection,
        member: Uuid,
    ) -> impl Future<Output = Result<bool, HandlerError>> + Send;
    /// What the owner knows the team member with the sign-in mailbox `mailbox` by, if it can be
    /// read (BIZ-033): their name, or their sign-in address as on the owner's phones page.
    fn member_name(
        &self,
        db: &mut PgConnection,
        mailbox: Uuid,
    ) -> impl Future<Output = Result<Option<String>, HandlerError>> + Send;
    /// BIZ-033, BIZ-038, SEC-025: the owner `target.1`'s Approve action link for phone line
    /// `target.2` of business `target.0`, made at `now`.
    fn approve_link(
        &self,
        db: &mut PgConnection,
        target: (Uuid, Uuid, Uuid),
        now: Timestamp,
    ) -> impl Future<Output = Result<SecretString, HandlerError>> + Send;
    /// BIZ-007, BIZ-042: the link to the page that sends the test emergency email.
    fn retest_link(&self) -> String;
    /// SEC-024: retain the old mailbox when a new change notice is queued.
    /// Directories without expiring mailboxes have no retention step.
    fn retain_old_mailbox(
        &self,
        _db: &mut PgConnection,
        _mailbox: Uuid,
        _now: Timestamp,
    ) -> impl Future<Output = Result<(), HandlerError>> + Send {
        std::future::ready(Ok(()))
    }
}

/// SEC-024, D-3687: the change notice to the old address, in English or Spanish.
#[must_use]
pub fn address_changed_words(spanish: bool) -> [String; 2] {
    if spanish {
        let b = brand().es().short_name();
        return [
            format!("{b}: Cambió su correo para avisos"),
            "Alguien cambió el correo al que le mandamos sus avisos de trabajo. Esta dirección ya \
             no los recibirá. Si no fue usted, responda a este correo. Su respuesta nos llega \
             directamente."
                .to_owned(),
        ];
    }
    [
        format!("{}: Your notice email changed", brand().short_name()),
        "Someone changed the email address we send your job notices to. This address won't get \
         them anymore. If it wasn't you, reply to this email. Your reply comes straight to us."
            .to_owned(),
    ]
}

/// BIZ-007, D-3687: the owner's email when after-hours emergency requests stop: `suspended`
/// (unopened night EMERGENCY emails), or the tick removed because nobody who can confirm has a
/// tested "Emergency emails at any hour". Both end with `retest`, the page that sends the test.
#[must_use]
pub fn after_hours_off_words(spanish: bool, suspended: bool, retest: &str) -> [String; 2] {
    let (b, subject, body) = match (spanish, suspended) {
        (false, false) => (
            brand().short_name(),
            "After-hours emergency requests are off",
            "We turned off after-hours emergency requests for your business. No one on your team \
             who can confirm picks has \"Emergency emails at any hour\" turned on and tested. To \
             get them again, turn that on, send the test email and answer Yes. Then tick \
             after-hours emergencies again. Start here:",
        ),
        (false, true) => (
            brand().short_name(),
            "After-hours emergency requests are paused",
            "We paused after-hours emergency requests for your business. Your latest night \
             emergency emails weren't opened within an hour. Your phone may not be alerting you. \
             Send the test emergency email again. When you answer Yes, emergency requests start \
             again:",
        ),
        (true, false) => (
            brand().es().short_name(),
            "Las solicitudes de emergencia fuera de horario están desactivadas",
            "Desactivamos las solicitudes de emergencia fuera de horario para su negocio. Nadie \
             de su equipo que pueda confirmar trabajos tiene activado y probado «Correos de \
             emergencia a cualquier hora». Para recibirlas otra vez, actívelo, envíe el correo de \
             prueba y responda Sí. Luego vuelva a marcar emergencias fuera de horario. Empiece \
             aquí:",
        ),
        (true, true) => (
            brand().es().short_name(),
            "Las solicitudes de emergencia fuera de horario están en pausa",
            "Pausamos las solicitudes de emergencia fuera de horario para su negocio. Sus últimos \
             correos de emergencia de noche no se abrieron en menos de una hora. Puede que su \
             teléfono no le esté avisando. Envíe otra vez el correo de prueba de emergencia. \
             Cuando responda Sí, volverá a recibir solicitudes de emergencia:",
        ),
    };
    [format!("{b}: {subject}"), format!("{body} {retest}")]
}

/// BIZ-040, D-3687: the email to the owner's other addresses when `address` is returned: the
/// portal banner's sentence ([`returned_line`] in English) and the account link.
#[must_use]
pub fn returned_words(spanish: bool, address: &str) -> [String; 2] {
    let domain = brand().domain();
    if spanish {
        let es = brand().es();
        return [
            format!(
                "{}: Los correos a una de sus direcciones están rebotando",
                es.short_name()
            ),
            format!(
                "Los correos de {} a {address} se están devolviendo o se marcan como spam, así \
                 que podría perder solicitudes de trabajo. Entre en {domain}/b para agregar o \
                 corregir una dirección.",
                es.display_name()
            ),
        ];
    }
    [
        format!(
            "{}: Emails to one of your addresses are coming back",
            brand().short_name()
        ),
        format!("{} Sign in at {domain}/b.", returned_line(address)),
    ]
}

/// BIZ-033, BIZ-018, CALL-012, D-3687, D-7657 (L-2868): the owner's email after team member
/// `member` linked a phone to `business` or changed its number, each `None` when not known. It
/// names no digit of the number (PRIV-002); the Approve link `approve` is the only action.
#[must_use]
pub fn phone_linked_words(
    spanish: bool,
    (member, business): (Option<&str>, Option<&str>),
    approve: &str,
) -> [String; 2] {
    if spanish {
        let b = brand().es();
        let member = member.unwrap_or("Alguien de su equipo");
        let business = business.unwrap_or("su negocio");
        return [
            format!("{}: Un teléfono espera su aprobación", b.short_name()),
            format!(
                "{member} vinculó un teléfono nuevo a {business} en {}. Solo funcionará cuando usted lo apruebe: {approve}",
                b.display_name()
            ),
        ];
    }
    let member = member.unwrap_or("Someone on your team");
    let business = business.unwrap_or("your business");
    [
        format!("{}: A phone needs your approval", brand().short_name()),
        format!(
            "{member} linked a new phone to {business} on {}. It works only after you approve it: {approve}",
            brand().display_name()
        ),
    ]
}

/// One email to send: its template ID, the person whose language it uses, the mailboxes it goes
/// to, and its words once rendered, in Spanish when `spanish` (BIZ-018).
struct Planned {
    spanish: bool,
    template: &'static str,
    to: Vec<Uuid>,
    words: [String; 2],
}

fn id(task: &Claimed, field: &str) -> Result<Uuid, HandlerError> {
    task.payload[field]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(MALFORMED)
}

fn ids(task: &Claimed, field: &str) -> Result<Vec<Uuid>, HandlerError> {
    let list = task.payload[field].as_array().ok_or(MALFORMED)?;
    list.iter()
        .map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
        .collect::<Option<Vec<_>>>()
        .ok_or(MALFORMED)
}

/// SEC-024, BIZ-040, BIZ-033, BIZ-042, BIZ-007, BIZ-050, SEC-018: send once per recipient.
/// Try every address before returning the first error so a failed main never prevents a
/// backup delivery (D-7412, L-2839). Wait for the latest provider hold (D-7418).
///
/// # Errors
/// [`NO_ACCOUNT_SENDER`] without a sender; a fixed sentence for a malformed payload, a missing
/// address, or a failed read, store or send (the queue tries again).
pub async fn run_notice_email<E: EmailAdapter + Send + Sync, P: NoticeParts>(
    pool: PgPool,
    mailer: Option<Arc<AccountMailer<E, P>>>,
    task: Claimed,
) -> Result<Ran, HandlerError> {
    let business = id(&task, "business")?;
    let mailer = mailer.ok_or(HandlerError(NO_ACCOUNT_SENDER))?;
    let mut db = pool.acquire().await.map_err(|_| FAILED)?;
    let Some((addresses, named)) = addresses(&mut db, &mailer, &task, business).await? else {
        return Ok(Ran::Done);
    };
    let found = (addresses.as_slice(), named.as_ref());
    let rows = store(&mut db, &mailer, &task, (business, found)).await?;
    let mut ran = Ran::Done;
    let mut first_failure = Ok(());
    for (row, to) in rows {
        match send(&mut db, &mailer, row, &to).await {
            Ok(sent) => ran = ran.and(sent),
            Err(e) => first_failure = first_failure.and(Err(e)),
        }
    }
    first_failure.map(|()| ran)
}

/// A mailbox and its address, read before the transaction (D-4293).
type OnFile = [(Uuid, SecretString)];

/// How the email names the linking member and the business (`phone_linked` only, D-7657).
struct Named {
    member: Option<String>,
    business: Option<String>,
}

/// D-752, D-4293, D-4587: the address of each mailbox `task`'s email goes to, and `returned`'s
/// gone one, read on the bare connection `db` before [`store`] opens its transaction, and only
/// after [`ready`] found the email can go; `None` (no address read) when it cannot. A mailbox with
/// no address is left out, so [`queue`] or [`returned_plan`] then refuses it.
async fn addresses<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    task: &Claimed,
    business: Uuid,
) -> Result<Option<(Vec<(Uuid, SecretString)>, Option<Named>)>, HandlerError> {
    let team = members(db, business).await.map_err(|_| FAILED)?;
    let Some(owner) = team.iter().find(|m| m.owner).copied() else {
        return Err(HandlerError("the business has no owner"));
    };
    let (to, gone) = recipients(db, task, &team, owner).await?;
    if !ready(db, mailer, task, &team).await? || to.is_empty() {
        return Ok(None);
    }
    let named = match task.kind.as_str() {
        PHONE_LINKED_KIND => Some(named(db, mailer, (task, &team, owner)).await?),
        _ => None,
    };
    let mut found = Vec::new();
    for mailbox in to.into_iter().chain(gone) {
        if let Some(address) = mailer.directory.address(db, mailbox).await? {
            found.push((mailbox, address));
        }
    }
    Ok(Some((found, named)))
}

/// SEC-024, BIZ-033, D-4587: the checks that can stop `task`'s email, run before any address is
/// read: the payload is whole and, for `phone_linked`, the phone is still [`waiting`]. False when
/// nothing is to be sent.
async fn ready<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    task: &Claimed,
    team: &[TeamMember],
) -> Result<bool, HandlerError> {
    match task.kind.as_str() {
        AFTER_HOURS_OFF_KIND => after_hours(task, &mailer.directory, false).map(|_| ())?,
        LICENSE_CHANGE_KIND => license(task, false).map(|_| ())?,
        LICENSE_UNKNOWN_KIND => unknown(task, false).map(|_| ())?,
        PHONE_LINKED_KIND => return waiting(db, task, team).await,
        BACKUP_CHANGED_KIND | SAMPLE_CARD_KIND | SAMPLE_PICK_KIND | CHANGED_KIND => {
            id(task, "member")?;
            listed(task, false).map(|_| ())?;
        }
        _ => {}
    }
    Ok(true)
}

/// The address of `mailbox` among those read before the transaction.
fn on_file(addresses: &OnFile, mailbox: Uuid) -> Option<SecretString> {
    addresses
        .iter()
        .find(|(m, _)| *m == mailbox)
        .map(|(_, a)| a.clone())
}

/// SEC-018, BIZ-033: plans `task`'s email and stores one row per recipient in one transaction on
/// the task's own connection `db` (the addresses were read before it, D-4293), so a task never
/// holds one connection while it waits for another (L-2829); returns each row with its address.
/// When every row was already stored (a retry or repeat), the transaction is rolled back, so
/// whatever the words needed (the Approve link) is not kept.
async fn store<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    task: &Claimed,
    (business, found): (Uuid, (&OnFile, Option<&Named>)),
) -> Result<Vec<(Uuid, SecretString)>, HandlerError> {
    let addresses = found.0;
    let mut tx = Connection::begin(&mut *db).await.map_err(|_| FAILED)?;
    let team = members(&mut tx, business).await.map_err(|_| FAILED)?;
    let Some(owner) = team.iter().find(|m| m.owner).copied() else {
        return Err(HandlerError("the business has no owner"));
    };
    let Some(planned) = plan(&mut tx, mailer, (task, &team, owner), found).await? else {
        return Ok(Vec::new());
    };
    let task_id = Uuid::from_u128(u128::from(task.id.unsigned_abs()));
    let (mut rows, mut new) = (Vec::new(), false);
    for mailbox in &planned.to {
        let email = (planned.template, [business, task_id], &planned.words);
        let to = on_file(addresses, *mailbox);
        let to = to.ok_or(HandlerError("a recipient's address is not on file"))?;
        let (row, made) = queue(&mut tx, mailer, (*mailbox, planned.spanish), email).await?;
        new |= made;
        rows.push((row, to));
    }
    let end = if new {
        tx.commit().await
    } else {
        tx.rollback().await
    };
    end.map_err(|_| FAILED)?;
    Ok(rows)
}

/// The email `task` asks for, or `None` when its person has left and nobody is to be told.
async fn plan<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    (task, team, owner): (&Claimed, &[TeamMember], TeamMember),
    (addresses, named): (&OnFile, Option<&Named>),
) -> Result<Option<Planned>, HandlerError> {
    let parts = &mailer.directory;
    let kind = task.kind.as_str();
    let person = match kind {
        BACKUP_CHANGED_KIND | SAMPLE_CARD_KIND | SAMPLE_PICK_KIND | CHANGED_KIND
        | EMERGENCY_TEST_KIND => id(task, "member")?,
        _ => owner.id,
    };
    let spanish = parts.spanish(db, person).await?;
    let (to, gone) = recipients(db, task, team, owner).await?;
    let (template, words) = match kind {
        EMERGENCY_TEST_KIND => ("business_emergency_test", emergency_test_words(spanish)),
        RETURNED_KIND => return returned_plan(to, gone, addresses, spanish),
        AFTER_HOURS_OFF_KIND => (
            "business_after_hours_off",
            after_hours(task, parts, spanish)?,
        ),
        PHONE_LINKED_KIND => {
            let named = named.ok_or(FAILED)?;
            let words = linked(db, mailer, (task, team, owner), (spanish, named)).await?;
            let Some(words) = words else {
                return Ok(None);
            };
            ("business_phone_linked", words)
        }
        LICENSE_CHANGE_KIND => ("business_license_change", license(task, spanish)?),
        LICENSE_UNKNOWN_KIND => ("business_license_change", unknown(task, spanish)?),
        _ => listed(task, spanish)?,
    };
    if to.is_empty() {
        return Ok(None);
    }
    Ok(Some(Planned {
        spanish,
        template,
        to,
        words,
    }))
}

/// The mailboxes `task`'s email goes to, with `returned`'s gone mailbox: the payload's `to` or
/// `old`, the member's main address, or the owner's (BIZ-040, BIZ-055, SEC-024).
async fn recipients(
    db: &mut PgConnection,
    task: &Claimed,
    team: &[TeamMember],
    owner: TeamMember,
) -> Result<(Vec<Uuid>, Option<Uuid>), HandlerError> {
    let kind = task.kind.as_str();
    let to = match kind {
        EMERGENCY_TEST_KIND => {
            let person = id(task, "member")?;
            let mine = team.iter().filter(|m| m.id == person);
            mine.map(|m| m.mailbox).collect()
        }
        RETURNED_KIND => return returned(db, task, owner).await,
        AFTER_HOURS_OFF_KIND | PHONE_LINKED_KIND | LICENSE_CHANGE_KIND | LICENSE_UNKNOWN_KIND => {
            vec![owner.mailbox]
        }
        BACKUP_CHANGED_KIND | SAMPLE_CARD_KIND | SAMPLE_PICK_KIND => ids(task, "to")?,
        CHANGED_KIND => vec![id(task, "old")?],
        _ => return Err(HandlerError("not a business event email kind")),
    };
    Ok((reachable(db, kind, owner, to).await?, None))
}

/// The kinds whose payload names their mailboxes (`to`, or the `old` address, SEC-024).
fn listed(task: &Claimed, spanish: bool) -> Result<(&'static str, [String; 2]), HandlerError> {
    Ok(match task.kind.as_str() {
        BACKUP_CHANGED_KIND => ("business_backup_changed", backup_changed_words(spanish)),
        SAMPLE_CARD_KIND => ("business_sample_card", sample_card_words(spanish)),
        SAMPLE_PICK_KIND => ("business_sample_pick", sample_pick(task, spanish)?),
        CHANGED_KIND => (ADDRESS_CHANGED, address_changed_words(spanish)),
        _ => return Err(HandlerError("not a business event email kind")),
    })
}

/// BIZ-042: the sample pick's words with its `confirm_by` (Unix seconds) as Arizona clock time.
fn sample_pick(task: &Claimed, spanish: bool) -> Result<[String; 2], HandlerError> {
    let at = task.payload["confirm_by"].as_i64().ok_or(MALFORMED)?;
    let at = Timestamp::from_second(at).map_err(|_| MALFORMED)?;
    let time = arizona_time(at).strftime("%-I:%M %p").to_string();
    Ok(sample_pick_words(&time, spanish))
}

/// BIZ-007: the after-hours words for the payload's `reason`.
fn after_hours<P: NoticeParts>(
    task: &Claimed,
    parts: &P,
    spanish: bool,
) -> Result<[String; 2], HandlerError> {
    match task.payload["reason"].as_str() {
        Some(OFF_REMOVED) => Ok(after_hours_off_words(spanish, false, &parts.retest_link())),
        Some(OFF_SUSPENDED) => Ok(after_hours_off_words(spanish, true, &parts.retest_link())),
        _ => Err(MALFORMED),
    }
}

/// BIZ-040, D-3682: the returned-address email goes to the owner's main address (while it may
/// get notices) and the owner's verified backup, never to the returned (gone) mailbox.
async fn returned(
    db: &mut PgConnection,
    task: &Claimed,
    owner: TeamMember,
) -> Result<(Vec<Uuid>, Option<Uuid>), HandlerError> {
    let gone = id(task, "mailbox")?;
    let mut to = owner_reachable(db, owner).await?;
    to.retain(|m| *m != gone);
    Ok((to, Some(gone)))
}

/// BIZ-040: the returned-address email naming the gone address read before the transaction;
/// `None` when no address is left to tell.
fn returned_plan(
    to: Vec<Uuid>,
    gone: Option<Uuid>,
    addresses: &OnFile,
    spanish: bool,
) -> Result<Option<Planned>, HandlerError> {
    if to.is_empty() {
        return Ok(None);
    }
    let address = gone.and_then(|g| on_file(addresses, g));
    let address = address.ok_or(HandlerError("the returned address is not on file"))?;
    let words = returned_words(spanish, address.expose_secret());
    Ok(Some(Planned {
        spanish,
        template: "business_address_returned",
        to,
        words,
    }))
}

/// BIZ-040, BIZ-055, D-4052 B30: the mailboxes `kind` may go to. `emergency_test` keeps the
/// member's main address only while it may get notices (no fallback: a backup does not get it,
/// BIZ-043); `after_hours_off`, `phone_linked` and `license_change` go to the owner's main address
/// while it may get notices, else to the rest of [`owner_reachable`]; every other kind keeps `to`.
async fn reachable(
    db: &mut PgConnection,
    kind: &str,
    owner: TeamMember,
    to: Vec<Uuid>,
) -> Result<Vec<Uuid>, HandlerError> {
    match kind {
        EMERGENCY_TEST_KIND => {
            let mut kept = Vec::new();
            for mailbox in to {
                if may_get_notices(db, owner.business, mailbox)
                    .await
                    .map_err(|_| FAILED)?
                {
                    kept.push(mailbox);
                }
            }
            Ok(kept)
        }
        AFTER_HOURS_OFF_KIND | PHONE_LINKED_KIND | LICENSE_CHANGE_KIND | LICENSE_UNKNOWN_KIND => {
            let all = owner_reachable(db, owner).await?;
            Ok(if all.contains(&owner.mailbox) {
                vec![owner.mailbox]
            } else {
                all
            })
        }
        _ => Ok(to),
    }
}

/// BIZ-040, BIZ-055, D-3682: the owner's addresses an account email may reach: the main one
/// while it may get notices and the verified backup, never a returned mailbox; empty when none is
/// left (the returned-address banner and the weekly digest still tell the owner).
async fn owner_reachable(
    db: &mut PgConnection,
    owner: TeamMember,
) -> Result<Vec<Uuid>, HandlerError> {
    let business = owner.business;
    let bad = returned_mailboxes(db, business).await.map_err(|_| FAILED)?;
    let mut to = Vec::new();
    for mailbox in owner_addresses(db, owner).await? {
        let main_ok = mailbox != owner.mailbox
            || may_get_notices(db, business, mailbox)
                .await
                .map_err(|_| FAILED)?;
        if !bad.contains(&mailbox) && main_ok {
            to.push(mailbox);
        }
    }
    Ok(to)
}

/// The owner's main mailbox and, when verified, the owner's backup: the backup follows its main
/// in [`crate::backup_address::notice_addresses`], before any other member's main mailbox.
async fn owner_addresses(
    db: &mut PgConnection,
    owner: TeamMember,
) -> Result<Vec<Uuid>, HandlerError> {
    let business = owner.business;
    let all = crate::backup_address::notice_addresses(db, business, NoticePurpose::Cards)
        .await
        .map_err(|_| FAILED)?;
    let mains: Vec<Uuid> = members(db, business)
        .await
        .map_err(|_| FAILED)?
        .iter()
        .map(|m| m.mailbox)
        .collect();
    let from = all
        .iter()
        .position(|m| *m == owner.mailbox)
        .unwrap_or(all.len());
    let backups = all.iter().skip(from + 1).take_while(|m| !mains.contains(m));
    Ok(std::iter::once(owner.mailbox)
        .chain(backups.copied())
        .collect())
}

/// BIZ-033, JOB-006, D-3640, D-7657: whether the phone `task` names still waits, with the number
/// it was queued for, and its linking member is still on the team. Not when it was approved,
/// declined or dropped with its member, nor when its number changed since: that one has its own
/// task, so an email held up for long never arrives stale.
async fn waiting(
    db: &mut PgConnection,
    task: &Claimed,
    team: &[TeamMember],
) -> Result<bool, HandlerError> {
    let (business, member, line) = (
        id(task, "business")?,
        id(task, "member")?,
        id(task, "line")?,
    );
    let set_at = match task.payload.get("number_set_at") {
        Some(at) => Some(
            at.as_str()
                .and_then(|at| at.parse::<Timestamp>().ok())
                .ok_or(MALFORMED)?,
        ),
        None => None,
    };
    let phones = waiting_phones(db, business).await.map_err(|_| FAILED)?;
    let phone = phones.iter().find(|p| p.line == line);
    let current = phone.is_some_and(|p| set_at.is_none_or(|at| at == p.number_set_at));
    Ok(current && team.iter().any(|m| m.id == member))
}

/// BIZ-033, D-7657: how the owner's email names the member who linked the phone and the business;
/// read once the email is certain to go (D-4587).
async fn named<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    (task, team, owner): (&Claimed, &[TeamMember], TeamMember),
) -> Result<Named, HandlerError> {
    let member = id(task, "member")?;
    let member = match team.iter().find(|m| m.id == member) {
        Some(m) => mailer.directory.member_name(db, m.mailbox).await?,
        None => None,
    };
    let names = business_names(db, owner.business).await;
    let names = names.map_err(|_| FAILED)?;
    let business = names.map(|n| n.trade_name.unwrap_or(n.business_name));
    Ok(Named { member, business })
}

/// BIZ-033, JOB-006: the phone-linked words with the names read before and the owner's Approve
/// link; `None` (nothing to send) when the phone is no longer [`waiting`].
async fn linked<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    (task, team, owner): (&Claimed, &[TeamMember], TeamMember),
    (spanish, named): (bool, &Named),
) -> Result<Option<[String; 2]>, HandlerError> {
    if !waiting(db, task, team).await? {
        return Ok(None);
    }
    let (line, now) = (id(task, "line")?, mailer.clock.now());
    let target = (owner.business, owner.id, line);
    let link = mailer.directory.approve_link(db, target, now).await?;
    let names = (named.member.as_deref(), named.business.as_deref());
    let link = link.expose_secret();
    Ok(Some(phone_linked_words(spanish, names, link)))
}

/// BIZ-050, D-2596: the license-change words from the payload's job type pairs, reason and pause.
fn license(task: &Claimed, spanish: bool) -> Result<[String; 2], HandlerError> {
    let pairs = |field: &str| -> Result<Vec<JobTypeChoice>, HandlerError> {
        let list = task.payload[field].as_array().ok_or(MALFORMED)?;
        list.iter()
            .map(|p| match (p[0].as_str(), p[1].as_str()) {
                (Some(c), Some(t)) => Ok(JobTypeChoice::new(c, t)),
                _ => Err(MALFORMED),
            })
            .collect()
    };
    let dropped = task.payload["dropped_classes"]
        .as_array()
        .ok_or(MALFORMED)?;
    let dropped = dropped.iter().map(|class| class.as_str().ok_or(MALFORMED));
    let dropped = dropped.collect::<Result<Vec<&str>, HandlerError>>()?;
    let change = Reapplied {
        removed: pairs("removed")?,
        offered: pairs("offered")?,
        paused: task.payload["paused"].as_bool().ok_or(MALFORMED)?,
    };
    Ok(license_change_words(spanish, &change, &dropped))
}

/// LIC-008, D-4310: the license-unknown words from the payload's `since` and `pause_at` (Unix
/// seconds) and `paused`.
fn unknown(task: &Claimed, spanish: bool) -> Result<[String; 2], HandlerError> {
    let at = |field: &str| -> Result<Timestamp, HandlerError> {
        let second = task.payload[field].as_i64().ok_or(MALFORMED)?;
        Timestamp::from_second(second).map_err(|_| MALFORMED)
    };
    let paused = task.payload["paused"].as_bool().ok_or(MALFORMED)?;
    Ok(license_unknown_words(
        spanish,
        (at("since")?, at("pause_at")?),
        paused,
    ))
}

/// The Spanish month names, for a date in the license-unknown email.
const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// LIC-008, BIZ-018, D-4310: the owner's email for [`LICENSE_UNKNOWN_KIND`] as `[subject, body]`,
/// in Spanish when `spanish`: the ROC license could not be checked on the state list since the
/// Arizona day of `since` because the list did not load, which says nothing about the license;
/// job cards pause at `pause_at` (Arizona time) until it can be, or are paused already when
/// `paused`; nothing is needed if the license is Active. No license number, contact value or
/// link (cold read and copy panel, WORD-028, WORD-029).
#[must_use]
pub fn license_unknown_words(
    spanish: bool,
    (since, pause_at): (Timestamp, Timestamp),
    paused: bool,
) -> [String; 2] {
    let (since, at) = (arizona_time(since), arizona_time(pause_at));
    let hour = at.strftime("%-I:%M").to_string();
    if spanish {
        let b = brand().es().short_name().to_owned();
        let day = |z: &jiff::Zoned| {
            let month = MESES[usize::from(z.month().unsigned_abs()).saturating_sub(1) % 12];
            format!("{} de {month}", z.day())
        };
        let half = if at.hour() < 12 { "a. m." } else { "p. m." };
        let when = format!("{}, a las {hour} {half}, hora de Arizona", day(&at));
        let then = if paused {
            format!(
                "El {when}, todavía no habíamos podido revisarla. Por eso sus tarjetas de trabajo están en pausa hasta que podamos."
            )
        } else {
            format!(
                "Puede que el {when}, todavía no podamos revisarla. En ese caso, sus tarjetas de trabajo quedarán en pausa hasta que podamos."
            )
        };
        let body = format!(
            "No hemos podido revisar su licencia del ROC en la lista del estado desde el {}.\n\nLa lista del estado no nos cargó. Eso no dice nada sobre su licencia.\n\n{then}\n\nSi su licencia está activa, no tiene que hacer nada.",
            day(&since)
        );
        return [format!("{b}: No pudimos revisar su licencia del ROC"), body];
    }
    let b = brand().short_name().to_owned();
    let half = if at.hour() < 12 { "a.m." } else { "p.m." };
    let when = format!("{hour} {half} on {}, Arizona time", at.strftime("%b %-d"));
    let then = if paused {
        format!("We still couldn't check it by {when}. So your job cards are paused until we can.")
    } else {
        format!("If we can't by {when}, we'll pause your job cards until we can.")
    };
    let body = format!(
        "We haven't been able to check your ROC license on the state's list since {}.\n\nThe state's list didn't load for us. That says nothing about your license.\n\n{then}\n\nIf your license is Active, you don't need to do anything.",
        since.strftime("%b %-d")
    );
    [format!("{b}: We couldn't check your ROC license"), body]
}

const ADDRESS_CHANGED: &str = "business_address_changed";

/// Stores `words` to `mailbox` (SEC-018: one row and one provider key per template, mailbox,
/// business and task): the row and whether it is new.
async fn queue<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    (mailbox, spanish): (Uuid, bool),
    (template, subject_ids, [subject, body]): (&str, [Uuid; 2], &[String; 2]),
) -> Result<(Uuid, bool), HandlerError> {
    let (postal, kind) = (mailer.postal.0.as_str(), mailer.postal.1);
    let lines: Vec<String> = body.split("\n\n").map(str::to_owned).collect();
    let ids = (template, mailbox, subject_ids.as_slice());
    let now = mailer.clock.now();
    let language = if spanish { Language::Es } else { Language::En };
    let (row, new) = queue_account_email_in(
        db,
        language,
        (&mailer.secret, (postal, kind)),
        ids,
        (subject, &lines),
        now,
    )
    .await
    .map_err(|_| FAILED)?;
    if new && template == ADDRESS_CHANGED {
        mailer
            .directory
            .retain_old_mailbox(db, mailbox, now)
            .await?;
    }
    Ok((row, new))
}

/// Sends stored email `row` to `to`; [`Ran::Done`] once the provider took it now or earlier
/// (SEC-018), or once the row is closed unsent for good (D-7412): refused now (`send_email` dropped
/// it with its alert, D-4327), or found closed on a retry ([`EmailError::RecipientKind`] on a
/// business row means it was dropped or expired before). [`Ran::WaitUntil`] while the provider
/// holds it (D-7418, L-2837).
async fn send<E: EmailAdapter + Send + Sync, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    row: Uuid,
    to: &SecretString,
) -> Result<Ran, HandlerError> {
    let now = mailer.clock.now();
    let keys = (&mailer.secret, &mailer.provider, mailer.limit);
    match send_email(db, keys, row, EmailTo::Business(to.expose_secret()), now).await {
        Ok(EmailSent::Sent(_) | EmailSent::AlreadySent)
        | Err(EmailError::Refused | EmailError::RecipientKind) => Ok(Ran::Done),
        Ok(EmailSent::Waiting(until)) => Ok(Ran::WaitUntil(until)),
        Err(_) => Err(FAILED),
    }
}

#[cfg(test)]
mod tests {
    //! L-2836: a license-change task naming a class of the wrong type is refused, never sent short.

    use laftly_core::api::Claimed;
    use serde_json::{Value, json};

    use super::{LICENSE_CHANGE_KIND, license};

    fn words(dropped: Value) -> bool {
        let payload =
            json!({"removed": [], "offered": [], "paused": false, "dropped_classes": dropped});
        let task = Claimed {
            id: 1,
            kind: LICENSE_CHANGE_KIND.to_owned(),
            payload,
            attempts: 1,
        };
        license(&task, false).is_ok()
    }

    #[test]
    fn every_dropped_class_must_be_a_word() {
        assert!(words(json!([])) && words(json!(["R-37"])));
        assert!(!words(json!(["R-37", 11])) && !words(json!([null])));
    }
}
