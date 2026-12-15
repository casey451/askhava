//! PICK-030, D-050, D-6778, D-6793, D-7277 (T632): an opted-out pick email (either of
//! `messaging::api::CONVERSATION_TEMPLATES`) goes through the real email drain to her conversation
//! address (`privacy.conversation_email`), read at send time under `(Messaging,
//! ConversationSend)`, never to the contact email; with none it is dropped unsent with one
//! IDs-only audit row; any other homeowner email still goes to the contact email. In PostgreSQL
//! with a recording stand-in for the email provider. All addresses, phones and IDs are fake.

use std::sync::{Arc, Mutex};

use askhava_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use askhava_core::api::{Claimed, Clock, brand};
use askhava_messaging::api::{
    Audience, CONVERSATION_TEMPLATES, DailyLimit, EMAIL_DUE_KIND, EmailClass, EmailDrain, Language,
    MailboxKind, NewEmail, Notice, PostalAddress, Recipient, queue_email, run_email_due,
};
use askhava_privacy::api::{NewContact, Vault, keep_conversation_address, store_contact};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

#[path = r"../../../app/server/src/email_due.rs"]
mod server_email_due;
use server_email_due::NoticeAddresses;

/// Her contact email (the page-pick address, D-050).
const CONTACT: &str = "contact.home@example.com";
/// Her conversation address.
const TALK: &str = "talk.home@example.com";
/// The new grant's audit and read-count action.
const SEND: &str = "vault_read.messaging.conversation_send";
/// Any other homeowner email's template.
const OTHER: &str = "owner_reply";

