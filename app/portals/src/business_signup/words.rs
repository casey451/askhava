//! Sign-up messages kept apart from `business_signup.rs`, each beside its Spanish draft.
//!
//! They live here only because that file is at its size limit.
//! Requirements: WEB-019, A11Y-030, BIZ-049, CALL-012, LIC-006.

/// LIC-006, A11Y-030: the error beside the ROC number a chosen trade needs.
pub const ROC_MISSING: &str = "Enter your ROC license number.";

/// CALL-012, A11Y-030: the error beside a text phone this browser's own earlier sign-up
/// holds, when the form is now another sign-up (a corrected license number, say).
pub const PHONE_ON_SIGN_UP: &str =
    "That phone is on the sign-up you already started. Use another phone, or choose email only.";

/// BIZ-049: a capability save with a job type outside the offer stored nothing.
pub(super) const NOT_COVERED: &str = "Nothing was saved. Your license does not cover some of these \
job types. Check the list and save again.";

/// WEB-019: these words' Spanish drafts, read by `es_words`. The capability step has
/// no Spanish page yet, so its line is not shown in Spanish.
pub(super) const ES_LATER: [(&str, &str); 3] = [
    (ROC_MISSING, "Escriba su número de licencia del ROC."),
    (
        PHONE_ON_SIGN_UP,
        "Ese teléfono ya está en el registro que usted empezó. Use otro teléfono o elija solo correo electrónico.",
    ),
    (
        NOT_COVERED,
        "No se guardó nada. Su licencia no cubre algunos de estos tipos de trabajo. Revise la lista y guarde de nuevo.",
    ),
];

#[cfg(test)]
mod tests {
    //! WEB-019: each of these words has its own Spanish draft.

    use super::ES_LATER;
    use crate::business_signup::{CapabilityProblem, ROC_MISSING, es_words};

    #[test]
    fn each_later_word_has_its_spanish_draft() {
        for (en, es) in ES_LATER {
            assert_eq!(es_words(en), Some(es));
        }
        assert!(es_words(ROC_MISSING).is_some_and(|es| es.starts_with("Escriba")));
        let refused = es_words(CapabilityProblem::NotCovered.message());
        assert!(refused.is_some_and(|es| es.starts_with("No se guardó nada.")));
    }
}
