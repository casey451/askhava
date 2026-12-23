//! Where a step's messages go: her phone by text, or the page's own reply.
//!
//! [`Seam`] is what every step needs of either way, [`TimingSink`] what the timing questions add.
//! Requirements: INT-006, INT-030, INT-039.

use laftly_messaging::api::Language;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use laftly_messaging::api::render;

use laftly_quotes::api::Coverage;

use crate::conversation::queue_text;
use crate::handlers::{PageReply, page_reply, queue_body};
use crate::models::IntakeError;
use crate::photos::{PhotoJob, photo_steps};
use crate::routing::{
    LinkedOutbox, Outcome, Request, Routing, ToPage, apply, apply_for_page, apply_job,
    tell_coverage, tell_coverage_for_page, tell_linked_coverage,
};
use crate::rules::Settings;
use crate::service::{
    Queued, TextIn, Trade, answer_how_soon, ask_how_soon, offer_emergency_choice,
};
use crate::zip_step::{ZipStep, answer_zip, answer_zip_for_page, ask_zip, ask_zip_for_page};

use super::timing::{hold_911, hold_911_for_page};

/// Transport choice for shared ZIP/trade steps. Neither output changes the other transport.
pub(crate) trait Templated {
    fn template(&self) -> &'static str;
}
impl Templated for Queued {
    fn template(&self) -> &'static str {
        self.template
    }
}
impl Templated for PageReply {
    fn template(&self) -> &'static str {
        self.template
    }
}
pub(crate) trait Seam {
    type Out: Templated;
    const PAGE: bool;
    /// The web chat session of the page sink; `None` for texts (the AI hand-off's scope, D-7308).
    fn page_session(&self) -> Option<Uuid>;
    async fn zip_question(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Self::Out, IntakeError>;
    async fn zip_reply(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<ZipStep<Self::Out>, IntakeError>;
    async fn coverage(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Coverage, Uuid),
        r: &Routing<'_>,
        linked: bool,
    ) -> Result<Option<Self::Out>, IntakeError>;
    async fn apply(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Outcome),
        r: &Routing<'_>,
        linked: Option<Uuid>,
    ) -> Result<Option<Self::Out>, IntakeError>;
    async fn body(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        template: &'static str,
        body: &str,
    ) -> Result<Self::Out, IntakeError>;
    async fn template(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: (&'static str, Language),
        on: bool,
    ) -> Result<Self::Out, IntakeError>;
}
pub(super) struct TextSink<'a>(pub(super) &'a SecretString);
pub(super) struct PageSink(pub(super) Uuid);
impl Seam for TextSink<'_> {
    type Out = Queued;
    const PAGE: bool = false;
    fn page_session(&self) -> Option<Uuid> {
        None
    }
    async fn zip_question(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Queued, IntakeError> {
        ask_zip(tx, self.0, r, s).await
    }
    async fn zip_reply(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<ZipStep<Queued>, IntakeError> {
        answer_zip(tx, self.0, r, s).await
    }
    async fn coverage(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Coverage, Uuid),
        r: &Routing<'_>,
        linked: bool,
    ) -> Result<Option<Queued>, IntakeError> {
        if linked {
            tell_linked_coverage(tx, self.0, t, r).await
        } else {
            tell_coverage(tx, self.0, t, r).await
        }
    }
    async fn apply(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Outcome),
        r: &Routing<'_>,
        linked: Option<Uuid>,
    ) -> Result<Option<Queued>, IntakeError> {
        if let Some(job) = linked {
            let sink = LinkedOutbox {
                secret: self.0,
                job,
            };
            return apply_job(tx, &sink, (t.0, t.1, job), r).await;
        }
        apply(tx, self.0, t, r).await
    }
    async fn body(
        &self,
        tx: &mut PgConnection,
        (msg, id): (&TextIn<'_>, Uuid),
        template: &'static str,
        body: &str,
    ) -> Result<Queued, IntakeError> {
        queue_body(
            tx,
            self.0,
            (msg.contact, template),
            &[id, msg.inbox_id],
            body,
        )
        .await
    }
    async fn template(
        &self,
        tx: &mut PgConnection,
        (msg, id): (&TextIn<'_>, Uuid),
        t: (&'static str, Language),
        on: bool,
    ) -> Result<Queued, IntakeError> {
        queue_text(tx, self.0, msg.contact, t, &[id, msg.inbox_id], on).await
    }
}
impl Seam for PageSink {
    type Out = PageReply;
    const PAGE: bool = true;
    fn page_session(&self) -> Option<Uuid> {
        Some(self.0)
    }
    async fn zip_question(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<PageReply, IntakeError> {
        ask_zip_for_page(tx, self.0, r, s).await
    }
    async fn zip_reply(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<ZipStep<PageReply>, IntakeError> {
        answer_zip_for_page(tx, self.0, r, s).await
    }
    async fn coverage(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Coverage, Uuid),
        r: &Routing<'_>,
        _linked: bool,
    ) -> Result<Option<PageReply>, IntakeError> {
        tell_coverage_for_page(tx, self.0, t, r).await
    }
    async fn apply(
        &self,
        tx: &mut PgConnection,
        t: (&Request<'_>, Outcome),
        r: &Routing<'_>,
        linked: Option<Uuid>,
    ) -> Result<Option<PageReply>, IntakeError> {
        if let Some(job) = linked {
            return apply_job(tx, &ToPage(self.0), (t.0, t.1, job), r).await;
        }
        apply_for_page(tx, self.0, t, r).await
    }
    async fn body(
        &self,
        tx: &mut PgConnection,
        (_, id): (&TextIn<'_>, Uuid),
        template: &'static str,
        body: &str,
    ) -> Result<PageReply, IntakeError> {
        page_reply(tx, (id, self.0), (template, body.to_owned())).await
    }
    async fn template(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: (&'static str, Language),
        on: bool,
    ) -> Result<PageReply, IntakeError> {
        let body = render(t.0, t.1, on, &[])
            .map_err(|_| IntakeError::Template)?
            .body;
        self.body(tx, r, t.0, &body).await
    }
}

/// INT-030, INT-006, INT-039: transport-specific operations of the shared timing walker.
pub(super) trait TimingSink: Seam {
    async fn soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Self::Out, IntakeError>;
    async fn answer_soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<(Vec<Self::Out>, bool), IntakeError>;
    async fn choice(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<Vec<Self::Out>, IntakeError>;
    async fn hold(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
        kind: u32,
    ) -> Result<Vec<Self::Out>, IntakeError>;
    async fn photos(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        about: PhotoJob<'_>,
        hear: bool,
    ) -> Result<Vec<Self::Out>, IntakeError>;
}
impl TimingSink for TextSink<'_> {
    async fn soon(
        &self,
        tx: &mut PgConnection,
        (msg, id): (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<Queued, IntakeError> {
        ask_how_soon(tx, self.0, msg, id, s).await
    }
    async fn answer_soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<(Vec<Queued>, bool), IntakeError> {
        let a = answer_how_soon(tx, self.0, r, t, s).await?;
        Ok((a.texts, a.read.is_some()))
    }
    async fn choice(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<Vec<Queued>, IntakeError> {
        offer_emergency_choice(tx, self.0, r, t, s).await
    }
    async fn hold(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        _: Settings,
        kind: u32,
    ) -> Result<Vec<Queued>, IntakeError> {
        Ok(hold_911(tx, self.0, r, kind).await?.into_iter().collect())
    }
    async fn photos(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        about: PhotoJob<'_>,
        hear: bool,
    ) -> Result<Vec<Queued>, IntakeError> {
        photo_steps(tx, self.0, r, about, hear).await
    }
}
impl TimingSink for PageSink {
    async fn soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        s: Settings,
    ) -> Result<PageReply, IntakeError> {
        crate::service::ask_how_soon_for_page(tx, (self.0, r.1), r.0, s).await
    }
    async fn answer_soon(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<(Vec<PageReply>, bool), IntakeError> {
        let a = crate::service::answer_how_soon_for_page(tx, (self.0, r.1), r.0, (t, s)).await?;
        Ok((a.replies, a.read.is_some()))
    }
    async fn choice(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        t: &Trade<'_>,
        s: Settings,
    ) -> Result<Vec<PageReply>, IntakeError> {
        crate::service::offer_emergency_choice_for_page(tx, (self.0, r.1), r.0, (t, s)).await
    }
    async fn hold(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        _: Settings,
        kind: u32,
    ) -> Result<Vec<PageReply>, IntakeError> {
        Ok(vec![hold_911_for_page(tx, (self.0, r.1), r.0, kind).await?])
    }
    async fn photos(
        &self,
        tx: &mut PgConnection,
        r: (&TextIn<'_>, Uuid),
        about: PhotoJob<'_>,
        hear: bool,
    ) -> Result<Vec<PageReply>, IntakeError> {
        crate::photos::page_photo_steps(tx, self.0, r, about, hear).await
    }
}
