//! Writes what each email says: the subject, the lines and the footer, in the one layout.
//!
//! [`render`] turns a [`Notice`] into its HTML and plain text. Nothing here reads or sends.
//! Requirements: A11Y-034, BIZ-044, CARD-022, JOB-025, PICK-046, PRIV-031, SEC-028, TXT-014, TXT-018.

use askama::Template;

use super::{Notice, PostalAddress, Recipient, Rendered, display_name, legal_name, short_name};
use crate::models::EmailError;
use crate::rules::CONFIRMATION_TEMPLATE;
use crate::templates::{Audience, Language, Registry};
use crate::update_emails::DataLinkKind;

/// `templates/email_layout.html`, which every email extends (SEC-028), with one paragraph
/// per line of the message: one for every notice but the open-cards list (CARD-022).
#[derive(Template)]
#[template(
    source = "{% extends \"email_layout.html\" %}{% block content %}\n{% for line in lines %}<p>{{ line }}</p>\n{% endfor %}{% endblock %}",
    ext = "html"
)]
struct Layout<'a> {
    lang: &'a str,
    subject: &'a str,
    lines: Vec<&'a str>,
    why: &'a str,
    manage_url: &'a str,
    manage_label: &'a str,
    legal: &'a str,
    postal: &'a str,
}

/// The SEC-028 why-line, naming the brand's display name, and the "Manage email notices"
/// label for an audience and language.
pub(crate) fn footer_lines(audience: Audience, language: Language) -> (String, &'static str) {
    let name = display_name(language);
    match (language, audience) {
        (Language::En, Audience::Business) => (
            format!(
                "You get these emails because your business signed up for job requests from {name}."
            ),
            "Manage email notices",
        ),
        (Language::En, Audience::Homeowner) => (
            format!("You get these emails because you asked {name} for quotes."),
            "Manage email notices",
        ),
        (Language::Es, Audience::Business) => (
            format!(
                "Recibe estos correos porque su negocio se inscribió para recibir solicitudes de trabajo de {name}."
            ),
            "Administrar avisos por correo",
        ),
        (Language::Es, Audience::Homeowner) => (
            format!("Recibe estos correos porque pidió cotizaciones a {name}."),
            "Administrar avisos por correo",
        ),
    }
}

/// The subject and message of `notice` for `to` (TXT-014, CON-028); the opt-out confirmation is
/// the CON-009 text itself, `opt_out_confirmation` in the person's language (CON-035).
fn notice_lines(notice: Notice<'_>, to: &Recipient<'_>) -> Result<(String, String), EmailError> {
    let es = to.language == Language::Es;
    let short = short_name(to.language);
    Ok(match notice {
        Notice::TextFailed(text) => text_failed_lines(text, to),
        Notice::OwnerReply { words } => owner_reply_lines(words, short, to.language),
        Notice::OptedOut => {
            let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
            let text = registry
                .render(CONFIRMATION_TEMPLATE, to.language, true, &[])
                .map_err(|_| EmailError::Template)?;
            let subject = if es {
                format!("{short}: Ya no recibirá mensajes de texto")
            } else {
                format!("{short}: You're unsubscribed from texts")
            };
            (subject, text.body)
        }
        Notice::StillOpen(n) => still_open_lines(n, to.language),
        Notice::PickLapsed {
            business,
            quotes_link,
            closed,
        } => pick_lapsed_lines(business, quotes_link, closed, to.language),
        Notice::OpenCards { subject, lines } => (
            subject.to_owned(),
            format!("{}\n{}", lines.join("\n"), browser_line(to.language)),
        ),
        Notice::Update {
            words,
            quote_link,
            confirm_link,
        } => update_lines(words, (quote_link, confirm_link), to),
        Notice::DataRequestLink { kind, link } => data_request_lines(kind, link, to.language),
        Notice::MissedCards { line, missed, got } if es => (
            format!(
                "{short}: {missed} de sus {got} solicitudes de trabajo se cerraron antes de que cotizara"
            ),
            line.to_owned(),
        ),
        Notice::MissedCards { line, missed, got } => (
            format!("{short}: {missed} of your {got} job requests closed before you quoted"),
            line.to_owned(),
        ),
    })
}

