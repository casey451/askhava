//! Renders business notices and their subject lines.
//! Requirements: BIZ-018, BIZ-019, CARD-020, CARD-021, PICK-021, PICK-037, PICK-050, PRIV-027, SEC-028, WORD-002, WORD-008.

use super::*;

#[derive(Template)]
#[template(
    ext = "html",
    source = r#"{% extends "email_layout.html" %}{% block content %}
{% for line in lines %}<p>{{ line }}</p>
{% endfor %}{% if let Some(url) = link %}<p><a href="{{ url }}" style="color:#245849;text-decoration:underline;">{{ url }}</a></p>{% endif %}
{% endblock %}"#
)]
struct NoticeView<'a> {
    pub(super) lang: &'a str,
    pub(super) subject: &'a str,
    pub(super) lines: &'a [String],
    pub(super) link: Option<&'a str>,
    pub(super) why: &'a str,
    pub(super) manage_url: &'a str,
    pub(super) manage_label: &'a str,
    pub(super) legal: &'a str,
    pub(super) postal: &'a str,
}

/// The words of `id` for `person`, `{link}` filled with their own signed link; a
/// template that needs a value the notice lacks, `{link}` included, is an error.
pub(super) fn words(n: &Parsed, id: &str, link: Option<&str>) -> Result<String, EmailError> {
    let mut pairs: Vec<(&str, &str)> = n
        .values
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    pairs.extend(link.map(|l| ("link", l)));
    let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
    let text = registry.render(id, Language::En, false, &pairs);
    Ok(text.map_err(|_| EmailError::Template)?.body)
}

/// CARD-020: "<short_name>: New <category> job in <town>. Quote by <time>." from the card's
/// values; the short name is the brand's (WORD-008).
fn card_subject(n: &Parsed) -> String {
    let value = |key: &str| {
        let found = n.values.iter().find(|(k, _)| k == key);
        found.map_or("", |(_, v)| v.as_str())
    };
    let (trade, town, time) = (value("trade"), value("town"), value("time"));
    let short = short_name(Language::En);
    format!("{short}: New {trade} job in {town}. Quote by {time}.")
}

/// CARD-021, CARD-020: an EMERGENCY card's own subject, else the card's CARD-020 subject, else
/// the first sentence of `body`.
fn subject_of(n: &Parsed, body: &str) -> String {
    match (&n.emergency, &n.card) {
        (Some([subject, _]), _) => subject.clone(),
        (None, Some(_)) => card_subject(n),
        (None, None) => body
            .split_inclusive(". ")
            .next()
            .unwrap_or(body)
            .trim()
            .to_owned(),
    }
}

/// BIZ-019, CARD-020, CARD-021, PRIV-027, SEC-028: the email to `person`: an EMERGENCY card's
/// first line, the notice's words, its `{link}` as a link of its own below them (and, for a card,
/// the card, the WORD-002 statement and one link to the signed-in job page; no image), in the
/// layout with the business footer, under [`subject_of`].
pub(super) fn render(
    sender: &NoticeSender,
    n: &Parsed,
    link: Option<&str>,
) -> Result<Rendered, EmailError> {
    const MARK: &str = "\u{1}";
    let marked = words(n, &n.template, Some(MARK))?;
    if marked.contains(MARK) && link.is_none() {
        return Err(EmailError::Template);
    }
    let body = marked.replace(MARK, "").trim_end().to_owned();
    let subject = subject_of(n, &body);
    let mut lines: Vec<String> = n.emergency.iter().map(|[_, f]| f.clone()).collect();
    lines.push(body);
    let mut page = link.filter(|_| marked.contains(MARK));
    if let Some([card, statement, url]) = &n.card {
        lines.extend([card.clone(), statement.clone()]);
        page = Some(url.as_str());
    }
    laid_out(sender, (subject, &lines), page)
}

/// SEC-028: `lines` and the optional `page` link in the email layout with the business footer,
/// as HTML and plain text, under `subject` (English, BIZ-018).
fn laid_out(
    sender: &NoticeSender,
    (subject, lines): (String, &[String]),
    page: Option<&str>,
) -> Result<Rendered, EmailError> {
    let (why, manage_label) = footer_lines(Audience::Business, Language::En);
    let (portal, legal) = (PORTAL.to_string(), legal_name(Language::En));
    let view = NoticeView {
        lang: "en",
        subject: &subject,
        lines,
        link: page,
        why: &why,
        manage_url: &portal,
        manage_label,
        legal,
        postal: &sender.postal,
    };
    let html = view.render().map_err(|_| EmailError::Template)?;
    let page = page.map(|u| format!("{u}\n")).unwrap_or_default();
    let plain = format!(
        "{}\n{page}\n--\n{why}\n{manage_label}: {portal}\n{legal}, {}\n",
        lines.join("\n"),
        sender.postal
    );
    Ok(Rendered {
        subject,
        html,
        plain,
    })
}