struct FixedClock(Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[derive(Clone, Default)]
struct Mail(Arc<Mutex<Vec<String>>>);

impl EmailAdapter for Mail {
    async fn send_email(
        &self,
        _: &IdempotencyKey,
        email: &Email<'_>,
    ) -> Result<String, AdapterError> {
        let mut sent = self.0.lock().expect("mail");
        sent.push(email.to.to_owned());
        Ok(format!("re_fake_{}", sent.len()))
    }

    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

impl Mail {
    fn sent(&self) -> Vec<String> {
        self.0.lock().expect("mail").clone()
    }
}

fn secret(value: &str) -> SecretString {
    SecretString::from(value.to_owned())
}

fn vault() -> Arc<Vault> {
    let key = |b: u8| secret(&format!("1:{}", STANDARD.encode([b; 32])));
    let url = secret("postgres://askhava_app@db.invalid/askhava");
    Arc::new(Vault::new(&key(0x63), &key(0x32), &url).expect("vault"))
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + seconds).expect("time")
}

/// A fake homeowner with a contact email and, when `talk`, a conversation address.
async fn homeowner(db: &mut PgConnection, vault: &Vault, talk: bool) -> Uuid {
    let contact = NewContact {
        name: None,
        phone: Some(secret("+19285550163")),
        email: Some(secret(CONTACT)),
        address: None,
        onsite_contact: None,
    };
    let home = store_contact(db, vault, &contact).await.expect("contact");
    if talk {
        let kept = keep_conversation_address(db, vault, home, TALK).await;
        assert!(kept.expect("keep"));
    }
    home
}

/// Queues one homeowner email under `template` (an existing notice carries it, D-7277).
async fn queue(db: &mut PgConnection, home: Uuid, template: &str) -> Uuid {
    let postal =
        PostalAddress::new("PO Box 632, Faketown, AZ 00000", MailboxKind::PoBox).expect("postal");
    let url = format!("https://{}/", brand().domain());
    let to = Recipient {
        id: home,
        audience: Audience::Homeowner,
        language: Language::En,
        manage_url: &url,
    };
    let email = NewEmail {
        template_id: template,
        subject: &[Uuid::new_v4()],
        class: EmailClass::Notice,
        notice: Notice::OwnerReply {
            words: "A fake note.",
        },
    };
    let key = secret("fake-id-secret-for-tests-t632");
    queue_email(db, (&key, &postal), &to, &email, at(0))
        .await
        .expect("queue")
        .0
}

async fn drain(pool: &PgPool, vault: &Arc<Vault>, mail: &Mail) {
    let resolver = NoticeAddresses::new(Arc::clone(vault), None);
    let keys = (
        secret("fake-id-secret-for-tests-t632"),
        mail.clone(),
        DailyLimit::new(100, 90).expect("limit"),
    );
    let drain = EmailDrain::new(
        keys,
        (Arc::clone(vault), resolver),
        Arc::new(FixedClock(at(1))),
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

async fn status(db: &mut PgConnection, row: Uuid) -> String {
    sqlx::query_scalar("SELECT status FROM messaging.email_outbox WHERE id = $1")
        .bind(row)
        .fetch_one(db)
        .await
        .expect("status")
}

/// The audit rows of the new grant's action: subject kind, subject ID and field.
async fn send_audits(db: &mut PgConnection) -> Vec<(String, Uuid, Option<String>)> {
    sqlx::query_as(
        "SELECT subject_kind, subject_id, field FROM ops.audit_log WHERE action = $1 \
         ORDER BY id",
    )
    .bind(SEND)
    .fetch_all(db)
    .await
    .expect("audits")
}

async fn reads(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar(
        "SELECT coalesce(sum(reads), 0)::bigint FROM privacy.read_count WHERE action = $1",
    )
    .bind(SEND)
    .fetch_one(db)
    .await
    .expect("count")
}

/// PICK-030, D-050, D-6793: each opted-out pick email goes to her conversation address, never the
/// contact email, though both exist; each read is audited under the new grant (the field's name
/// on the conversation row only) and counted.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn an_opted_out_pick_email_goes_to_her_conversation_address(pool: PgPool) {
    let (vault, mail) = (vault(), Mail::default());
    let mut db = pool.acquire().await.expect("db");
    let home = homeowner(&mut db, &vault, true).await;
    let mut rows = Vec::new();
    for template in CONVERSATION_TEMPLATES {
        rows.push(queue(&mut db, home, template).await);
    }
    drain(&pool, &vault, &mail).await;
    assert_eq!(mail.sent(), vec![TALK.to_owned(), TALK.to_owned()]);
    for row in rows {
        assert_eq!(status(&mut db, row).await, "sent");
    }
    let held: Uuid =
        sqlx::query_scalar("SELECT id FROM privacy.conversation_email WHERE contact_id = $1")
            .bind(home)
            .fetch_one(&mut *db)
            .await
            .expect("row");
    let audits = send_audits(&mut db).await;
    let one = (
        "privacy.conversation_email".to_owned(),
        held,
        Some("email".to_owned()),
    );
    assert_eq!(audits, vec![one.clone(), one]);
    assert_eq!(reads(&mut db).await, 2);
    let text: String =
        sqlx::query_scalar("SELECT string_agg(row_to_json(a)::text, ' ') FROM ops.audit_log a")
            .fetch_one(&mut *db)
            .await
            .expect("audit text");
    assert!(!text.contains(TALK) && !text.contains(CONTACT));
}

/// D-7277: with no conversation address the email is dropped unsent, never sent to the contact
/// email, with one IDs-only audit row (her contact ID under `privacy.contact`, no field) and no
/// read counted.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn no_conversation_address_sends_nothing_and_audits_ids_only(pool: PgPool) {
    let (vault, mail) = (vault(), Mail::default());
    let mut db = pool.acquire().await.expect("db");
    let home = homeowner(&mut db, &vault, false).await;
    let row = queue(&mut db, home, CONVERSATION_TEMPLATES[0]).await;
    drain(&pool, &vault, &mail).await;
    assert!(mail.sent().is_empty());
    assert_eq!(status(&mut db, row).await, "dropped");
    let audits = send_audits(&mut db).await;
    assert_eq!(audits, vec![("privacy.contact".to_owned(), home, None)]);
    assert_eq!(reads(&mut db).await, 0);
    let contact_reads: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE action = 'vault_read.messaging.send'",
    )
    .fetch_one(&mut *db)
    .await
    .expect("contact reads");
    assert_eq!(contact_reads, 0);
}

/// D-6793: a homeowner email under any other template ID still goes to her contact email, and
/// the conversation reader is not called.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn any_other_homeowner_email_still_goes_to_the_contact_email(pool: PgPool) {
    let (vault, mail) = (vault(), Mail::default());
    let mut db = pool.acquire().await.expect("db");
    let home = homeowner(&mut db, &vault, true).await;
    let row = queue(&mut db, home, OTHER).await;
    drain(&pool, &vault, &mail).await;
    assert_eq!(mail.sent(), vec![CONTACT.to_owned()]);
    assert_eq!(status(&mut db, row).await, "sent");
    assert!(send_audits(&mut db).await.is_empty());
    assert_eq!(reads(&mut db).await, 0);
}
