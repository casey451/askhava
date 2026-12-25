//! The lines at the top of the quote page's code step, in English and Spanish.
//!
//! Requirements: PICK-013, PICK-029, PICK-055, TXT-039 (T187, T863, D-6748, D-7646).

/// A line at the top of the code step: its element ID, its English words and its Spanish ones
/// (drafts for the copy panel and the native review, D-1604, D-7646). A line can't be written
/// without its Spanish (L-3237), which says "usted" (`docs/voice.md`).
pub(crate) type PageLine = (&'static str, &'static str, &'static str);

/// Without keys: today's words, unchanged (D-1264).
pub(crate) const NOT_OPEN: PageLine = (
    "pick-not-open",
    "Nothing was picked, and no code was sent. Picking on this page isn't open yet.",
    "No se eligió nada y no se mandó ningún código. Todavía no se puede elegir en esta página.",
);
/// The code went (PICK-013).
pub(crate) const CODE_SENT: PageLine = (
    "code-sent",
    "We texted a 6-digit code to your phone. Type it below to finish your pick.",
    "Le mandamos un código de 6 dígitos por mensaje de texto. Escríbalo abajo para terminar de elegir.",
);
/// The code went by email (PICK-029).
pub(crate) const EMAIL_SENT: PageLine = (
    "code-sent",
    "We emailed you a 6-digit code. Enter it below to finish your pick.",
    "Le mandamos un código de 6 dígitos por correo. Escríbalo abajo para terminar de elegir.",
);
pub(crate) const CALL_SENT: PageLine = (
    "code-sent",
    "We called your phone with a 6-digit code. Enter it below to finish your pick.",
    "Le llamamos con un código de 6 dígitos. Escríbalo abajo para terminar de elegir.",
);
pub(crate) const CODE_UNAVAILABLE: PageLine = (
    "pick-not-open",
    "We can't send your code here. You haven't picked a quote yet.",
    "No podemos mandarle el código aquí. Todavía no ha elegido ninguna cotización.",
);
pub(crate) const CALL_OFFER: PageLine = (
    "pick-not-open",
    "We can call your phone and read you the code.",
    "Le podemos llamar para leerle el código.",
);
pub(crate) const CALL_UNAVAILABLE: PageLine = (
    "pick-not-open",
    "We can't place the call right now. Calls stop at night and after a daily limit.",
    "No podemos llamarle ahora. Las llamadas paran de noche y después de un límite diario.",
);
/// A paused job, or before Gate C a number that can't be texted (CON-029, QH-003, TD-PICK-46).
pub(crate) const CANT_TEXT: PageLine = (
    "pick-not-open",
    "We can't text your phone right now, so no code was sent and nothing was picked.",
    "Ahora no podemos mandarle mensajes de texto, así que no se mandó ningún código y no se eligió nada.",
);
/// The business already accepted (PICK-032).
pub(crate) const CONFIRMED: PageLine = (
    "pick-not-open",
    "You already have a pick, and that business has accepted it. Your pick stays as it is.",
    "Usted ya eligió, y ese negocio ya aceptó. Su elección se queda como está.",
);
/// Five wrong tries: the cooldown (D-015).
pub(crate) const COOLING_DOWN: PageLine = (
    "pick-not-open",
    "That code didn't match 5 times, so new codes are paused for 15 minutes. After that, press \"Send a new code\".",
    "Ya van 5 códigos incorrectos, así que los códigos nuevos están en pausa por 15 minutos. Después, toque \"Enviar otro código\".",
);
/// A daily cap (PICK-055).
pub(crate) const CAPPED: PageLine = (
    "pick-not-open",
    "We've sent as many codes as we can today. Please try again tomorrow.",
    "Ya mandamos todos los códigos que podemos hoy. Inténtelo de nuevo mañana.",
);
/// Too many new choices from one address in an hour (L-3104, D-7665).
pub(crate) const TOO_MANY: PageLine = (
    "pick-not-open",
    "We can't save more changes to your pick right now, so nothing was picked and no code was sent. Please try again in an hour.",
    "Ahora no podemos guardar más cambios a su elección, así que no se eligió nada y no se mandó ningún código. Inténtelo de nuevo en una hora.",
);
/// Verify failed.
pub(crate) const NOT_SENT: PageLine = (
    "pick-not-open",
    "We couldn't send the code. Press \"Send a new code\" to try again.",
    "No pudimos mandar el código. Toque \"Enviar otro código\" para intentarlo otra vez.",
);
/// The pick was taken another way while she typed the code.
pub(crate) const TAKEN: PageLine = (
    "pick-not-open",
    "This quote can't be picked right now, so your pick didn't go through. Go back to your quotes to see where things stand.",
    "Ahora no se puede elegir esta cotización, así que su elección no se guardó. Vuelva a sus cotizaciones para ver cómo va todo.",
);
