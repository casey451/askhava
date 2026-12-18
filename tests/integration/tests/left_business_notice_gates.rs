//! T930 — TD-BIZ-14, TD-PRIV-29; C05/C07; D-6225, D-6104, D-3045, D-4673. Fake data only.
use askhava_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use askhava_businesses::api::{Acting, Roles, add_member, add_owner, create, set_roles};
use askhava_core::api::{Claimed, MIGRATOR, ManualClock};
use askhava_messaging::api::{DailyLimit, EMAIL_DUE_KIND, EmailDrain, run_email_due};
use askhava_privacy::api::{Vault, mailbox_for};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use std::sync::{Arc, Mutex};

/// Actual composition resolver, as in email_due.rs.
#[path = r"../../../app/server/src/email_due.rs"]
mod server_email_due;
use server_email_due::NoticeAddresses;

const OWNER: &str = "zelda.owner@example.invalid";
const MEMBER: &str = "zelda.member@example.invalid";
const BACKUP: &str = "zelda.backup@example.invalid";

/// Fixed clock at the queue instant.
fn at() -> Timestamp {
    "2026-11-10T19:00:00Z".parse().expect("time")
}

/// Test-only vault with the same keys for queue and drain.
fn vault() -> Arc<Vault> {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Arc::new(Vault::new(&key(0x51), &key(0x61), &url).expect("vault"))
}

/// Records recipient and subject without exposing either in assertions.
#[derive(Clone, Default)]
struct Mail(Arc<Mutex<Vec<(String, String)>>>);

