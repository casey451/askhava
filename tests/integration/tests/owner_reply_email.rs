//! OPS-036, D-6594: an owner reply goes once to each intended address through the real drain,
//! with the exact screened words in plain text and escaped in the accessible HTML layout.
//! All contact details, IDs and replies in these tests are fake.

use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use askhava_businesses::api::{add_owner, create};
use askhava_core::api::{Claimed, Clock, brand};
use askhava_messaging::api::{
    Audience, DailyLimit, EMAIL_DUE_KIND, EmailClass, EmailDrain, Language, MailboxKind, NewEmail,
    Notice, PostalAddress, Recipient, queue_email, run_email_due,
};
use askhava_privacy::api::{NewContact, Vault, mailbox_for, store_contact};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

#[path = r"../../../app/server/src/email_due.rs"]
mod server_email_due;
use server_email_due::NoticeAddresses;

const HOME: &str = "homeowner@example.test";
const BUSINESS: &str = "business@example.test";
const WORDS: &str = "Here is the requested update.";
const ESCAPED_WORDS: &str = "The literal text is <b>&\"'";
const TEMPLATE: &str = "owner_reply";

struct FixedClock(Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

struct Delivery {
    to: String,
    subject: String,
    plain: String,
    html: String,
}

#[derive(Clone, Default)]
struct Mail(Arc<Mutex<Vec<Delivery>>>);

impl EmailAdapter for Mail {
    async fn send_email(
        &self,
        _: &IdempotencyKey,
        email: &Email<'_>,
    ) -> Result<String, AdapterError> {
        let mut sent = self.0.lock().expect("mail");
        sent.push(Delivery {
            to: email.to.to_owned(),
            subject: email.subject.to_owned(),
            plain: email.text.to_owned(),
            html: email.html.to_owned(),
        });
        Ok(format!("re_fake_{}", sent.len()))
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

fn secret(value: &str) -> SecretString {
    SecretString::from(value.to_owned())
}

fn vault() -> Arc<Vault> {
    let key = |b: u8| secret(&format!("1:{}", STANDARD.encode([b; 32])));
    let url = secret("postgres://askhava_app@db.invalid/askhava");
    Arc::new(Vault::new(&key(0x51), &key(0x61), &url).expect("vault"))
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + seconds).expect("time")
}

async fn recipients(db: &mut PgConnection, vault: &Vault) -> (Uuid, Uuid, Uuid) {
    let contact = NewContact {
        name: Some(secret("Ada Example")),
        phone: Some(secret("+19285550142")),
        email: Some(secret(HOME)),
        address: None,
        onsite_contact: None,
    };
    let home = store_contact(db, vault, &contact).await.expect("contact");
    let business = create(db, false, at(0)).await.expect("business");
    let mailbox = mailbox_for(db, vault, BUSINESS).await.expect("mailbox");
    add_owner(db, business, mailbox, at(0))
        .await
        .expect("owner");
    (home, business, mailbox)
}

fn email_key() -> SecretString {
    secret("fake-id-secret-for-tests")
}

async fn queue(
    db: &mut PgConnection,
    (id, audience, language): (Uuid, Audience, Language),
    subjects: &[Uuid],
    words: &str,
) -> Uuid {
    let postal =
        PostalAddress::new("PO Box 100, Faketown, AZ 00000", MailboxKind::PoBox).expect("postal");
    let url = format!("https://{}/", brand().domain());
    let to = Recipient {
        id,
        audience,
        language,
        manage_url: &url,
    };
    let email = NewEmail {
        template_id: TEMPLATE,
        subject: subjects,
        class: EmailClass::Notice,
        notice: Notice::OwnerReply { words },
    };
    let key = email_key();
    let args = (&key, &postal);
    let (row, created) = queue_email(db, args, &to, &email, at(0))
        .await
        .expect("queue");
    assert!(created);
    let duplicate = queue_email(db, args, &to, &email, at(0))
        .await
        .expect("repeat queue");
    assert_eq!(duplicate, (row, false));
    row
}

async fn drain(pool: &PgPool, vault: &Arc<Vault>, mail: &Mail, seconds: i64) {
    let resolver = NoticeAddresses::new(Arc::clone(vault), None);
    let keys = (
        email_key(),
        mail.clone(),
        DailyLimit::new(100, 90).expect("limit"),
    );
    let drain = EmailDrain::new(
        keys,
        (Arc::clone(vault), resolver),
        Arc::new(FixedClock(at(seconds))),
    );
    let task = Claimed {
        id: 1,
        kind: EMAIL_DUE_KIND.to_owned(),
        payload: serde_json::json!({}),
        attempts: 1,
    };
    run_email_due(pool.clone(), Some(Arc::new(drain)), task)
        .await
        .expect("drain");
}

/// Normalize equivalent HTML entities, not literal characters: raw markup cannot pass the check.
fn canonical_html(html: &str) -> String {
    html.replace("&#60;", "&lt;")
        .replace("&#62;", "&gt;")
        .replace("&#38;", "&amp;")
        .replace("&#34;", "&quot;")
        .replace("&#39;", "&apos;")
        .replace("&#x27;", "&apos;")
}

fn check(delivery: &Delivery, words: &str, html_words: &str) {
    let prefix = format!("Reply from the {} owner: ", brand().short_name());
    assert_eq!(
        delivery.plain.split_once("\n\n--\n").expect("footer").0,
        format!("{prefix}{words}")
    );
    assert_eq!(
        delivery.subject,
        format!("{}: The owner wrote back to you", brand().short_name())
    );
    assert!(delivery.html.contains("<html lang=\"en\">"));
    assert!(canonical_html(&delivery.html).contains(&format!("<p>{prefix}{html_words}</p>")));
}

/// The two recipients each receive only their own notice, even when enqueue and drain are repeated.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn owner_replies_reach_both_addresses_once(pool: PgPool) {
    let vault = vault();
    let mail = Mail::default();
    let mut db = pool.acquire().await.expect("db");
    let (home, business, mailbox) = recipients(&mut db, &vault).await;
    let home_row = queue(
        &mut db,
        (home, Audience::Homeowner, Language::En),
        &[Uuid::new_v4()],
        WORDS,
    )
    .await;
    let biz_row = queue(
        &mut db,
        (mailbox, Audience::Business, Language::En),
        &[business, Uuid::new_v4()],
        ESCAPED_WORDS,
    )
    .await;
    drain(&pool, &vault, &mail, 1).await;
    assert_eq!(mail.0.lock().expect("mail").len(), 2);
    drain(&pool, &vault, &mail, 180).await;
    for row in [home_row, biz_row] {
        let status: String =
            sqlx::query_scalar("SELECT status FROM messaging.email_outbox WHERE id = $1")
                .bind(row)
                .fetch_one(&mut *db)
                .await
                .expect("status");
        assert_eq!(status, "sent");
    }
    let sent = mail.0.lock().expect("mail");
    assert_eq!(sent.len(), 2);
    let home = sent.iter().find(|d| d.to == HOME).expect("home delivery");
    let biz = sent
        .iter()
        .find(|d| d.to == BUSINESS)
        .expect("business delivery");
    check(home, WORDS, WORDS);
    check(
        biz,
        ESCAPED_WORDS,
        "The literal text is &lt;b&gt;&amp;&quot;&apos;",
    );
    assert!(!biz.html.contains("<b>&"));
}

/// A11Y-034, D-7291: a Spanish recipient gets the Spanish subject and opening, as in the text
/// version (`portals::owner_help::reply_body`), inside `<html lang="es">`.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_spanish_recipient_gets_the_spanish_reply_email(pool: PgPool) {
    let vault = vault();
    let mail = Mail::default();
    let mut db = pool.acquire().await.expect("db");
    let (home, _, _) = recipients(&mut db, &vault).await;
    let words = "Aquí está la actualización que pidió.";
    queue(
        &mut db,
        (home, Audience::Homeowner, Language::Es),
        &[Uuid::new_v4()],
        words,
    )
    .await;
    drain(&pool, &vault, &mail, 1).await;
    let sent = mail.0.lock().expect("mail");
    assert_eq!(sent.len(), 1);
    let short = brand().es().short_name();
    let body = format!("Respuesta del dueño de {short}: {words}");
    assert_eq!(sent[0].subject, format!("{short}: El dueño le respondió"));
    assert_eq!(
        sent[0].plain.split_once("\n\n--\n").expect("footer").0,
        body
    );
    assert!(sent[0].html.contains("<html lang=\"es\">"));
    assert!(!sent[0].html.contains("Reply from the"));
}