/// CON-028: a text opt-out leaves a live request open.
fn still_open_lines(n: i64, language: Language) -> (String, String) {
    let short = short_name(language);
    match language {
        Language::Es => (
            format!("{short}: La solicitud {n} sigue abierta"),
            format!("Su solicitud {n} sigue abierta. Ciérrela en su página de cotizaciones."),
        ),
        Language::En => (
            format!("{short}: Request {n} is still open"),
            format!("Your request {n} is still open. Close it on your quote page."),
        ),
    }
}

/// OPS-036, A11Y-034: the subject and body of the owner's reply email in her language;
/// the English body is exactly "Reply from the <short name> owner: <words>", the Spanish one
/// uses `portals::owner_help::reply_body`'s opening (draft, TXT-003); the words go out as typed.
fn owner_reply_lines(words: &str, short: &str, language: Language) -> (String, String) {
    match language {
        Language::En => (
            format!("{short}: The owner wrote back to you"),
            format!("Reply from the {short} owner: {words}"),
        ),
        Language::Es => (
            format!("{short}: El dueño le respondió"),
            format!("Respuesta del dueño de {short}: {words}"),
        ),
    }
}

/// PRIV-031, TXT-018, TXT-003: the subject and lines of the data-request link email:
/// which request, the link, that it works once and runs out in 15 minutes, that she can ignore
/// it if she did not ask and that nothing happens unless it is opened. The Spanish lines are drafts for native-speaker review (TXT-003).
fn data_request_lines(kind: DataLinkKind, link: &str, language: Language) -> (String, String) {
    let which = match (language, kind) {
        (Language::En, DataLinkKind::Copy) => "You asked for a copy of your data.",
        (Language::En, DataLinkKind::Delete) => "You asked us to delete your data.",
        (Language::Es, DataLinkKind::Copy) => "Usted pidió una copia de sus datos.",
        (Language::Es, DataLinkKind::Delete) => "Usted nos pidió borrar sus datos.",
    };
    let (subject, open, once) = match language {
        Language::En => (
            "Confirm your data request",
            "To confirm, open this link:",
            "The link works once and runs out in 15 minutes. If you didn't ask, just ignore this email. Nothing happens unless the link is opened.",
        ),
        Language::Es => (
            "Confirme su solicitud de datos",
            "Para confirmar, abra este enlace:",
            "El enlace sirve una sola vez y vence en 15 minutos. Si no lo pidió, puede ignorar este correo. No pasará nada si no se abre el enlace.",
        ),
    };
    (
        subject.to_owned(),
        format!("{which} {open}\n{link}\n{once}"),
    )
}

/// TXT-018, SEC-028, CON-035: the subject and lines of an update email: her words, her
/// quote page, the confirm link while unconfirmed, then how to stop update emails on her quote
/// page, whose "Get updates by text only" sets the one channel.
fn update_lines(
    words: &str,
    (page, confirm): (&str, Option<&str>),
    to: &Recipient<'_>,
) -> (String, String) {
    let short = short_name(to.language);
    let es = to.language == Language::Es;
    let mut lines = vec![words.to_owned()];
    lines.push(if es {
        format!("Su página de cotizaciones: {page}")
    } else {
        format!("Your quote page: {page}")
    });
    if let Some(confirm) = confirm {
        lines.push(if es {
            format!("Confirme este correo: {confirm}")
        } else {
            format!("Confirm this email: {confirm}")
        });
    }
    lines.push(if es {
        format!("Para dejar de recibir estos correos, elija recibir avisos solo por texto: {page}")
    } else {
        format!("To stop update emails, choose updates by text only: {page}")
    });
    let subject = if es {
        format!("{short}: Actualización de su solicitud")
    } else {
        format!("{short}: An update on your request")
    };
    (subject, lines.join("\n"))
}

/// BIZ-038: the line every email with action links carries, in the person's language.
fn browser_line(language: Language) -> &'static str {
    match language {
        Language::En => {
            "If a link asks you to sign in, open it in your phone's browser (tap ⋯, then Open in browser)."
        }
        Language::Es => {
            "Si un enlace le pide iniciar sesión, ábralo en el navegador de su teléfono (toque ⋯ y luego Abrir en el navegador)."
        }
    }
}

