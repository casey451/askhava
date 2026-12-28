//! Clears a pick again when an emergency job's missing address arrives.
//!
//! A release that comes before the address shows nothing and uses up its proof. When the address is
//! in, `server` confirms the stored wait (`picks::api::awaiting_address`) and calls
//! [`reclear_release`] with the pick's ID and nothing else.
//!
//! A pick is cleared only from its own stored success or its own recorded $0 decision, never from a
//! page redirect or a value the caller brings. `payments` can't read the wait row, so that check is
//! the caller's. A test at the end of this file keeps `server` as the only caller.
//!
//! Requirements: INT-029, PICK-022, SEC-030.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::pick_fee::pick_fee;
use crate::release_proof::{Releasable, ReleaseError, no_fee_release};

/// Re-clears `pick` for the release that waited for its address (INT-029, PICK-022, SEC-030):
/// its stored charge success when it has a PaymentIntent, else its recorded $0 decision
/// for its own `payments.pick_fee` business and job. Call it only after
/// `picks::api::awaiting_address` found the pick's wait row, in the transaction that then settles.
///
/// The pick already had a proof once: that is what the wait row says.
///
/// # Errors
/// [`ReleaseError::PickEnded`] or [`ReleaseError::NotPaid`] for a paid pick (see
/// `Releasable::from_stored_success`); [`ReleaseError::NoFeeDecision`] for a pick with no intent
/// and no stored fee or $0 entry; [`ReleaseError::Database`].
pub async fn reclear_release(
    conn: &mut PgConnection,
    pick: Uuid,
) -> Result<Releasable, ReleaseError> {
    match Releasable::from_stored_success(conn, pick).await {
        Err(ReleaseError::WrongIntent) => {}
        other => return other,
    }
    let stored = pick_fee(conn, pick)
        .await
        .map_err(|_| ReleaseError::Database)?
        .ok_or(ReleaseError::NoFeeDecision)?;
    no_fee_release(conn, pick, (stored.business.0, stored.job)).await
}