impl EmailAdapter for Mail {
    /// Records one fake provider call.
    async fn send_email(&self, _: &IdempotencyKey, e: &Email<'_>) -> Result<String, AdapterError> {
        let mut calls = self.0.lock().expect("lock");
        calls.push((e.to.to_owned(), e.subject.to_owned()));
        Ok(format!("re_fake_{}", calls.len()))
    }
    /// No external suppression service.
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// A business with an owner, a member with both roles and the member's verified backup.
async fn team(db: &mut PgConnection, v: &Vault) -> (Acting, Uuid, [Uuid; 3]) {
    let b = create(db, false, at()).await.expect("business");
    sqlx::query("UPDATE businesses.business SET status = 'active' WHERE id = $1")
        .bind(b)
        .execute(&mut *db)
        .await
        .expect("active fixture");
    let mut boxes = [Uuid::nil(); 3];
    for (i, address) in [OWNER, MEMBER, BACKUP].into_iter().enumerate() {
        boxes[i] = mailbox_for(db, v, address).await.expect("mailbox");
    }
    let owner = Acting {
        business: b,
        member: add_owner(db, b, boxes[0], at()).await.expect("owner"),
    };
    let member = add_member(db, owner, boxes[1], Roles::BOTH, at())
        .await
        .expect("member");
    sqlx::query("INSERT INTO businesses.backup_address (business_id, member_id, mailbox_id, requested_by, sent_at, verified_at) VALUES ($1, $2, $3, $2, now(), now())")
        .bind(b).bind(member).bind(boxes[2]).execute(&mut *db).await.expect("backup");
    (owner, member, boxes)
}

/// A previously rendered business email, exactly the row shape used by email_due.rs.
async fn queue(
    db: &mut PgConnection,
    business: Uuid,
    mailbox: Uuid,
    template: &str,
    subject: &str,
) -> Uuid {
    sqlx::query_scalar("INSERT INTO messaging.email_outbox (idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, class, subject, html, plain, not_before, queued_at) VALUES (encode(sha256(gen_random_uuid()::text::bytea), 'hex'), $1, $2, 'business', $3, 'notice', $4, 'fake body', 'fake body', to_timestamp($5), to_timestamp($5)) RETURNING id")
        .bind(template).bind(mailbox).bind(&[business][..]).bind(subject).bind(at().as_second() as f64)
        .fetch_one(db).await.expect("queue")
}

/// Drives the production drain and returns the recording adapter.
async fn drain(pool: &PgPool, vault: Arc<Vault>) -> Mail {
    let mail = Mail::default();
    let resolver = NoticeAddresses::new(Arc::clone(&vault), None);
    let clock: Arc<dyn askhava_core::api::Clock> =
        Arc::new(ManualClock::new(at() + SignedDuration::from_secs(1)));
    let keys = (
        SecretString::from("fake-id-secret-for-tests".to_owned()),
        mail.clone(),
        DailyLimit::new(100, 90).expect("limit"),
    );
    let drain = Arc::new(EmailDrain::new(keys, (vault, resolver), clock));
    let task = Claimed {
        id: 1,
        kind: EMAIL_DUE_KIND.to_owned(),
        payload: serde_json::json!({}),
        attempts: 1,
    };
    run_email_due(pool.clone(), Some(drain), task)
        .await
        .expect("drain");
    mail
}

/// Check stored disposition and actual delivery, without printing mailbox addresses.
async fn check(pool: &PgPool, mail: &Mail, row: Uuid, to: &str, subject: &str, sent: bool) {
    let status: String =
        sqlx::query_scalar("SELECT status FROM messaging.email_outbox WHERE id = $1")
            .bind(row)
            .fetch_one(pool)
            .await
            .expect("status");
    assert_eq!(status, if sent { "sent" } else { "dropped" });
    let calls = mail.0.lock().expect("lock");
    let n = calls
        .iter()
        .filter(|(address, tag)| address == to && tag == subject)
        .count();
    assert_eq!(n, usize::from(sent), "provider calls for this row");
}

/// Queues a role-specific row for each mailbox before the member loses billing.
async fn demotion(pool: PgPool, template: &str) {
    let v = vault();
    let mut db = pool.acquire().await.expect("db");
    let (owner, member, boxes) = team(&mut db, &v).await;
    let mut ids = Vec::new();
    for mailbox in boxes {
        ids.push(queue(&mut db, owner.business, mailbox, template, "role notice").await);
    }
    let card = queue(
        &mut db,
        owner.business,
        boxes[1],
        "job_card_notice",
        "card control",
    )
    .await;
    let backup_card = queue(
        &mut db,
        owner.business,
        boxes[2],
        "job_card_notice",
        "backup control",
    )
    .await;
    set_roles(
        &mut db,
        owner,
        member,
        Roles::new(true, false).expect("roles"),
    )
    .await
    .expect("demote");
    drop(db);
    let mail = drain(&pool, v).await;
    check(&pool, &mail, card, MEMBER, "card control", true).await;
    check(&pool, &mail, backup_card, BACKUP, "backup control", true).await;
    check(&pool, &mail, ids[0], OWNER, "role notice", true).await;
    check(&pool, &mail, ids[1], MEMBER, "role notice", false).await;
    check(&pool, &mail, ids[2], BACKUP, "role notice", false).await;
}

/// TD-BIZ-14, C05: a queued pick must respect the current role, including backup mailboxes.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c05_pick_notice_checks_current_role(pool: PgPool) {
    demotion(pool, "pick_notice").await;
}

/// TD-BIZ-14, C05: a queued money notice must respect the current role.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c05_money_notice_checks_current_role(pool: PgPool) {
    demotion(pool, "card_fix_notice").await;
}

/// TD-BIZ-14, C05: a money notice's no-time variant (FEE-038) keeps its timed template's purpose.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c05_untimed_money_notice_checks_current_role(pool: PgPool) {
    demotion(pool, "card_fix_notice_untimed").await;
}

/// TD-PRIV-29, C05: unmapped templates retain the existing current-membership rule.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c05_unmapped_notice_keeps_membership_fallback(pool: PgPool) {
    let v = vault();
    let mut db = pool.acquire().await.expect("db");
    let (owner, member, boxes) = team(&mut db, &v).await;
    let unknown = "fake_unmapped_t930";
    let row = queue(&mut db, owner.business, boxes[1], unknown, "fallback").await;
    let backup = queue(
        &mut db,
        owner.business,
        boxes[2],
        unknown,
        "backup fallback",
    )
    .await;
    let stranger = mailbox_for(&mut db, &v, "stranger@example.invalid")
        .await
        .expect("mailbox");
    let gone = queue(&mut db, owner.business, stranger, unknown, "stranger").await;
    set_roles(
        &mut db,
        owner,
        member,
        Roles::new(true, false).expect("roles"),
    )
    .await
    .expect("demote");
    drop(db);
    let mail = drain(&pool, v).await;
    check(&pool, &mail, row, MEMBER, "fallback", true).await;
    check(&pool, &mail, backup, BACKUP, "backup fallback", true).await;
    check(
        &pool,
        &mail,
        gone,
        "stranger@example.invalid",
        "stranger",
        false,
    )
    .await;
}

