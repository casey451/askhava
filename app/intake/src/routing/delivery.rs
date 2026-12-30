//! Delivers routing responses to the outbox or the web page.
//! Requirements: CON-021, LIC-018, TXT-011, TXT-034.

use super::*;

/// One reply a step hands over (TXT-011, TXT-034): [`ToOutbox`] queues it through the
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

/// The text path: the reply goes to the guarded outbox (CON-021).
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
pub(super) async fn queue<S: Sink>(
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

/// LIC-018: tenant placement and owner requests to let a property.
pub(super) const PLACEMENT: &[&str] = &[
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
pub(super) fn asks_to_lease(folded: &str) -> bool {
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
