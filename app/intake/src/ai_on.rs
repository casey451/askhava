//! Whether AI is on right now, for the pages that tell people about it.
//!
//! `site` may not call `ai` (`kit/layers.json`), so it asks here. Nothing is written.
//! Requirements: AI-008, AI-018.

use laftly_ai::api::{AiError, AiMode, ai_mode};
use laftly_core::api::Environment;
use sqlx::PgConnection;

/// AI-018, AI-008: true when the AI may run now in `env`, so a page shows AI-018's switched-on
/// wording; false while the switch is off. It follows `ai::api::ai_mode`, the one place that
/// decides this, so a page never says something else than what runs. With no switch recorded, the
/// live environment is off and the test ones are on.
///
/// # Errors
///
/// [`AiError::Database`] when the switch records cannot be read.
pub async fn ai_on(db: &mut PgConnection, env: Environment) -> Result<bool, AiError> {
    Ok(ai_mode(db, env).await? == AiMode::Ai)
}

#[cfg(test)]
mod tests {
    //! AI-018 (TD-TERMS-04): the wrapper follows `ai_mode`. Fake data only.

    use laftly_core::api::Environment;
    use sqlx::PgPool;

    use super::ai_on;

    /// TD-TERMS-04 (AI-018): with no AI records, live is off and the stand-in environments are on,
    /// as `ai_mode` decides.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn td_terms_04_ai_on_follows_the_switch(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        assert!(!ai_on(&mut db, Environment::Live).await.expect("live"));
        assert!(ai_on(&mut db, Environment::Dev).await.expect("dev"));
    }
}