/// TD-INT-39's `payments` cases: rows inserted directly, fake IDs only.
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use laftly_privacy::api::ReleaseBasis;
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};

    use super::reclear_release;
    use crate::release_proof::{Releasable, ReleaseError};

    const BUSINESS: Uuid = Uuid::from_u128(0xB0);
    const JOB: Uuid = Uuid::from_u128(0xC0);

    fn pi(pick: Uuid) -> String {
        format!("pi_{}", pick.simple())
    }

    async fn intent(db: &mut PgConnection, pick: Uuid) {
        sqlx::query!(
            "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents, \
             stripe_intent_id, emergency, created_at) VALUES ($1, $2, $3, 7500, $4, true, now())",
            pick,
            BUSINESS,
            JOB,
            pi(pick)
        )
        .execute(&mut *db)
        .await
        .expect("intent");
    }

    async fn end(db: &mut PgConnection, pick: Uuid) {
        sqlx::query!(
            "UPDATE payments.pick_intent SET ended_at = now() WHERE pick_id = $1",
            pick
        )
        .execute(&mut *db)
        .await
        .expect("end");
    }

    async fn attempt(db: &mut PgConnection, pick: Uuid, try_no: i32, code: &str) {
        sqlx::query!(
            "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at) \
             VALUES ($1, $2, gen_random_uuid(), $3, now())",
            pick,
            try_no,
            code
        )
        .execute(&mut *db)
        .await
        .expect("attempt");
    }

    async fn evidence(db: &mut PgConnection, pick: Uuid, (stripe, cents): (&str, i64)) {
        sqlx::query!(
            "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, \
             try_no, idempotency_label, stripe_customer_id, stripe_intent_id, amount_cents, \
             pressed_at, charged_at) SELECT $1, $2, $3, press_id, try_no, \
             $6, 'cus_fake1', $4, $5, now(), now() \
             FROM payments.charge_attempt WHERE pick_id = $1 AND try_no = 1",
            pick,
            BUSINESS,
            JOB,
            stripe,
            cents,
            format!("pick-{pick}-try1")
        )
        .execute(&mut *db)
        .await
        .expect("evidence");
    }

    /// A pick with a stored success: intent, one succeeded attempt and its evidence.
    async fn paid(db: &mut PgConnection, pick: Uuid) {
        intent(db, pick).await;
        attempt(db, pick, 1, "succeeded").await;
        evidence(db, pick, (&pi(pick), 7500)).await;
    }

    async fn cleared(db: &mut PgConnection, pick: Uuid) -> Result<Releasable, ReleaseError> {
        reclear_release(db, pick).await
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_int_39_a_stored_success_clears_exactly_that_pick(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let (pick, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        paid(&mut db, pick).await;
        intent(&mut db, other).await;
        let done = cleared(&mut db, pick).await.expect("cleared");
        assert_eq!(
            (done.pick(), done.basis()),
            (pick, ReleaseBasis::PaidCharge)
        );
        assert_eq!(cleared(&mut db, other).await, Err(ReleaseError::NotPaid));
        let unknown = Uuid::from_u128(3);
        assert_eq!(
            Releasable::from_stored_success(&mut db, unknown).await,
            Err(ReleaseError::WrongIntent)
        );
        assert_eq!(
            cleared(&mut db, unknown).await,
            Err(ReleaseError::NoFeeDecision)
        );
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_int_39_an_ended_refunded_or_disputed_pick_is_not_cleared(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let ended = Uuid::from_u128(10);
        paid(&mut db, ended).await;
        end(&mut db, ended).await;
        assert_eq!(cleared(&mut db, ended).await, Err(ReleaseError::PickEnded));
        let statuses = [
            "sending",
            "failed",
            "succeeded",
            "blocked",
            "pending",
            "canceled",
        ];
        for (n, status) in (11_u128..).zip(statuses) {
            let pick = Uuid::from_u128(n);
            paid(&mut db, pick).await;
            sqlx::query!(
                "INSERT INTO payments.refund (pick_id, trigger, status, tries, requested_at) \
                 VALUES ($1, 'unreachable', $2, 1, now())",
                pick,
                status
            )
            .execute(&mut *db)
            .await
            .expect("refund");
            assert_eq!(
                cleared(&mut db, pick).await,
                Err(ReleaseError::PickEnded),
                "{status}"
            );
        }
        let disputed = Uuid::from_u128(20);
        paid(&mut db, disputed).await;
        sqlx::query!(
            "INSERT INTO payments.dispute (stripe_dispute_id, pick_id, amount_cents, due_at, \
             opened_at) VALUES ('dp_fake20', $1, 7500, now(), now())",
            disputed
        )
        .execute(&mut *db)
        .await
        .expect("dispute");
        assert_eq!(
            cleared(&mut db, disputed).await,
            Err(ReleaseError::PickEnded)
        );
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_int_39_no_succeeded_latest_attempt_or_evidence_is_not_paid(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let none = Uuid::from_u128(30);
        intent(&mut db, none).await;
        assert_eq!(cleared(&mut db, none).await, Err(ReleaseError::NotPaid));
        let later = Uuid::from_u128(31);
        paid(&mut db, later).await;
        attempt(&mut db, later, 2, "declined").await;
        assert_eq!(cleared(&mut db, later).await, Err(ReleaseError::NotPaid));
        let bare = Uuid::from_u128(32);
        intent(&mut db, bare).await;
        attempt(&mut db, bare, 1, "succeeded").await;
        assert_eq!(cleared(&mut db, bare).await, Err(ReleaseError::NotPaid));
        let other_intent = Uuid::from_u128(33);
        intent(&mut db, other_intent).await;
        attempt(&mut db, other_intent, 1, "succeeded").await;
        evidence(&mut db, other_intent, ("pi_another", 7500)).await;
        assert_eq!(
            cleared(&mut db, other_intent).await,
            Err(ReleaseError::NotPaid)
        );
        let other_amount = Uuid::from_u128(34);
        intent(&mut db, other_amount).await;
        attempt(&mut db, other_amount, 1, "succeeded").await;
        evidence(&mut db, other_amount, (&pi(other_amount), 2500)).await;
        assert_eq!(
            cleared(&mut db, other_amount).await,
            Err(ReleaseError::NotPaid)
        );
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_int_39_the_first_failing_check_wins(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let pick = Uuid::from_u128(40);
        intent(&mut db, pick).await;
        attempt(&mut db, pick, 1, "declined").await;
        end(&mut db, pick).await;
        assert_eq!(cleared(&mut db, pick).await, Err(ReleaseError::PickEnded));
    }

    async fn pick_fee(db: &mut PgConnection, pick: Uuid, job: Uuid) {
        sqlx::query!(
            "INSERT INTO payments.pick_fee (pick_id, business_id, job_id, mode, kind, \
             amount_cents, terms_version, fixed_at) VALUES ($1, $2, $3, 'tiers', 'fee_free', 0, \
             1, now())",
            pick,
            BUSINESS,
            job
        )
        .execute(&mut *db)
        .await
        .expect("pick fee");
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_int_39_the_zero_fee_path_takes_only_the_picks_own_pair(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let (free, unrecorded) = (Uuid::from_u128(50), Uuid::from_u128(51));
        let other_job = Uuid::from_u128(0xC1);
        pick_fee(&mut db, free, JOB).await;
        pick_fee(&mut db, unrecorded, other_job).await;
        sqlx::query!(
            "INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, \
             idempotency_key) VALUES ('free-first-win', $1, $2, 0, 'fake.t255')",
            BUSINESS,
            JOB
        )
        .execute(&mut *db)
        .await
        .expect("ledger");
        let done = cleared(&mut db, free).await.expect("free");
        assert_eq!((done.pick(), done.basis()), (free, ReleaseBasis::NoFeeDue));
        assert_eq!(
            cleared(&mut db, unrecorded).await,
            Err(ReleaseError::NoFeeDecision)
        );
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_int_39_a_broken_connection_is_a_database_error(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let pick = Uuid::from_u128(60);
        paid(&mut db, pick).await;
        sqlx::query!("SET default_transaction_read_only = on")
            .execute(&mut *db)
            .await
            .expect("read only");
        assert_eq!(cleared(&mut db, pick).await, Err(ReleaseError::Database));
    }

    /// The same app role and pick first reach the fee lookup (`NoFeeDecision`); after
    /// `pick_fee` SELECT is revoked, intent lookup still answers `WrongIntent` and the fee read
    /// is `Database`, so an earlier grant failure cannot stand in for the fee-read error.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_int_39_a_failed_fee_read_is_a_database_error(pool: PgPool) {
        let mut db = pool.acquire().await.expect("connection");
        let pick = Uuid::from_u128(61);
        sqlx::query!("SET ROLE laftly_app")
            .execute(&mut *db)
            .await
            .expect("role");
        assert_eq!(
            Releasable::from_stored_success(&mut db, pick).await,
            Err(ReleaseError::WrongIntent)
        );
        assert_eq!(
            cleared(&mut db, pick).await,
            Err(ReleaseError::NoFeeDecision)
        );
        sqlx::query!("RESET ROLE")
            .execute(&mut *db)
            .await
            .expect("reset");
        sqlx::query!("REVOKE SELECT ON payments.pick_fee FROM laftly_app")
            .execute(&mut *db)
            .await
            .expect("revoke");
        sqlx::query!("SET ROLE laftly_app")
            .execute(&mut *db)
            .await
            .expect("role");
        assert_eq!(
            Releasable::from_stored_success(&mut db, pick).await,
            Err(ReleaseError::WrongIntent)
        );
        assert_eq!(cleared(&mut db, pick).await, Err(ReleaseError::Database));
    }

    fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
        let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {dir:?}: {e}"));
        for entry in entries {
            let path = entry.unwrap_or_else(|e| panic!("read {dir:?}: {e}")).path();
            if path.is_dir() && !path.ends_with("target") {
                sources(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }

    fn source(file: &Path) -> String {
        std::fs::read_to_string(file).unwrap_or_else(|e| panic!("read {file:?}: {e}"))
    }

    /// Comments and literals can name a helper. Replace each with a space to keep adjacent
    /// identifiers separate. Keep unfinished tokens visible to the guard.
    fn code_of(text: &str) -> String {
        let (mut code, mut rest) = (String::new(), text);
        while let Some(next) = rest.chars().next() {
            if rest.starts_with("//") {
                rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
                continue;
            }
            let in_word = code.ends_with(|c: char| c.is_alphanumeric() || c == '_');
            match whole_len(rest, in_word) {
                Some(Span::Closed(len)) => {
                    code.push(' ');
                    rest = &rest[len..];
                }
                Some(Span::Open) => {
                    code.push_str(rest);
                    break;
                }
                None => {
                    code.push(next);
                    rest = &rest[next.len_utf8()..];
                }
            }
        }
        code
    }

    /// A complete token covers a known number of bytes. An open one has no closing delimiter.
    enum Span {
        Closed(usize),
        Open,
    }

    /// The string, character or block comment at the start of `rest`.
    /// Returns `None` for anything else, including a lifetime. `in_word`: `rest` goes on
    /// from a name, so an `r` there starts no raw string.
    fn whole_len(rest: &str, in_word: bool) -> Option<Span> {
        let to = |from: usize, close: &str| {
            let found = rest.get(from..).and_then(|r| r.find(close));
            Some(found.map_or(Span::Open, |at| Span::Closed(from + at + close.len())))
        };
        if rest.starts_with("/*") {
            return Some(block_len(rest));
        }
        if let Some(body) = rest.strip_prefix('\'') {
            let mut chars = body.chars();
            let first = chars.next()?;
            if first == '\\' {
                return to(2 + chars.next().map_or(0, char::len_utf8), "'");
            }
            return chars
                .as_str()
                .starts_with('\'')
                .then_some(Span::Closed(2 + first.len_utf8()));
        }
        if let Some(body) = rest.strip_prefix('"') {
            let mut escaped = false;
            let end = body.find(|c| {
                let closes = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                closes
            });
            return Some(end.map_or(Span::Open, |at| Span::Closed(at + 2)));
        }
        let prefix = ["r", "br", "cr"].into_iter().find(|p| {
            let marks = rest.strip_prefix(p).unwrap_or_default();
            !in_word && marks.trim_start_matches('#').starts_with('"')
        })?;
        let marks = &rest[prefix.len()..];
        let hashes = marks.len() - marks.trim_start_matches('#').len();
        let close = format!("\"{}", "#".repeat(hashes));
        to(prefix.len() + hashes + 1, &close)
    }

    /// The length of the block comment `rest` starts with, the ones nested in it included.
    fn block_len(rest: &str) -> Span {
        let (mut at, mut depth) = (0, 0);
        while at < rest.len() {
            let mark = rest.as_bytes().get(at..at + 2).unwrap_or_default();
            match mark {
                b"/*" => (at, depth) = (at + 2, depth + 1),
                b"*/" => (at, depth) = (at + 2, depth - 1),
                _ => at += 1,
            }
            if depth == 0 {
                return Span::Closed(at);
            }
        }
        Span::Open
    }

    /// Count whole names, including qualified and raw identifiers.
    fn names(code: &str, helper: &str) -> bool {
        code.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == helper)
    }

    /// Both helpers are legal in documentation and literals, including nested block comments.
    #[test]
    fn the_scan_recognizes_only_code_identifiers() {
        for helper in ["reclear_release", "from_stored_success"] {
            let notes = format!("/** {helper} */ /*! outer /* {helper} */ */");
            let text = format!(r##""{helper}" r#"{helper}"# {helper}_extra"##);
            assert!(!names(&code_of(&format!("{notes} {text}")), helper));
            let call = format!("{notes} crate::/* detail */r#{helper}()");
            assert!(names(&code_of(&call), helper));
            assert!(!names(&code_of(&helper.replace('_', "/* gap */_")), helper));
        }
    }

    /// A `//` in a string, a raw string, a character or a block
    /// comment ends nothing, so a call after it on the line is still read.
    #[test]
    fn the_scan_reads_code_after_a_literal_with_slashes() {
        let call = "reclear_release(db, pick)";
        for before in [
            r#"let u = "https://x";"#,
            r#"let u = "a \" // b";"#,
            r#"let u = "a \\"; let v = "//";"#,
            "let u = \"two\n// lines\";",
            "let u = r\"\\\"; let v = \"//\";",
            "let u = r##\"a \"# // b\"##;",
            "let u = br#\"a \" // b\"#;",
            r#"let u = b"//";"#,
            r#"let u = ('"', "//");"#,
            r#"let u = ('\'', '"', "//");"#,
            r#"let u = ('\u{22}', "//");"#,
            r#"fn f<'a>(u: &'a str) { g("//") }"#,
            r#"let r#type = "//";"#,
            r#"/* a " /* nested */ // */ let u = "//";"#,
        ] {
            let line = format!("{before} {call}");
            assert!(code_of(&line).contains("reclear_release"), "{line}");
            let line = format!("{before} // {call}\nnext()");
            let code = code_of(&line);
            assert!(!code.contains("reclear_release"), "{line}");
            assert!(code.ends_with("\nnext()"), "{line}");
        }
        for comment in ["/// reclear_release", "//! reclear_release", "// it's \" x"] {
            assert_eq!(code_of(comment), "", "{comment}");
        }
        for open in ["\"// open", "r#\"// open\"", "/* // open", "'\\// open"] {
            assert_eq!(code_of(open), open, "an unfinished literal is kept");
        }
    }

    /// A file or a folder the scan cannot read fails it.
    #[test]
    #[should_panic(expected = "no_such_file.rs")]
    fn the_scan_fails_on_a_file_it_cannot_read() {
        source(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/no_such_file.rs"));
    }

    /// As above, for a folder.
    #[test]
    #[should_panic(expected = "no_such_folder")]
    fn the_scan_fails_on_a_folder_it_cannot_read() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/no_such_folder");
        sources(&folder, &mut Vec::new());
    }

    /// Only the re-clear, the `api` export, `server`'s sink and its test name
    /// `reclear_release`, and only `payments`' own sources name `from_stored_success`.
    #[test]
    fn td_int_39_only_the_named_files_call_the_re_clear() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        for top in ["app", "tests"] {
            sources(&root.join(top), &mut files);
        }
        assert!(files.len() > 100, "the scan found the workspace");
        let allowed = [
            "app/payments/src/reclear.rs",
            "app/payments/src/api.rs",
            "app/server/src/release_sink.rs",
            "app/server/tests/address_rerelease.rs",
        ];
        let mut wrong = Vec::new();
        for file in files {
            let text = code_of(&source(&file));
            let name = file.strip_prefix(&root).unwrap_or(&file).to_string_lossy();
            let name = name.replace('\\', "/");
            if names(&text, "reclear_release") && !allowed.contains(&name.as_str()) {
                wrong.push(name.clone());
            }
            if names(&text, "from_stored_success") && !name.starts_with("app/payments/src/") {
                wrong.push(name);
            }
        }
        assert!(wrong.is_empty(), "named outside their files: {wrong:?}");
    }
}