/// TD-BIZ-14, C05: account notices go to the owner's main mailbox, never the owner's backup.
#[sqlx::test(migrator = "MIGRATOR")]
async fn c05_account_notice_never_uses_backup(pool: PgPool) {
    let v = vault();
    let mut db = pool.acquire().await.expect("db");
    let (owner, _, boxes) = team(&mut db, &v).await;
    sqlx::query("UPDATE businesses.backup_address SET member_id = $1, requested_by = $1 WHERE business_id = $2")
        .bind(owner.member).bind(owner.business).execute(&mut *db).await.expect("owner backup");
    let main = queue(
        &mut db,
        owner.business,
        boxes[0],
        "business_welcome",
        "account main",
    )
    .await;
    let backup = queue(
        &mut db,
        owner.business,
        boxes[2],
        "business_welcome",
        "account backup",
    )
    .await;
    // Self-sending account rows are eligible for the drain only once held (D-4196).
    sqlx::query("UPDATE messaging.email_outbox SET waiting_for = 'daily_limit' WHERE id = ANY($1)")
        .bind(&[main, backup][..])
        .execute(&mut *db)
        .await
        .expect("held");
    drop(db);
    let mail = drain(&pool, v).await;
    check(&pool, &mail, main, OWNER, "account main", true).await;
    check(&pool, &mail, backup, BACKUP, "account backup", false).await;
}

mod sms {
    use std::sync::{Arc, Mutex};

    use askhava_adapters::api::{AdapterError, IdempotencyKey, SentText, SmsAdapter};
    use askhava_businesses::api::{ConsentChannel, add_owner, create, may_text, record_consent};
    use askhava_core::api::{Clock, ManualClock, WorkerId, claim};
    use askhava_messaging::api::{
        EmailError, LinePhones, NewText, OutboxSender, PhoneUnread, Relation, SendChecks,
        SendingNumber, enqueue, run_send_due, schedule_send_due, sender_add,
    };
    use askhava_privacy::api::{BusinessPurpose, Vault, read_staff_phone, store_staff_phone};
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use jiff::{SignedDuration, Timestamp};
    use secrecy::SecretString;
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    const SHOP: &str = "+19285550142";
    const STAY: &str = "+19285550143";
    const HOMEOWNER_LINE: &str = "+19285550100";
    const BUSINESS_LINE: &str = "+19285550101";
    /// Noon in Arizona and 11 a.m. in Los Angeles.
    const NOON: &str = "2026-11-10T19:00:00Z";
    const READS: &str = "SELECT count(*) FROM ops.audit_log WHERE action = $1";

    /// A fake carrier that records each call's `(to, from)`.
    #[derive(Clone, Default)]
    struct FakeCarrier(Arc<Mutex<Vec<(String, String)>>>);

    impl SmsAdapter for FakeCarrier {
        /// Records a fake SMS.
        async fn send_text(
            &self,
            _key: &IdempotencyKey,
            to: &str,
            from: &str,
            _body: &str,
        ) -> Result<SentText, AdapterError> {
            let mut calls = self.0.lock().expect("lock");
            calls.push((to.to_owned(), from.to_owned()));
            Ok(SentText {
                sid: format!("SM{:032}", calls.len()),
                status: "queued".to_owned(),
            })
        }
    }

    /// The composition's gate and reader: `businesses::api::may_text` and the vault's phone read
    /// under `BusinessText`, as `server`'s `NoticeChecks` and `business_text_phone` are.
    struct Side;

    impl SendChecks for Side {
        /// Uses the real consent gate.
        async fn may_text(
            &self,
            conn: &mut PgConnection,
            business: Uuid,
            phone: Uuid,
        ) -> Result<bool, askhava_messaging::api::EmailError> {
            may_text(conn, business, phone)
                .await
                .map_err(|_| askhava_messaging::api::EmailError::Database)
        }

