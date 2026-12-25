//! Whether the request page shows AI-026's line (AI-026, D-492, Hermes L-2467): off only while the
//! AI switch is read as off; a read that fails shows it, since the AI may be on, and logs one
//! warning. The pages under AI-018 keep D-4027's rule: a failed read counts as off. No person's data.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use laftly_core::api::Environment;
use sqlx::PgPool;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata};

use crate::routes::{ai_line_shown, banner_and_ai};

/// Counts the warnings logged on this thread.
struct Warnings(Arc<AtomicUsize>);

impl tracing::Subscriber for Warnings {
    fn enabled(&self, about: &Metadata<'_>) -> bool {
        about.target().starts_with("laftly_site")
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        if *event.metadata().level() == Level::WARN {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// AI-026, L-2467: live with no records is off and says nothing; with no connection to read the
/// switch on, the line shows with one warning, while an AI-018 page counts the AI as off. A failed
/// read itself is `web_chat_faults.rs`' (this crate may not name `ai`'s tables).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2467_an_unread_switch_shows_the_line_with_one_warning(pool: PgPool) {
    let warned = Arc::new(AtomicUsize::new(0));
    let _guard = tracing::subscriber::set_default(Warnings(Arc::clone(&warned)));
    let live = Environment::Live;
    assert!(!ai_line_shown(&pool, live).await);
    assert!(ai_line_shown(&pool, Environment::Dev).await);
    assert_eq!(warned.load(Ordering::SeqCst), 0);
    pool.close().await;
    assert!(ai_line_shown(&pool, live).await);
    assert_eq!(warned.load(Ordering::SeqCst), 1);
    assert!(!banner_and_ai(&pool, live).await.1, "AI-018's pages");
}
