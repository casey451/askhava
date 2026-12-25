//! A Stripe customer's PaymentIntents, read back to find one a pick already owns (FEE-047,
//! D-7671; Hermes L-0620).
//!
//! [`StripePayments::list_customer_intents`] pages `GET /v1/payment_intents?customer=`. It is the
//! list, never `GET /v1/payment_intents/search`: Stripe says not to search right after a write,
//! because a new intent shows there only a minute or more later, and an intent missed here would
//! be made twice. Only IDs, the status, the amount and the pick are kept.

use crate::base::{AdapterError, is_vendor_id};
use crate::payments::{CHARGE_PAGE_MAX, StripePayments};

/// One PaymentIntent as Stripe lists it (FEE-047): IDs, status and amount only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedIntent {
    /// `pi_…`.
    pub id: String,
    /// Stripe's status, such as `requires_payment_method` or `canceled`.
    pub status: String,
    /// The amount in cents.
    pub amount: i64,
    /// The three-letter currency, `usd`.
    pub currency: String,
    /// Its `metadata[pick_id]`, if any.
    pub pick_id: Option<String>,
}

#[derive(serde::Deserialize)]
struct RawPage {
    data: Vec<RawIntent>,
    has_more: bool,
}

#[derive(serde::Deserialize)]
struct RawIntent {
    id: String,
    status: String,
    amount: i64,
    currency: String,
    #[serde(default)]
    metadata: RawMetadata,
}

#[derive(Default, serde::Deserialize)]
struct RawMetadata {
    pick_id: Option<String>,
}

/// The most pages of 100 one lookup reads: past it the answer is an error, never part of a list.
const INTENT_PAGES_MAX: usize = 50;

impl StripePayments {
    /// FEE-047, D-7671: every PaymentIntent of `customer` created at or after `created_gte` (Unix
    /// seconds; an earlier time reads from 0), of any status, newest first as Stripe lists them.
    /// All pages are read: an answer is the whole list or an error, never part of it, because the
    /// caller makes a new intent when it finds none.
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] for a customer that is not `cus_…` (nothing sent); the HTTP
    /// errors of any page; [`AdapterError::Decode`] for an answer that is not an intent list, says
    /// more follows and names no intent to go on from, or is over [`INTENT_PAGES_MAX`] pages.
    pub async fn list_customer_intents(
        &self,
        customer: &str,
        created_gte: i64,
    ) -> Result<Vec<ListedIntent>, AdapterError> {
        if !is_vendor_id(customer, "cus_") {
            return Err(AdapterError::InvalidId);
        }
        let (since, limit) = (created_gte.max(0).to_string(), CHARGE_PAGE_MAX.to_string());
        let mut found: Vec<ListedIntent> = Vec::new();
        for _ in 0..INTENT_PAGES_MAX {
            let after = found.last().map(|last| last.id.clone());
            let mut query = vec![
                ("customer", customer),
                ("created[gte]", since.as_str()),
                ("limit", limit.as_str()),
            ];
            query.extend(after.as_deref().map(|id| ("starting_after", id)));
            let page: RawPage = self.get_query(&["v1", "payment_intents"], &query).await?;
            let last = page.data.last().map(|intent| intent.id.clone());
            found.extend(page.data.into_iter().map(ListedIntent::from));
            if !page.has_more {
                return Ok(found);
            }
            // A page that moves the cursor nowhere would be asked for without end.
            if last.is_none() || last == after {
                return Err(AdapterError::Decode);
            }
        }
        Err(AdapterError::Decode)
    }
}

impl From<RawIntent> for ListedIntent {
    fn from(raw: RawIntent) -> Self {
        Self {
            id: raw.id,
            status: raw.status,
            amount: raw.amount,
            currency: raw.currency,
            pick_id: raw.metadata.pick_id,
        }
    }
}

#[cfg(test)]
mod tests {
    //! FEE-047, D-7671: the paged list against a scripted vendor that answers one request per
    //! scripted page and records each request line. Fake data only.

    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread::JoinHandle;

    use secrecy::SecretString;

    use super::*;

    /// A client for a vendor that answers its next `answers.len()` requests in order; joining the
    /// thread gives the request lines.
    fn scripted(answers: Vec<(u16, String)>) -> (StripePayments, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("address").port();
        let worker = std::thread::spawn(move || {
            let mut lines = Vec::new();
            for (status, body) in answers {
                let (stream, _) = listener.accept().expect("accept");
                let mut reader = BufReader::new(stream);
                let first = request_line(&mut reader);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nConnection: close\r\n\
                     Content-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                reader
                    .into_inner()
                    .write_all(reply.as_bytes())
                    .expect("reply");
                lines.push(first);
            }
            lines
        });
        let base = format!("http://127.0.0.1:{port}/stripe");
        let key = SecretString::from("sk_test_fake".to_owned());
        (StripePayments::new(&base, key).expect("client"), worker)
    }