        /// No acceptance deadline for these rows.
        async fn accept_by(
            &self,
            _: &mut PgConnection,
            _: Uuid,
            _: Timestamp,
        ) -> Result<Option<Timestamp>, EmailError> {
            Ok(None)
        }
    }

    impl LinePhones for Side {
        /// Reads the sealed staff phone through the real vault.
        async fn phone(
            &self,
            conn: &mut PgConnection,
            line: Uuid,
        ) -> Result<SecretString, PhoneUnread> {
            read_staff_phone(conn, &vault(), BusinessPurpose::BusinessText, line)
                .await
                .map_err(|_| PhoneUnread::Never)
        }
    }

    /// Parses the test instant.
    fn at(s: &str) -> Timestamp {
        s.parse().expect("timestamp")
    }

    /// Fake idempotency key.
    fn secret() -> SecretString {
        SecretString::from("fake-id-secret-for-tests".to_owned())
    }

    /// Fake vault.
    fn vault() -> Vault {
        let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
        let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
        Vault::new(&key(0x51), &key(0x61), &url).expect("vault")
    }

    /// A business with an owner and one linked phone at `number` (directory digest and sealed
    /// number), its CON-019 text box ticked when `consented`. Returns the phone's line ID.
    async fn linked(db: &mut PgConnection, number: &str, consented: bool) -> Uuid {
        let t = at(NOON);
        let b = create(db, false, t).await.expect("business");
        sqlx::query("UPDATE businesses.business SET status = 'active' WHERE id = $1")
            .bind(b)
            .execute(&mut *db)
            .await
            .expect("active fixture");
        let owner = add_owner(db, b, Uuid::new_v4(), t).await.expect("owner");
        let line: Uuid = sqlx::query_scalar(
            "INSERT INTO businesses.staff_phone (business_id, linked_by, linked_at) \
             VALUES ($1, $2, now()) RETURNING id",
        )
        .bind(b)
        .bind(owner)
        .fetch_one(&mut *db)
        .await
        .expect("phone");
        sender_add(db, &vault(), (b, line), number)
            .await
            .expect("directory");
        store_staff_phone(db, &vault(), line, number)
            .await
            .expect("number");
        if consented {
            record_consent(db, (b, owner, Some(line)), &[ConsentChannel::Text], true, t)
                .await
                .expect("box");
        }
        line
    }

    /// Switches the business line on or off (TXT-035), as the owner portal's stored row does.
    async fn switch(db: &mut PgConnection, on: bool) {
        sqlx::query(
            "INSERT INTO messaging.mode_state (audience, texting_on, line_state, launch_channel, \
             actor_id, changed_at) VALUES ('business', $1, 'working', 'sms', $2, now())",
        )
        .bind(on)
        .bind(Uuid::from_u128(0x0a))
        .execute(db)
        .await
        .expect("switch");
    }

    /// Queues `template` about `subject` for `recipient`, a business row unless `homeowner`.
    async fn queue(
        db: &mut PgConnection,
        template: &str,
        ids: (Uuid, Uuid),
        homeowner: bool,
    ) -> Uuid {
        let text = NewText {
            template_id: template,
            subject: &[ids.1],
            recipient: ids.0,
            relation: if homeowner {
                Relation::OpenRequest
            } else {
                Relation::Business
            },
            body: "fake body",
        };
        enqueue(db, &secret(), &text).await.expect("queued").0
    }

