//! Processes chat turns, verifies codes and renders the next page.
//! Requirements: AI-003, AI-021, AI-026, AI-029, BIZ-053, CON-025, INT-002, INT-004, INT-038, INT-041, INT-047, INT-050, PRIV-008, SEC-014, SEC-040, SEC-042, WEB-006, WEB-007, WEB-014.

use super::*;

pub(super) type Step = Result<(Ask, Option<Notice>), ChatError>;

impl<C: ChatKeys> Chat<C> {
    /// INT-050: the keys' composed instant; system time with no keys.
    pub(super) fn now(&self) -> Timestamp {
        self.keys
            .as_ref()
            .map_or_else(Timestamp::now, |keys| keys.now())
    }

    /// INT-047, BIZ-053: the `g` value the page may carry: an active registered code as
    /// stored, else empty (so the hidden field never echoes an unknown, retired, reserved or
    /// contact-shaped value); a failed read carries nothing.
    pub(super) async fn carried_g(&self, raw: &str) -> String {
        if raw.is_empty() {
            return String::new();
        }
        let read = async {
            let mut db = self.pool.acquire().await;
            let db = db.as_mut().map_err(|_| IntakeError::Database)?;
            request_source(db, Some(raw)).await
        };
        match read.await.inspect_err(|e| step_failed("source code", e)) {
            Ok(code) if code != WEB_SOURCE => code,
            _ => String::new(),
        }
    }

    /// SEC-014, SEC-040, SEC-042: intake's [`admit_chat`] for this `POST`, keyed on the
    /// guard's cookie-derived [`ChatCsrf`] (never the posted `csrf` field) and trusted IP, before
    /// any read, scrub, code, opt-out, vault or dispatch step.
    pub(super) async fn admitted(
        &self,
        turn: &Turn,
        form: &Posted,
        (id, ip): (Uuid, Option<IpAddr>),
    ) -> Result<ChatAdmit, ChatError> {
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(database_failure(IntakeError::Database))?;
        let texting = match &self.keys {
            Some(keys) => keys.live_number(&mut db).await?.is_some(),
            None => false,
        };
        let post = match form.step.as_str() {
            "number" | "code" => ChatPost::Step,
            _ if texting => ChatPost::Screen(id),
            _ => ChatPost::Message(id),
        };
        let browser = ChatBrowser {
            proof: &turn.csrf,
            ip,
            live: self.env == Environment::Live,
        };
        let g = Some(turn.g.as_str()).filter(|g| !g.is_empty());
        admit_chat(&mut db, &turn.key(), browser, (post, g, self.now())).await
    }

    /// A fresh chat (a new key, nothing carried) for a `POST` that is not this browser's
    /// live session; nothing of the post ran.
    pub(super) async fn fresh(&self, turn: Turn) -> Response {
        let fresh = Turn {
            csrf: turn.csrf,
            chat: fresh_id().simple().to_string(),
            g: turn.g,
            said: Vec::new(),
            number: String::new(),
            photo: None,
        };
        self.render(fresh, (Ask::Message, None), String::new())
            .await
    }

