//! Implements the Stripe payment adapter and reads dispute evidence status.
//! Requirements: FEE-027, FEE-050.

use super::*;

impl PaymentsAdapter for StripePayments {
    async fn create_customer(
        &self,
        idempotency: &IdempotencyKey,
        business_id: &str,
    ) -> Result<String, AdapterError> {
        let form = [("metadata[business_id]", business_id)];
        let created: Created = self.post("customers", &form, idempotency).await?;
        Ok(created.id)
    }

    async fn create_payment_intent(
        &self,
        idempotency: &IdempotencyKey,
        charge: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        if !is_vendor_id(charge.customer, "cus_") || !is_vendor_id(charge.payment_method, "pm_") {
            return Err(AdapterError::InvalidId);
        }
        let amount = charge.amount_cents.to_string();
        let form = [
            ("amount", amount.as_str()),
            ("currency", "usd"),
            ("customer", charge.customer),
            ("payment_method", charge.payment_method),
            ("confirm", "true"),
            ("metadata[pick_id]", charge.pick_id),
        ];
        self.post("payment_intents", &form, idempotency).await
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        if !is_vendor_id(id, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let request = self
            .http
            .request(Method::GET, &["v1", "payment_intents", id], None);
        self.http.json(request).await
    }

    async fn create_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> Result<String, AdapterError> {
        if !is_vendor_id(payment_intent, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let form = [("payment_intent", payment_intent)];
        let created: Created = self.post("refunds", &form, idempotency).await?;
        Ok(created.id)
    }

    async fn send_refund(
        &self,
        idempotency: &IdempotencyKey,
        payment_intent: &str,
    ) -> Result<StripeRefund, AdapterError> {
        if !is_vendor_id(payment_intent, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let form = [("payment_intent", payment_intent)];
        self.post("refunds", &form, idempotency).await
    }

    async fn send_pick_refund(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        expected: (&str, i64),
    ) -> Result<StripeRefund, AdapterError> {
        refund_recovery::send(self, idempotency, intent, expected).await
    }

    async fn read_refund(&self, id: &str) -> Result<StripeRefund, AdapterError> {
        if !is_vendor_id(id, "re_") {
            return Err(AdapterError::InvalidId);
        }
        let request = self.http.request(Method::GET, &["v1", "refunds", id], None);
        self.http.json(request).await
    }
}

/// FEE-027: the submission facts of a Stripe dispute, without its evidence or contact data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceState {
    /// Stripe is awaiting a response and has no previous submission.
    Open,
    /// Stripe has at least one recorded submission.
    Submitted,
    /// No response is currently requested and none was submitted.
    Closed,
}

#[derive(serde::Deserialize)]
struct EvidenceStatus {
    pub(super) id: String,
    pub(super) payment_intent: Option<String>,
    pub(super) status: String,
    pub(super) evidence_details: SubmissionCount,
}

#[derive(serde::Deserialize)]
struct SubmissionCount {
    pub(super) submission_count: u32,
}

impl StripePayments {
    /// FEE-050: check the exact dispute on this intent before submitting or retrying.
    /// Draft evidence alone does not establish a submission.
    ///
    /// # Errors
    /// An invalid ID, failed request, missing matching dispute or unrecognized status.
    pub async fn dispute_evidence_state(
        &self,
        dispute: &str,
        intent: &str,
    ) -> Result<EvidenceState, AdapterError> {
        if !is_vendor_id(dispute, "dp_") || !is_vendor_id(intent, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let query = [("payment_intent", intent), ("limit", "100")];
        let list: RawList<EvidenceStatus> = self.get_query(&["v1", "disputes"], &query).await?;
        let row = list
            .data
            .into_iter()
            .find(|d| d.id == dispute && d.payment_intent.as_deref() == Some(intent))
            .ok_or(AdapterError::Decode)?;
        if row.evidence_details.submission_count > 0 {
            return Ok(EvidenceState::Submitted);
        }
        match row.status.as_str() {
            "needs_response" | "warning_needs_response" => Ok(EvidenceState::Open),
            "lost" | "won" | "warning_closed" | "prevented" => Ok(EvidenceState::Closed),
            _ => Err(AdapterError::Decode),
        }
    }
}
