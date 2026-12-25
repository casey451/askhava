//! The warnings and errors the `laftly_site` crate logs on a test's own thread, for a test that
//! counts them (L-3364, L-3360, D-7652). Hold the guard [`capture`] returns for the whole test.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use tracing::subscriber::DefaultGuard;

/// Each captured line: every field of the event as `name=value`.
#[derive(Clone, Default)]
pub struct SiteWarnings(Arc<Mutex<Vec<String>>>);

/// Starts the capture for this thread.
///
/// A second subscriber stays alive for the whole program: while there is only one, `tracing` asks
/// the logging thread's own whether a new event is wanted, so another test that reached a warning
/// first, with no capture of its own, would switch that warning off for this one too.
pub fn capture() -> (SiteWarnings, DefaultGuard) {
    static SECOND: OnceLock<tracing::Dispatch> = OnceLock::new();
    SECOND.get_or_init(|| tracing::Dispatch::new(SiteWarnings::default()));
    let lines = SiteWarnings::default();
    let guard = tracing::subscriber::set_default(lines.clone());
    tracing::callsite::rebuild_interest_cache();
    (lines, guard)
}

impl SiteWarnings {
    /// The lines captured since the last call.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!("{}={value:?} ", field.name()));
    }
}

impl tracing::Subscriber for SiteWarnings {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let from = event.metadata();
        if *from.level() <= tracing::Level::WARN && from.target().starts_with("laftly_site") {
            let mut fields = Fields(String::new());
            event.record(&mut fields);
            let mut lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            lines.push(fields.0);
        }
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}
