//! Handles photo submissions from the request page.
//! Requirements: CON-025, INT-044, PRIV-016, SEC-042.

use super::*;

/// INT-044, SEC-042: only a form admitted by the composition guard can reach storage.
pub(super) async fn photo_post<C: ChatKeys>(
    State(chat): State<Chat<C>>,
    csrf: Option<Extension<ChatCsrf>>,
    mut request: Request,
) -> Response {
    let Some(checked) = request.extensions_mut().remove::<CheckedPhotoPost>() else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Some(keys) = &chat.keys else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let db = chat.pool.acquire().await;
    let Ok(mut db) = db.inspect_err(|_| step_failed("photo", &IntakeError::Database)) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let csrf = token(csrf);
    let browser = ChatBrowser {
        proof: &csrf,
        ip: None,
        live: chat.env == Environment::Live,
    };
    let at = (ChatPost::Step, None, chat.now());
    let admitted = admit_chat(&mut db, &checked.key, browser, at).await;
    match admitted.inspect_err(|error| step_failed("photo admission", error)) {
        Ok(ChatAdmit::Go) => {}
        Ok(ChatAdmit::Refused) => return StatusCode::FORBIDDEN.into_response(),
        Ok(_) => return StatusCode::CONFLICT.into_response(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
    let mut turn = Turn {
        csrf,
        chat: checked.key.expose_secret().to_owned(),
        g: String::new(),
        said: Vec::new(),
        number: String::new(),
        photo: None,
    };
    match keys.photo_turn(&mut db, checked, chat.intake).await {
        Ok(page) => {
            turn.show_page(&page);
            drop(db);
            chat.render(turn, (Ask::Message, None), String::new()).await
        }
        Err(
            ChatError::Intake(laftly_intake::api::IntakeError::UnknownRequest)
            | ChatError::UnknownSession,
        ) => StatusCode::CONFLICT.into_response(),
        Err(error) => {
            step_failed("photo", &error);
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// CON-025, PRIV-016: the one warning for a failed step whose error the page can't show:
/// the step and the error's fixed text, never her words, a number or a code.
pub(super) fn step_failed(step: &'static str, error: &dyn std::error::Error) {
    tracing::warn!(step, %error, "web-chat step failed");
}

/// Count raw lines before history truncation. Never replay a truncated prefix or suffix.
pub(super) fn replay_said(said: &str) -> SecretString {
    let lines: Vec<_> = said.lines().collect();
    if lines.len() > MAX_SAID
        || lines
            .iter()
            .any(|line| line.chars().count() > SAID_LINE_MAX_CHARS)
    {
        return SecretString::from(String::new());
    }
    let hers: Vec<_> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("you "))
        .collect();
    SecretString::from(hers.join("\n"))
}

/// The last [`MAX_SAID`] well-formed `said` lines, parsed in bounded memory (at
/// most `MAX_SAID + 1` lines held); a line over [`SAID_LINE_MAX_CHARS`] is dropped unread. Shown
/// only, never proof of anything (codes replay through [`replay_said`]).
pub(super) fn recent_said(said: &str) -> Vec<Said> {
    let mut kept = std::collections::VecDeque::with_capacity(MAX_SAID + 1);
    let fits = |line: &&str| {
        line.len() <= 4 * SAID_LINE_MAX_CHARS && line.chars().count() <= SAID_LINE_MAX_CHARS
    };
    for line in said.lines().filter(fits).filter_map(said_line) {
        kept.push_back(line);
        if kept.len() > MAX_SAID {
            kept.pop_front();
        }
    }
    kept.into()
}