    /// Runs the outbox sender once under `clock`, with the business side and `business` number
    /// when `built`. Returns the carrier's `(to, from)` calls.
    async fn run(
        pool: &PgPool,
        clock: Arc<dyn Clock>,
        (built, business): (bool, Option<&str>),
    ) -> Vec<(String, String)> {
        let carrier = FakeCarrier::default();
        let numbers = (SendingNumber::parse(HOMEOWNER_LINE).ok(), None);
        let plain = OutboxSender::new((secret(), vault()), carrier.clone(), numbers, clock.clone())
            .expect("sender");
        let mut db = pool.acquire().await.expect("connection");
        let now = at(NOON);
        schedule_send_due(&mut db, now).await.expect("schedule");
        drop(db);
        let owner = WorkerId::new(pool).await.expect("worker");
        let lease = SignedDuration::from_secs(60);
        let mut tasks = claim(pool, owner, now + lease, lease, 10)
            .await
            .expect("claim");
        let task = tasks.pop().expect("one run");
        let ran = if built {
            let number = business.and_then(|n| SendingNumber::parse(n).ok());
            let sender = plain.with_business((Side, Side), number);
            run_send_due(pool.clone(), Arc::new(sender), task).await
        } else {
            run_send_due(pool.clone(), Arc::new(plain), task).await
        };
        ran.expect("run");
        sqlx::query("DELETE FROM core.task")
            .execute(pool)
            .await
            .expect("clear");
        carrier.0.lock().expect("lock").clone()
    }

    /// Runs the sender at a fixed instant.
    async fn run_at(
        pool: &PgPool,
        when: &str,
        side: (bool, Option<&str>),
    ) -> Vec<(String, String)> {
        run(pool, Arc::new(ManualClock::new(at(when))), side).await
    }

    /// Reads stored delivery state.
    async fn status(pool: &PgPool, id: Uuid) -> (String, Option<Timestamp>) {
        let sql = "SELECT status, extract(epoch FROM not_before)::int8 FROM messaging.outbox \
                   WHERE id = $1";
        let row: (String, Option<i64>) = sqlx::query_as(sql)
            .bind(id)
            .fetch_one(pool)
            .await
            .expect("row");
        let held = row.1.map(|t| Timestamp::from_second(t).expect("time"));
        (row.0, held)
    }

    /// Counts audit rows for a fixed SQL statement.
    async fn count(pool: &PgPool, sql: &'static str, arg: &str) -> i64 {
        sqlx::query_scalar(sql)
            .bind(arg)
            .fetch_one(pool)
            .await
            .expect("count")
    }

    /// TD-PRIV-29, C07: a paused business (any status but `removed`) still passes the text gate.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn c07_paused_business_still_may_text(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let line = linked(&mut db, SHOP, true).await;
        let business: Uuid = sqlx::query_scalar(
            "UPDATE businesses.business SET status = 'paused', pause_reason = 'owner' WHERE id = \
             (SELECT business_id FROM businesses.staff_phone WHERE id = $1) RETURNING id",
        )
        .bind(line)
        .fetch_one(&mut *db)
        .await
        .expect("paused fixture");
        assert!(may_text(&mut db, business, line).await.expect("paused"));
    }

    /// TD-PRIV-29, C07: the leave happens after queueing and before the sender runs, without the purge.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn c07_left_business_text_expires_before_purge(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let gone = linked(&mut db, SHOP, true).await;
        let stay = linked(&mut db, STAY, true).await;
        switch(&mut db, true).await;
        let left_row = queue(
            &mut db,
            "job_card_notice",
            (gone, Uuid::from_u128(1)),
            false,
        )
        .await;
        let stay_row = queue(
            &mut db,
            "job_card_notice",
            (stay, Uuid::from_u128(2)),
            false,
        )
        .await;
        let business: Uuid =
            sqlx::query_scalar("SELECT business_id FROM businesses.staff_phone WHERE id = $1")
                .bind(gone)
                .fetch_one(&mut *db)
                .await
                .expect("business");
        assert!(
            may_text(&mut db, business, gone)
                .await
                .expect("before leave")
        );
        askhava_businesses::api::leave(&mut db, business, at(NOON))
            .await
            .expect("leave");
        drop(db);
        let calls = run_at(&pool, NOON, (true, Some(BUSINESS_LINE))).await;
        assert_eq!(status(&pool, stay_row).await.0, "sent");
        assert_eq!(status(&pool, left_row).await.0, "expired");
        assert_eq!(calls.len(), 1);
        assert!(
            calls
                .iter()
                .all(|(to, from)| to == STAY && from == BUSINESS_LINE)
        );
        assert_eq!(
            count(&pool, READS, "vault_read.server.business_text").await,
            1
        );
    }
}