/// PICK-037: "25" for 2500 cents, "12.50" for 1250: the fixed fee as the body shows it.
fn dollars(cents: u64) -> String {
    match cents % 100 {
        0 => (cents / 100).to_string(),
        rest => format!("{}.{rest:02}", cents / 100),
    }
}

/// PICK-037's subject: an emergency reminder's own (`n.emergency`), else the notice's own words
/// up to its "Can't take it" sentence, as "Laftly: A homeowner picked your quote for job <n>.
/// Accept by <time>." (the EMERGENCY one for `pick_notice_emergency`).
fn pick_subject(n: &Parsed) -> Result<String, EmailError> {
    if let Some([subject, _]) = &n.emergency {
        return Ok(subject.clone());
    }
    let words = words(n, &n.template, None)?;
    let (subject, _) = words
        .split_once(" Can't take it:")
        .ok_or(EmailError::Template)?;
    Ok(subject.to_owned())
}

/// PICK-037, PICK-050, PICK-021: the pick email: an emergency reminder's first
/// line, then the body opening with PICK-037's fee sentence ("tap Confirm and pay $<fee>", or
/// "tap Confirm" alone when no fee is due) and the "Can't take it" line, under PICK-037's subject,
/// with the recipient's own Confirm link in the link slot.
fn render_pick(
    sender: &NoticeSender,
    n: &Parsed,
    email: &PickEmail,
) -> Result<Rendered, EmailError> {
    let fee = dollars(email.fee_cents);
    let mut pairs: Vec<(&str, &str)> = n
        .values
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let facts = [("job_type", &email.job_type), ("town", &email.town)];
    pairs.extend(facts.map(|(k, v)| (k, v.as_str())));
    pairs.push(("fee", &fee));
    let id = PICK_EMAIL[usize::from(email.fee_cents == 0)];
    let registry = Registry::embedded().map_err(|_| EmailError::Template)?;
    let body = registry.render(id, Language::En, false, &pairs);
    let body = body.map_err(|_| EmailError::Template)?.body;
    let mut lines: Vec<String> = n.emergency.iter().map(|[_, f]| f.clone()).collect();
    lines.push(body);
    laid_out(
        sender,
        (pick_subject(n)?, &lines),
        Some(email.link.expose_secret()),
    )
}

/// PICK-037: the pick email for `person` (a mailbox), or none: no "Accept by", or no link
/// from the composition (which mints none for an end not after `now`), sends that mailbox no
/// email; a failed read there is the composition's error and fails the task.
async fn pick_rendered(
    db: &mut PgConnection,
    (sender, checks): (&NoticeSender, &impl SendChecks),
    n: &Parsed,
    (person, now): (Uuid, Timestamp),
) -> Result<Option<Rendered>, EmailError> {
    let pick = n.pick.ok_or(EmailError::Template)?;
    let Some(ends) = n.deadline else {
        return Ok(None);
    };
    let ask = PickEmailAsk {
        pick,
        business: n.business,
        mailbox: person,
        now,
        ends,
    };
    match checks.pick_email(db, ask).await? {
        Some(email) => render_pick(sender, n, &email).map(Some),
        None => Ok(None),
    }
}

/// `person`'s signed link, or none without a job number; a template with `{link}` then
/// fails rather than send the shared, unsigned portal address.
pub(super) fn link_for(
    sender: &NoticeSender,
    n: &Parsed,
    person: Uuid,
    now: Timestamp,
) -> Option<String> {
    n.job
        .and_then(|job| sign_in_link(&sender.links, person, job, now + LINK_LIFE))
}

/// True only for a new email row. A pick without a link and a replay both return false.
pub(super) async fn store_email(
    db: &mut PgConnection,
    (sender, checks): (&NoticeSender, &impl SendChecks),
    n: &Parsed,
    (person, now): (Uuid, Timestamp),
) -> Result<bool, EmailError> {
    let rendered = if PICK_TEMPLATES.contains(&n.template.as_str()) {
        match pick_rendered(db, (sender, checks), n, (person, now)).await? {
            Some(rendered) => rendered,
            None => return Ok(false),
        }
    } else {
        render(sender, n, link_for(sender, n, person, now).as_deref())?
    };
    let mut parts = vec![n.template.clone(), person.to_string()];
    parts.extend(n.subject.iter().map(Uuid::to_string));
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let key = IdempotencyKey::derive(&sender.secret, EMAIL_ACTION, &parts);
    let ids = (n.template.as_str(), person, n.subject.as_slice());
    let kind = audience_kind(Audience::Business);
    let args = (key.as_str(), ids, kind, false);
    let (_, created) = models::insert_email(db, args, &rendered, now).await?;
    Ok(created)
}
