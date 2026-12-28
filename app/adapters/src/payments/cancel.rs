//! Cancel an unconfirmed PaymentIntent under the pick's retry key (FEE-047).

use super::{AdapterError, IdempotencyKey, Method, PaymentIntent, StripePayments, is_vendor_id};

impl StripePayments {
    /// Ask Stripe to cancel the unconfirmed intent. Never return its client secret.
    ///
    /// # Errors
    /// [`AdapterError::InvalidId`] before sending a malformed ID, the HTTP errors, or
    /// [`AdapterError::Decode`] if Stripe did not confirm cancellation of this intent.
    pub async fn cancel_unconfirmed(
        &self,
        key: &IdempotencyKey,
        intent: &str,
    ) -> Result<(), AdapterError> {
        if !is_vendor_id(intent, "pi_") {
            return Err(AdapterError::InvalidId);
        }
        let path = ["v1", "payment_intents", intent, "cancel"];
        let request = self.http.request(Method::POST, &path, Some(key));
        let answer: PaymentIntent = self
            .http
            .json(request.form(&[("cancellation_reason", "abandoned")]))
            .await?;
        if answer.id != intent || answer.status != "canceled" {
            return Err(AdapterError::Decode);
        }
        Ok(())
    }
}