    /// SEC-014, INT-004, INT-038: a held `POST`: a spent session gets only the pre-code
    /// screen (911, opt-out and age words still answer, the age bar is kept; nothing is read by
    /// the keys), a refused new session [`TRY_LATER`], a failed admission [`FAILED`].
    pub(super) async fn held(
        &self,
        mut turn: Turn,
        form: &Posted,
        id: Uuid,
        held: Result<ChatAdmit, ChatError>,
    ) -> Response {
        let (ask, notice) = match held {
            Ok(ChatAdmit::Spent) => self
                .spent(&mut turn, form, id)
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "web-chat spent screen failed");
                    (Ask::Message, Some(FAILED))
                }),
            Ok(_) => (Ask::Message, Some(TRY_LATER)),
            Err(error) => {
                tracing::warn!(%error, "web-chat admission failed");
                (Ask::Message, Some(FAILED))
            }
        };
        let words = refill(form, ask, notice);
        self.render(turn, (ask, notice), words).await
    }

    /// INT-004, INT-038: the spent session's message through the pre-code screen
    /// only, scrubbed by [`Scrub`]; a screen answer shows, anything else is [`TRY_LATER`].
    pub(super) async fn spent(&self, turn: &mut Turn, form: &Posted, id: Uuid) -> Step {
        let words = (self.scrub)(&form.words);
        let msg = ChatIn {
            message_id: id,
            words: &words,
            received_at: self.now(),
        };
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(database_failure(IntakeError::Database))?;
        let none = SecretString::from(String::new());
        match chat_message(&mut db, &none, &turn.key(), &msg, self.intake).await? {
            ChatAnswer::Shown(_, body) => {
                turn.add(true, &body);
                Ok((Ask::Message, None))
            }
            _ => Ok((Ask::Message, Some(TRY_LATER))),
        }
    }

    /// INT-041: prepare the actual page before taking the request locks; return precisely the HTML
    /// whose successful render allows the card/notice commit, not a second later render. AI-029:
    /// no connection is held here while the keys' turn runs; it takes its own from the
    /// pool, so an AI reading inside it never waits holding one.
    pub(super) async fn try_rendered(
        &self,
        turn: &Turn,
        form: &Posted,
        id: Uuid,
    ) -> Option<Response> {
        let keys = self.keys.as_ref().filter(|keys| keys.has_codes())?;
        if matches!(form.step.as_str(), "number" | "code") || form.words.trim().is_empty() {
            return None;
        }
        let mut db = self.pool.acquire().await.ok()?;
        let verified = chat_contact(&mut db, &turn.key()).await.ok()?.is_some();
        drop(db);
        if !verified {
            return None;
        }
        let mut page = match self
            .build_page(
                turn.clone(),
                (Ask::Message, None),
                String::new(),
                (String::new(), true),
            )
            .await
            .inspect_err(|error| step_failed("page before the turn", error))
        {
            Ok(page) => page,
            Err(_) => return Some(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        };
        let raw = SecretString::from(form.words.clone());
        let render = move |words: &str, web: &WebTurn| {
            let base = page.turn.clone();
            page.turn.add(false, words);
            page.turn.show_page(web);
            let html = page.render().map_err(|_| IntakeError::Template);
            page.turn = base;
            html
        };
        let result = keys
            .rendered_turn(&self.pool, &turn.key(), (id, &raw), self.intake, render)
            .await;
        self.rendered_response(turn, form, result).await
    }

    /// Map the render transaction's result after releasing the database connection.
    pub(super) async fn rendered_response(
        &self,
        turn: &Turn,
        form: &Posted,
        result: Result<Option<String>, ChatError>,
    ) -> Option<Response> {
        match result {
            Ok(Some(html)) => Some(Html(html).into_response()),
            Ok(None) => None,
            Err(ChatError::TextingLive) => {
                let mut handoff = turn.clone();
                handoff.said.clear();
                Some(self.render(handoff, (Ask::Live, None), String::new()).await)
            }
            Err(error) => {
                step_failed("verified turn", &error);
                let words = refill(form, Ask::Message, Some(FAILED));
                let failed = (Ask::Message, Some(FAILED));
                Some(self.render(turn.clone(), failed, words).await)
            }
        }
    }

    /// One turn for the posted form's step; a failed step asks for the job again with
    /// [`FAILED`].
    pub(super) async fn turned(
        &self,
        db: PoolConnection<Postgres>,
        turn: &mut Turn,
        form: &Posted,
        (id, ip): (Uuid, Option<IpAddr>),
    ) -> (Ask, Option<Notice>) {
        let step = self.dispatch(db, turn, form, (id, ip)).await;
        step.unwrap_or_else(|error| {
            if error == ChatError::TextingLive {
                turn.said.clear();
                turn.number.clear();
                return (Ask::Live, None);
            }
            tracing::warn!(%error, "web-chat turn failed");
            (Ask::Message, Some(FAILED))
        })
    }

    /// CON-025: refuse stale steps before a vault, Verify or intake write. Both code steps
    /// give `db` back first. Production takes connections as needed and holds none
    /// while Verify sends or checks.
    pub(super) async fn dispatch(
        &self,
        mut db: PoolConnection<Postgres>,
        turn: &mut Turn,
        form: &Posted,
        (id, ip): (Uuid, Option<IpAddr>),
    ) -> Step {
        if let Some(done) = self.stale_step(&mut db, turn, form, id).await? {
            return Ok(done);
        }
        match form.step.as_str() {
            "number" => {
                drop(db);
                self.number(turn, ip).await
            }
            "code" => {
                drop(db);
                self.code(turn, (&form.code, &form.said), ip).await
            }
            _ => self.message(&mut db, turn, id, &form.words).await,
        }
    }

    /// [`Self::dispatch`]'s checks before any step: an opt-out message, or live texting with no open
    /// web chat; `None` when the step goes on.
    pub(super) async fn stale_step(
        &self,
        db: &mut PgConnection,
        turn: &mut Turn,
        form: &Posted,
        id: Uuid,
    ) -> Result<Option<(Ask, Option<Notice>)>, ChatError> {
        if !matches!(form.step.as_str(), "number" | "code")
            && let Some(answer) = chat_opt_out(
                db,
                &turn.key(),
                &ChatIn {
                    message_id: id,
                    words: &form.words,
                    received_at: self.now(),
                },
            )
            .await
            .or_else(|error| match error {
                ChatError::UnknownSession => Ok(None),
                other => Err(other),
            })?
            && let ChatAnswer::Shown(_, body) = answer
        {
            turn.said.clear();
            turn.add(true, &body);
            let live = match &self.keys {
                Some(keys) => keys.live_number(db).await?.is_some(),
                None => false,
            };
            return Ok(Some((if live { Ask::Live } else { Ask::Message }, None)));
        }
        if let Some(keys) = &self.keys
            && let Some(number) = keys.live_number(db).await?
            && !chat_web_open(db, &turn.key()).await?
        {
            turn.said.clear();
            turn.number.clear();
            if !matches!(form.step.as_str(), "number" | "code") {
                self.live_message(db, turn, id, &form.words, number).await?;
            }
            return Ok(Some((Ask::Live, None)));
        }
        Ok(None)
    }

    /// INT-004, INT-038, TD-CON-36: screen only; do not retain pre-code words or open a session.
    pub(super) async fn live_message(
        &self,
        db: &mut PgConnection,
        turn: &mut Turn,
        id: Uuid,
        raw: &str,
        number: String,
    ) -> Result<(), ChatError> {
        let key = turn.key();
        let words = (self.scrub)(raw);
        let msg = ChatIn {
            message_id: id,
            words: &words,
            received_at: self.now(),
        };
        let answer = if let Some(keys) = &self.keys
            && chat_contact(db, &key).await?.is_some()
        {
            let raw = SecretString::from(raw.to_owned());
            keys.turn_with_texting(db, &key, (&msg, &raw), self.intake, Some(number))
                .await?
        } else {
            None
        };
        let answer = match answer {
            Some(answer) => answer,
            None => web_chat_screen(&words, self.intake)?,
        };
        if let ChatAnswer::Shown(template, body) = answer {
            if let Some(keys) = &self.keys
                && (is_safety_template(template)
                    || template == laftly_intake::api::rules::UNDER_18_TEMPLATE)
                && chat_contact(db, &key).await?.is_some()
            {
                return self
                    .live_stop(db, keys, turn, (&key, &msg), (template, &body))
                    .await;
            }
            turn.add(true, &body);
        }
        Ok(())
    }

    /// INT-004, INT-038: a verified session's 911-list or under-18 message while live
    /// goes through the verified page dispatch, so the SAFE hold is placed (`warned_by` 'page')
    /// or the request is closed, cancelled and audited (under 13 purged) under the request lock;
    /// only its page replies are shown, never a text. A failed 911 dispatch still shows INT-004's
    /// words; a failed age stop is an error, so the age reply never shows without the stop.
    pub(super) async fn live_stop(
        &self,
        db: &mut PgConnection,
        keys: &C,
        turn: &mut Turn,
        (key, msg): (&SecretString, &ChatIn<'_>),
        (template, body): (&str, &str),
    ) -> Result<(), ChatError> {
        match keys.page_turn(db, key, msg, self.intake).await {
            Ok(page) => page.replies.iter().for_each(|r| turn.add(true, &r.body)),
            Err(error) if is_safety_template(template) => {
                tracing::warn!(%error, "live 911 page dispatch failed");
                turn.add(true, body);
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// On the page dispatch, her scrubbed words through the keys' secret-carrying
    /// [`ChatKeys::page_turn`]; a vault read that fell back is refused, never sent on.
    pub(super) async fn page_message(
        &self,
        db: &mut PgConnection,
        turn: &mut Turn,
        (id, words, now): (Uuid, &str, Timestamp),
        go_on: bool,
    ) -> Step {
        let keys = self.keys.as_ref().ok_or(ChatError::UnknownSession)?;
        if !go_on {
            return Err(ChatError::Vault);
        }
        let msg = ChatIn {
            message_id: id,
            words,
            received_at: now,
        };
        let page = keys.page_turn(db, &turn.key(), &msg, self.intake).await?;
        turn.add(false, words);
        turn.show_page(&page);
        Ok((Ask::Message, None))
    }

    /// INT-002, PRIV-008, AI-003: her words, scrubbed by the keys' [`ChatKeys::read`]
    /// (with no keys by [`Scrub`]), as the chat message under message ID `id`.
    pub(super) async fn message(
        &self,
        db: &mut PgConnection,
        turn: &mut Turn,
        id: Uuid,
        raw: &str,
    ) -> Step {
        let (key, now) = (turn.key(), self.now());
        let raw = SecretString::from(raw.to_owned());
        let keys = self
            .keys
            .as_ref()
            .filter(|k| self.page_dispatch || k.has_codes());
        let ChatRead { words, go_on } = match keys {
            Some(keys) => keys.read(db, &key, &raw).await?,
            None => ChatRead {
                words: (self.scrub)(raw.expose_secret()),
                go_on: true,
            },
        };
        if words.trim().is_empty() {
            return Ok((Ask::Message, Some(EMPTY)));
        }
        if self.page_dispatch {
            return self.page_message(db, turn, (id, &words, now), go_on).await;
        }
        start_chat(
            db,
            &key,
            Some(turn.g.as_str()).filter(|g| !g.is_empty()),
            now,
        )
        .await?;
        let msg = ChatIn {
            message_id: id,
            words: &words,
            received_at: now,
        };
        let Some(answer) = self.said(db, &key, (&msg, &raw), go_on).await? else {
            step_failed("message", &ChatError::Vault);
            return Ok((Ask::Message, Some(FAILED)));
        };
        // A11Y-030: only an answered message joins the chat; a failed one is in the box.
        turn.add(false, &words);
        match answer {
            ChatAnswer::Shown(template, text) => turn.reply(template, &text),
            ChatAnswer::AskNumber => return Ok((Ask::Number, None)),
            ChatAnswer::Page(replies) => {
                for reply in replies {
                    turn.reply(reply.template, &reply.body);
                }
            }
        }
        Ok((Ask::Message, None))
    }

    /// The message's turn in intake: through the keys with the raw words; after a vault
    /// read that fell back (`go_on` false) only the opt-out check, `None` when it took nothing;
    /// with no keys `chat_message`.
    pub(super) async fn said(
        &self,
        db: &mut PgConnection,
        key: &SecretString,
        (msg, raw): (&ChatIn<'_>, &SecretString),
        go_on: bool,
    ) -> Result<Option<ChatAnswer>, ChatError> {
        match self.keys.as_ref().filter(|keys| keys.has_codes()) {
            Some(keys) if go_on => {
                keys.turn_with_texting(db, key, (msg, raw), self.intake, None)
                    .await
            }
            Some(_) => chat_opt_out(db, key, msg).await,
            None => {
                // Without keys no session passes the code, so the text path never reads it.
                let secret = SecretString::from(String::new());
                chat_message(db, &secret, key, msg, self.intake)
                    .await
                    .map(Some)
            }
        }
    }

    /// CON-025: the typed number gets a Verify code; without keys nothing is sent,
    /// stored or shown back. A send past SEC-014's limits shows the same try-later line.
    pub(super) async fn number(&self, turn: &mut Turn, ip: Option<IpAddr>) -> Step {
        let Some(keys) = self.keys.as_ref().filter(|keys| keys.has_codes()) else {
            turn.number.clear();
            return Ok((Ask::Number, Some(NO_CODES)));
        };
        let number = SecretString::from(turn.number.clone());
        match keys
            .send(&self.pool, &turn.key(), (&number, ip), keys.now())
            .await
        {
            Ok(true) => Ok((Ask::Code, None)),
            Ok(false) => Ok((Ask::Message, None)),
            Err(ChatError::BadNumber) => Ok((Ask::Number, Some(BAD_NUMBER))),
            Err(ChatError::OptedOut) => Ok((Ask::Number, Some(OPTED_OUT))),
            Err(ChatError::SendLimitLive) => Ok((Ask::Code, Some(NO_CODES))),
            Err(ChatError::CodeStep | ChatError::SendLimit) => Ok((Ask::Number, Some(NO_CODES))),
            Err(error) => Err(error),
        }
    }

    /// CON-025, SEC-014: the typed code for the number the code form posted back.
    pub(super) async fn code(
        &self,
        turn: &mut Turn,
        (typed, said): (&str, &str),
        ip: Option<IpAddr>,
    ) -> Step {
        let Some(keys) = self.keys.as_ref().filter(|keys| keys.has_codes()) else {
            return Ok((Ask::Number, Some(NO_CODES)));
        };
        let number = SecretString::from(turn.number.clone());
        let settings = ChatSettings {
            language: language_from_code("en"),
            settings: self.intake,
            ip,
        };
        let said = replay_said(said);
        let both = (&number, typed.trim(), &said);
        match keys
            .check_replay(&self.pool, &turn.key(), both, (settings, keys.now()))
            .await
        {
            Ok((checked, replies)) => {
                if let Checked::Stopped(_, body) = &checked {
                    turn.add(true, body);
                }
                for reply in replies {
                    turn.add(true, &reply.body);
                }
                Ok(after_check(&checked))
            }
            Err(ChatError::CodeStep) => Ok((Ask::Code, Some(NO_CODES))),
            Err(error) => Err(error),
        }
    }

    /// CON-025, AI-021, A11Y-035: the start screen of a new chat with the home request
    /// box's words in the chat box, for her to send; words over [`WORDS_MAX_CHARS`] are refused
    /// by [`Chat::too_long`]. Nothing is written, queued, sent or logged: the words are
    /// only escaped into the page.
    pub(super) async fn carried(&self, csrf: String, job: &str) -> Response {
        let mut turn = Turn {
            csrf,
            chat: fresh_id().simple().to_string(),
            g: String::new(),
            said: Vec::new(),
            number: String::new(),
            photo: None,
        };
        if !words_fit(job) {
            return self.too_long(turn, job).await;
        }
        let words = job.to_owned();
        let screened = self.screen_carry(&mut turn, &words).await;
        match screened.inspect_err(|error| step_failed("home box screen", error)) {
            Ok(true) => self.render(turn, (Ask::Live, None), String::new()).await,
            Ok(false) => self.render(turn, (Ask::Message, None), words).await,
            Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }

    /// A11Y-030: an over-limit message or carry, refused before any scrub,
    /// database or provider work: the error, and her first [`WORDS_MAX_CHARS`] back in the box,
    /// escaped. Nothing is stored, logged or added to `said`; she must send again.
    pub(super) async fn too_long(&self, turn: Turn, words: &str) -> Response {
        let words = box_first(words);
        let state = (String::new(), false);
        self.render_page(turn, (Ask::Message, Some(TOO_LONG)), words, state)
            .await
    }

    /// CON-025: screen a carried message only while texting is live.
    pub(super) async fn screen_carry(
        &self,
        turn: &mut Turn,
        words: &str,
    ) -> Result<bool, ChatError> {
        let Some(keys) = &self.keys else {
            return Ok(false);
        };
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(database_failure(laftly_intake::api::IntakeError::Database))?;
        let Some(number) = keys.live_number(&mut db).await? else {
            return Ok(false);
        };
        self.live_message(&mut db, turn, fresh_id(), words, number)
            .await?;
        Ok(true)
    }

    /// The page for `turn` asking `ask` with `notice`, `words` already in the chat box (WEB-014,
    /// WEB-006, AI-026, WEB-007).
    pub(super) async fn render(
        &self,
        mut turn: Turn,
        (mut ask, mut notice): (Ask, Option<Notice>),
        mut words: String,
    ) -> Response {
        let (number, verified) = match self.render_state(&turn, ask).await {
            Ok(state) => state,
            Err(error) => {
                // FAILED follows a step that was logged: one fault is one line.
                if notice != Some(FAILED) {
                    step_failed("page state", &error);
                }
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
        };
        if number.is_some() || ask == Ask::Live {
            if ask != Ask::Live {
                turn.said.clear();
            }
            turn.number.clear();
            turn.g.clear();
            turn.photo = None;
            words.clear();
            notice = None;
            ask = if number.is_some() || (verified && ask == Ask::Live) {
                Ask::Live
            } else {
                Ask::Message
            };
        }
        self.render_page(
            turn,
            (ask, notice),
            words,
            (number.unwrap_or_default(), verified),
        )
        .await
    }

    /// CON-025: read the current switch and server-held verification state, not posted fields.
    pub(super) async fn render_state(
        &self,
        turn: &Turn,
        ask: Ask,
    ) -> Result<(Option<String>, bool), ChatError> {
        let Some(keys) = &self.keys else {
            return Ok((None, false));
        };
        let mut db = self
            .pool
            .acquire()
            .await
            .map_err(database_failure(laftly_intake::api::IntakeError::Database))?;
        let number = if ask != Ask::Live && chat_web_open(&mut db, &turn.key()).await? {
            None
        } else {
            keys.live_number(&mut db).await?
        };
        let verified = chat_contact(&mut db, &turn.key()).await?.is_some();
        Ok((number, verified))
    }

    /// Build the four render states with no stale phone or code values in the live states.
    pub(super) async fn render_page(
        &self,
        turn: Turn,
        (ask, notice): (Ask, Option<Notice>),
        words: String,
        (live_number, verified): (String, bool),
    ) -> Response {
        let page = match self
            .build_page(turn, (ask, notice), words, (live_number, verified))
            .await
            .inspect_err(|error| step_failed("page", error))
        {
            Ok(page) => page,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        match page.render() {
            Ok(html) => Html(html).into_response(),
            Err(error) => {
                tracing::error!(%error, "request page render failed");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        }
    }
    /// Build the page before rendering; no DB access in the prepared turn's renderer.
    pub(super) async fn build_page(
        &self,
        mut turn: Turn,
        (ask, notice): (Ask, Option<Notice>),
        words: String,
        (live_number, verified): (String, bool),
    ) -> Result<RequestPage, ChatError> {
        if !keeps_number(ask, notice) {
            turn.number.clear();
        }
        let spanish = IntakeSettings {
            spanish_conversations_on: true,
            ..self.intake
        };
        let es = web_chat_consent_text(language_from_code("es"), spanish);
        let en = web_chat_consent_text(language_from_code("en"), self.intake);
        let (Ok(consent_es), Ok(consent_en)) = (es, en) else {
            return Err(IntakeError::Template.into());
        };
        let (notice, error) = notice.unwrap_or(("", false));
        let existing = if ask == Ask::Live && live_number.is_empty() {
            self.existing_text(&turn).await?
        } else {
            ("en", String::new())
        };
        Ok(RequestPage {
            banner_shown: banner_shown(&self.pool).await,
            ai_on: ai_line_shown(&self.pool, self.env).await,
            live_number,
            existing,
            verified,
            consent_es,
            consent_en,
            turn,
            ask,
            notice,
            error,
            message: fresh_id().to_string(),
            words,
        })
    }
}