    /// One request's first line; its headers are read and dropped.
    fn request_line(reader: &mut BufReader<TcpStream>) -> String {
        let (mut first, mut line) = (String::new(), String::new());
        reader.read_line(&mut first).expect("request line");
        while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
            line.clear();
        }
        first
    }

    fn page(ids: &[&str], has_more: bool) -> (u16, String) {
        let data: Vec<_> = ids
            .iter()
            .map(|id| {
                serde_json::json!({"id": id, "status": "canceled", "amount": 7500,
                    "currency": "usd", "customer": "cus_Fake1", "metadata": {"pick_id": "p1"}})
            })
            .collect();
        let body = serde_json::json!({"object": "list", "data": data, "has_more": has_more});
        (200, body.to_string())
    }

    #[tokio::test]
    async fn every_page_of_the_customer_is_read() {
        let (stripe, served) =
            scripted(vec![page(&["pi_3", "pi_2"], true), page(&["pi_1"], false)]);
        let found = stripe
            .list_customer_intents("cus_Fake1", 1_793_700_000)
            .await
            .expect("list");
        let ids: Vec<&str> = found.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["pi_3", "pi_2", "pi_1"]);
        assert_eq!(found[0].pick_id.as_deref(), Some("p1"));
        let lines = served.join().expect("vendor");
        let first = "GET /stripe/v1/payment_intents?customer=cus_Fake1\
                     &created%5Bgte%5D=1793700000&limit=100";
        assert!(lines[0].starts_with(&format!("{first} ")), "{}", lines[0]);
        assert!(
            lines[1].starts_with(&format!("{first}&starting_after=pi_2 ")),
            "{}",
            lines[1]
        );
    }

    #[tokio::test]
    async fn an_intent_with_no_pick_is_listed_without_one() {
        let body = r#"{"data":[{"id":"pi_1","status":"succeeded","amount":100,"currency":"usd",
            "customer":"cus_Fake1","metadata":{}}],"has_more":false}"#;
        let (stripe, served) = scripted(vec![(200, body.to_owned())]);
        let found = stripe
            .list_customer_intents("cus_Fake1", -5)
            .await
            .expect("list");
        assert_eq!((found.len(), found[0].pick_id.as_deref()), (1, None));
        assert!(served.join().expect("vendor")[0].contains("created%5Bgte%5D=0&"));
    }

    #[tokio::test]
    async fn a_failed_later_page_fails_the_whole_list() {
        let (stripe, served) = scripted(vec![page(&["pi_2"], true), (500, "{}".to_owned())]);
        let refused = stripe.list_customer_intents("cus_Fake1", 0).await;
        assert!(matches!(
            refused,
            Err(AdapterError::Vendor { status: 500, .. })
        ));
        served.join().expect("vendor");
    }

    #[tokio::test]
    async fn a_page_that_does_not_move_on_is_an_error() {
        for stuck in [
            vec![page(&[], true)],
            vec![page(&["pi_1"], true), page(&["pi_1"], true)],
            vec![page(&["pi_1"], true), page(&[], true)],
        ] {
            let (stripe, served) = scripted(stuck);
            let refused = stripe.list_customer_intents("cus_Fake1", 0).await;
            assert_eq!(refused, Err(AdapterError::Decode));
            served.join().expect("vendor");
        }
    }

    #[tokio::test]
    async fn a_list_over_the_page_limit_is_an_error() {
        let ids: Vec<String> = (0..INTENT_PAGES_MAX).map(|n| format!("pi_{n}")).collect();
        let pages = ids.iter().map(|id| page(&[id], true)).collect();
        let (stripe, served) = scripted(pages);
        let refused = stripe.list_customer_intents("cus_Fake1", 0).await;
        assert_eq!(refused, Err(AdapterError::Decode));
        assert_eq!(served.join().expect("vendor").len(), INTENT_PAGES_MAX);
    }

    #[tokio::test]
    async fn a_customer_that_is_no_customer_id_sends_nothing() {
        let (stripe, served) = scripted(Vec::new());
        let refused = stripe.list_customer_intents("biz-fake-1", 0).await;
        assert_eq!(refused, Err(AdapterError::InvalidId));
        served.join().expect("vendor");
    }
}
