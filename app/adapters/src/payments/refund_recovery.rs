//! Recovers a lost refund answer after the provider forgets a request key.
//!
//! A refusal alone is never proof that this pick was refunded. Read the complete
//! list for this intent and accept only one full refund with matching metadata.
//! Requirements: FEE-026, FEE-028, FEE-053.

use std::collections::BTreeMap;

use super::{AdapterError, IdempotencyKey, Method, StripePayments, StripeRefund, is_vendor_id};

#[derive(serde::Deserialize)]
struct RefundList {
    data: Vec<Listed>,
    has_more: bool,
}

#[derive(serde::Deserialize)]
struct Listed {
    #[serde(flatten)]
    refund: StripeRefund,
    #[serde(default)]
    metadata: BTreeMap<String, String>,
}

impl RefundList {
    /// An incomplete page or an unknown state could hide a second live refund.
    fn one(self, intent: &str, (pick, cents): (&str, i64)) -> Result<StripeRefund, AdapterError> {
        if self.has_more || cents <= 0 {
            return Err(AdapterError::Decode);
        }
        let mut found = None;
        for Listed { refund, metadata } in self.data {
            if refund.payment_intent.as_deref() != Some(intent) || !is_vendor_id(&refund.id, "re_")
            {
                return Err(AdapterError::Decode);
            }
            match refund.status.as_str() {
                "failed" | "canceled" => continue,
                "succeeded" | "pending" => {}
                _ => return Err(AdapterError::Decode),
            }
            let ours = metadata.is_empty() || metadata.get("pick_id").is_some_and(|id| id == pick);
            if found.is_some()
                || !ours
                || refund.amount != Some(cents)
                || !refund
                    .currency
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case("usd"))
            {
                return Err(AdapterError::Decode);
            }
            found = Some(refund);
        }
        found.ok_or(AdapterError::Decode)
    }
}

/// The typed refund POST. Only Stripe's specific refusal permits a recovery read.
/// No vendor error body leaves this adapter.
pub(super) async fn send(
    stripe: &StripePayments,
    key: &IdempotencyKey,
    intent: &str,
    expected: (&str, i64),
) -> Result<StripeRefund, AdapterError> {
    if !is_vendor_id(intent, "pi_") {
        return Err(AdapterError::InvalidId);
    }
    let form = [
        ("payment_intent", intent),
        ("metadata[pick_id]", expected.0),
    ];
    let request = stripe
        .http
        .request(Method::POST, &["v1", "refunds"], Some(key));
    let (status, bytes) = crate::base::exchange(request.form(&form)).await?;
    if status.is_success() {
        return serde_json::from_slice(&bytes).map_err(|_| AdapterError::Decode);
    }
    let refused = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
    let code = refused
        .as_ref()
        .and_then(|e| e.pointer("/error/code"))
        .and_then(|c| c.as_str());
    if status.as_u16() != 400 || code != Some("charge_already_refunded") {
        return Err(AdapterError::Vendor {
            status: status.as_u16(),
            code: None,
        });
    }
    let query = [("payment_intent", intent), ("limit", "100")];
    let list: RefundList = stripe
        .get_query(&["v1", "refunds"], &query)
        .await
        .map_err(|_| AdapterError::Decode)?;
    list.one(intent, expected)
}

#[cfg(test)]
mod tests {
    use super::{AdapterError, RefundList};
    use serde_json::{Value, json};

    fn read(data: Vec<Value>, more: bool) -> Result<String, AdapterError> {
        let list: RefundList =
            serde_json::from_value(json!({"data": data, "has_more": more})).expect("list");
        list.one("pi_Fake", ("test-pick", 7500))
            .map(|refund| refund.id)
    }

    #[test]
    fn only_one_complete_matching_refund_can_replace_a_lost_answer() {
        let valid = json!({"id":"re_Fake","status":"succeeded","currency":"usd","amount":7500,
            "payment_intent":"pi_Fake","metadata":{"pick_id":"test-pick"}});
        let mut pending = valid.clone();
        pending["status"] = json!("pending");
        let mut failed = valid.clone();
        failed["status"] = json!("failed");
        failed["id"] = json!("re_Earlier");
        assert_eq!(
            read(vec![failed, pending.clone()], false),
            Ok("re_Fake".into())
        );
        assert_eq!(read(vec![valid.clone()], false), Ok("re_Fake".into()));
        assert!(read(vec![valid.clone(), pending], false).is_err());
        assert!(read(vec![valid.clone()], true).is_err());
        assert!(read(vec![], false).is_err());
        for (field, value) in [
            ("payment_intent", json!("pi_Other")),
            ("amount", json!(1)),
            ("currency", json!("cad")),
            ("status", json!("requires_action")),
            ("id", json!("ch_Wrong")),
            ("metadata", json!({"pick_id":"another"})),
            ("metadata", json!({"other":"key"})),
        ] {
            let mut changed = valid.clone();
            changed[field] = value;
            assert!(read(vec![changed], false).is_err(), "{field}");
        }
        let mut legacy = valid;
        legacy.as_object_mut().expect("refund").remove("metadata");
        assert_eq!(read(vec![legacy], false), Ok("re_Fake".into()));
    }
}
