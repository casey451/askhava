//! Counts the web chat's code sends for one visitor's address.
//!
//! It counts the portals' per-address limit first, before the typed number is looked up, then the
//! chat's own limits and the portals' daily total. `intake` may not call `portals`, so the server
//! joins the two here.
//! Requirements: PICK-055, SEC-014.

use std::net::IpAddr;

use super::chat_codes::ChatCodes;
use jiff::Timestamp;
use laftly_intake::api::{Admission, ChatError, CodeStep};
use laftly_portals::api::{VERIFY_DAILY_THRESHOLD, admit_chat_code_ip_on, admit_chat_code_send_on};
use secrecy::SecretString;
use sqlx::postgres::PgConnection;
use sqlx::types::Uuid;

/// SEC-014: [`ChatCodes`] for one client's code send, which spends the portals' per-IP and
/// global counters and the chat's own ones before the challenge is claimed.
pub(crate) struct CountedCodes<'a> {
    /// The process's code step.
    pub(crate) codes: &'a ChatCodes,
    /// The client's address.
    pub(crate) ip: IpAddr,
}

impl CodeStep for CountedCodes<'_> {
    async fn live_number(&self, db: &mut PgConnection) -> Result<Option<String>, ChatError> {
        CodeStep::live_number(self.codes, db).await
    }

    async fn send(&self, number: &SecretString, key: &str) -> Result<(), ChatError> {
        self.codes.send(number, key).await
    }

    async fn send_sid(
        &self,
        number: &SecretString,
        key: &str,
    ) -> Result<Option<String>, ChatError> {
        self.codes.send_sid(number, key).await
    }

    async fn admit_send(
        &self,
        db: &mut PgConnection,
        contact: Option<Uuid>,
        now: Timestamp,
    ) -> Result<bool, ChatError> {
        let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
        let admission = match contact {
            None => admit_chat_code_ip_on(db, self.ip, now).await,
            Some(her) => admit_chat_code_send_on(db, (self.ip, her), (now, threshold)).await,
        };
        Ok(admission.map_err(|_| ChatError::Limit)? == Admission::Admitted)
    }

    async fn check(&self, number: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.codes.check(number, code).await
    }
}