/// PICK-046, JOB-025: only an open request can offer other quotes or promise more.
fn pick_lapsed_lines(
    business: &str,
    link: Option<&str>,
    closed: bool,
    language: Language,
) -> (String, String) {
    let short = short_name(language);
    match (language, link) {
        (Language::En, _) if closed => (
            format!("{short}: {business} couldn't take it this time"),
            format!(
                "{business} couldn't take it this time. Your request is closed because no quotes are still available."
            ),
        ),
        (Language::Es, _) if closed => (
            format!("{short}: {business} no pudo tomarlo esta vez"),
            format!(
                "{business} no pudo tomarlo esta vez. Su solicitud se cerró porque ya no hay cotizaciones disponibles."
            ),
        ),
        (Language::En, Some(link)) => (
            format!("{short}: {business} couldn't take it this time"),
            format!(
                "{business} couldn't take it this time. You still have other quotes. You can pick another one on your quote page: {link}"
            ),
        ),
        (Language::En, None) => (
            format!("{short}: {business} couldn't take it this time"),
            format!(
                "{business} couldn't take it this time. We'll email you when another quote comes in. If it can't wait, it's fine to call a company you know."
            ),
        ),
        (Language::Es, Some(link)) => (
            format!("{short}: {business} no pudo tomarlo esta vez"),
            format!(
                "{business} no pudo tomarlo esta vez. Todavía tiene otras cotizaciones. Puede elegir otra en su página de cotizaciones: {link}"
            ),
        ),
        (Language::Es, None) => (
            format!("{short}: {business} no pudo tomarlo esta vez"),
            format!(
                "{business} no pudo tomarlo esta vez. Le avisaremos por correo cuando llegue otra cotización. Si no puede esperar, puede llamar a una compañía que conozca."
            ),
        ),
    }
}

/// The subject and message of a failed important text sent by email, pointing to where the
/// portal shows it: the homeowner's quote page or the business portal (TXT-014).
fn text_failed_lines(text: &str, to: &Recipient<'_>) -> (String, String) {
    let (name, short) = (display_name(to.language), short_name(to.language));
    let page = match (to.language, to.audience) {
        (Language::En, Audience::Homeowner) => "You can also see it on your quote page.".to_owned(),
        (Language::En, Audience::Business) => format!("You can also see it in your {name} portal."),
        (Language::Es, Audience::Homeowner) => {
            "También puede verlo en su página de cotizaciones.".to_owned()
        }
        (Language::Es, Audience::Business) => {
            format!("También puede verlo en su portal de {name}.")
        }
    };
    match to.language {
        Language::En => (
            format!("{short}: A text to you didn't go through"),
            format!("This text to you didn't go through, so here it is by email: {text} {page}"),
        ),
        Language::Es => (
            format!("{short}: No le llegó un mensaje de texto"),
            format!(
                "Este mensaje de texto no le llegó, así que se lo enviamos por correo: {text} {page}"
            ),
        ),
    }
}

/// Renders `notice` for `to` inside the layout, with the SEC-028 footer and `postal` (SEC-028,
/// A11Y-034); the plain-text part carries the same lines.
///
/// # Errors
///
/// [`EmailError::Template`] if the layout fails to render.
pub fn render(
    postal: &PostalAddress,
    to: &Recipient<'_>,
    notice: Notice<'_>,
) -> Result<Rendered, EmailError> {
    let (subject, message) = notice_lines(notice, to)?;
    let (why, manage_label) = footer_lines(to.audience, to.language);
    let lang = match to.language {
        Language::En => "en",
        Language::Es => "es",
    };
    let lines = match notice {
        Notice::OpenCards { .. } | Notice::Update { .. } | Notice::DataRequestLink { .. } => {
            message.lines().collect()
        }
        _ => vec![message.as_str()],
    };
    let layout = Layout {
        lang,
        subject: &subject,
        lines,
        why: &why,
        manage_url: to.manage_url,
        manage_label,
        legal: legal_name(to.language),
        postal: &postal.0,
    };
    let html = layout.render().map_err(|_| EmailError::Template)?;
    let plain = format!(
        "{message}\n\n--\n{why}\n{manage_label}: {}\n{}, {}\n",
        to.manage_url,
        legal_name(to.language),
        postal.0
    );
    Ok(Rendered {
        subject,
        html,
        plain,
    })
}
