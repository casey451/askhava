//! The business's Confirm page: it shows the introduction fee, takes the card and the press.
//!
//! The server decides the fee, never the browser, and it was fixed when the homeowner picked. One
//! pick has one PaymentIntent, so pressing twice can't charge twice.
//! Never break: no answer here releases the homeowner's details after a payment. Only Stripe's
//! verified webhook does. A $0 Confirm releases them itself, after its commit.
//! A request comes in through `routes`, passes `access`, and goes to `show_page` or `press`; a paid
//! press goes on to `charge` and `save_card`. The other modules each hold one part they share.
//! Requirements: PICK-021, PICK-022, PICK-033, PICK-034, PICK-050, PICK-053, FEE-014, FEE-015,
//! FEE-016, FEE-041, FEE-045, FEE-047, FEE-048, CON-029, SEC-004, SEC-014, SEC-019, SEC-020,
//! SEC-027, SEC-038, TXT-038.

mod access;
mod charge;
mod codes;
mod fee_inputs;
mod fee_words;
mod job_answers;
mod page_view;
mod pick_state;
mod press;
mod press_code;
mod press_reply;
#[cfg(test)]
#[path = "tests/confirm_pay_real_time.rs"]
pub(crate) mod real_time_tests;
mod routes;
mod save_card;
mod show_page;
mod stripe_calls;
#[cfg(test)]
#[path = "tests/confirm_pay.rs"]
mod tests;
mod wording;

pub use access::{CodeStep, confirm_code_needed, may_confirm, open_confirm_page, signed_out};
pub use codes::{
    CodeCheck, CodeSent, ConfirmCodes, PressCodes, check_confirm_code, check_link_code,
    consume_confirm_link_code, send_confirm_code, send_link_code,
};
pub use job_answers::bank_answer_pairs;
pub(crate) use page_view::money;
pub use page_view::{
    ConfirmFacts, FEE_FREE_LINE, NoFee, PageFee, REFUND_LINE, confirm_page, confirm_page_with_code,
};
pub use press_reply::{PORTAL_LINK, PressReply, press_reply};
pub use routes::{
    CONFIRM_ROUTE, CONFIRM_SEND_ROUTE, ConfirmRoute, confirm_routes, confirm_routes_for_env,
    confirm_routes_with,
};
pub use stripe_calls::{Answer, ApprovalSecret, ConfirmSettings, SecretAnswer};
pub use wording::{CARD_OFF_LINE, FEE_TERMS_LINE, SAVE_CODE_LABEL};

/// Where the Confirm request stopped. No submitted values or provider messages travel with it.
/// The routes still give the same generic failure response for each of these cases.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ConfirmFailure {
    /// The signed-in business could not be read.
    Session,
    /// A database operation failed. The shared helper records SQL errors at the call site.
    Database,
    /// The job, pick or its state could not be read or changed.
    Pick,
    /// A required code could not be checked or sent.
    Code,
    /// The terms or the stored fee could not be applied.
    Terms,
    /// The payment or release could not be completed.
    Payment,
    /// The page could not be prepared or rendered.
    Page,
}

/// Record the failing SQL call at its own line before returning the page's database error.
#[track_caller]
fn database() -> impl FnOnce(sqlx::Error) -> ConfirmFailure {
    laftly_core::api::database_failure(ConfirmFailure::Database)
}
