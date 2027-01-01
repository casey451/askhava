//! Wires public pages and serves the market and business routes.
//! Requirements: BIZ-036, CON-005, TXT-035, WEB-001, WEB-002, WEB-005, WEB-007, WEB-009, WEB-012, WEB-017, WEB-018, WEB-019, WEB-020, WEB-021, WEB-022, WEB-024, WEB-028, WORD-013.

use super::*;

/// WEB-001, WEB-012: the site pages' router over `pool`, with `pages`' settings and its own
/// home numbers cache of `HOME_NUMBERS_WINDOW`.
pub fn page_routes(pool: PgPool, pages: SitePages) -> Router {
    page_routes_with(pool, pages, HomeNumbersCache::default())
}

/// WEB-001, WEB-012, WEB-028: [`page_routes`] with the home numbers cache `numbers`, which
/// this router alone holds.
pub fn page_routes_with(pool: PgPool, pages: SitePages, numbers: HomeNumbersCache) -> Router {
    let state = Arc::new((pool, pages));
    let home = {
        let (state, numbers) = (Arc::clone(&state), Arc::new(numbers));
        move |csrf: Option<Extension<ChatCsrf>>| async move {
            let csrf = csrf.map(|Extension(ChatCsrf(token))| token);
            let read = home_read(&state.0, &state.1, Some(&numbers), csrf.unwrap_or_default());
            respond_home(read.await)
        }
    };
    let how = {
        let pool = state.0.clone();
        move || async move { respond(how_it_works_html(&pool, false).await) }
    };
    let es = {
        let pool = state.0.clone();
        move || async move { respond(how_it_works_html(&pool, true).await) }
    };
    let statement = {
        let (pool, doc) = (state.0.clone(), Arc::new(accessibility_statement()));
        move || async move {
            let banner_shown = banner_shown(&pool).await;
            respond(
                AccessibilityPage {
                    banner_shown,
                    doc: &doc,
                }
                .render(),
            )
        }
    };
    Router::new()
        .route(HOME_PATH, get(home.clone()))
        .route(OLD_CATEGORIES_PATH, get(home.clone()))
        .route(OLD_EVENTS_PATH, get(home))
        .route(HOW_IT_WORKS_PATH, get(how))
        .route(ES_HOW_IT_WORKS_PATH, get(es))
        .route(ACCESSIBILITY_PATH, get(statement))
        .merge(business_routes(&state))
}

/// WEB-002, WEB-018 to WEB-021, WEB-024: the Spanish home, both business pages and the business
/// help page over the shared pool and settings.
fn business_routes(state: &Arc<(PgPool, SitePages)>) -> Router {
    let page = |spanish: bool| {
        let state = Arc::clone(state);
        move || async move { business_page(&state.0, &state.1, spanish).await }
    };
    let es_home = {
        let state = Arc::clone(state);
        move || async move { respond(es_home_html(&state.0, &state.1).await) }
    };
    let help = {
        let pool = state.0.clone();
        move || async move {
            let banner_shown = banner_shown(&pool).await;
            respond(BusinessHelpPage { banner_shown }.render())
        }
    };
    Router::new()
        .route(ES_HOME_PATH, get(es_home))
        .route(BUSINESS_PATH, get(page(false)))
        .route(ES_BUSINESS_PATH, get(page(true)))
        .route(BUSINESS_HELP_PATH, get(help))
}

/// WEB-002, WEB-017, WORD-013: the Spanish home page, with the texting number and its
/// Spanish consent line only while [`homeowner_texting`] answers one; no pooled connection shows
/// neither.
async fn es_home_html(pool: &PgPool, pages: &SitePages) -> Result<String, askama::Error> {
    let (banner_shown, texting) = match pool.acquire().await {
        Ok(mut db) => (
            banner_shown_on(&mut db).await,
            homeowner_texting(&mut db, pages).await,
        ),
        Err(_) => (banner_hidden(), None),
    };
    es_home_page(pages, banner_shown, texting)
}

/// The Spanish home page with its banner and texting number decided; no database. `pub(crate)`
/// for the crate's page checks.
///
/// # Errors
///
/// The template's error, or `askama::Error::Custom` when the market values are missing.
pub(crate) fn es_home_page(
    pages: &SitePages,
    banner_shown: bool,
    texting: Option<String>,
) -> Result<String, askama::Error> {
    let market = home_market().map_err(|e| askama::Error::Custom(Box::new(e)))?;
    EsHomePage {
        banner_shown,
        who: pages.who.clone(),
        fees: Fees::from_tiers(),
        market,
        texting,
    }
    .render()
}

/// WEB-018 to WEB-021, WEB-024: the business page, in Spanish when `spanish` (WEB-019). Its
/// WEB-024 line follows [`texting_on`] (TXT-035). Every read is on one pooled connection.
/// A failed facts read is a bare 500 with one warning and no values (R5), never an empty list.
async fn business_page(pool: &PgPool, pages: &SitePages, spanish: bool) -> Response {
    let read = async {
        let mut db = pool.acquire().await.ok()?;
        let facts = business_facts(&mut db, pages).await?;
        let banner_shown = banner_shown_on(&mut db).await;
        Some((facts, banner_shown, texting_on(&mut db, pages).await))
    };
    let Some((facts, banner_shown, texting_on)) = read.await else {
        tracing::warn!("business page reads failed; the page is not shown");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    respond(if spanish {
        EsBusinessPage {
            banner_shown,
            texting_on,
            facts,
        }
        .render()
    } else {
        BusinessPage {
            banner_shown,
            texting_on,
            facts,
        }
        .render()
    })
}

/// TXT-035, BIZ-036, WEB-024: whether the business page shows the switch-on line: the
/// stored business-texting switch is on and a business number is set. It fails closed: no number
/// (nothing is read), the switch off or a failed read is `false`.
pub(super) async fn texting_on(db: &mut PgConnection, pages: &SitePages) -> bool {
    let number = pages
        .business
        .0
        .as_deref()
        .and_then(|n| n.downcast_ref().cloned());
    number.is_some() && business_texting_on(db, number).await
}

/// WEB-020: a sample card per switched-on trade (the guide on no-license ones) and, per
/// switched-off trade, the waitlisted businesses that chose it, all counted in one statement;
/// `None` when a read fails.
async fn business_facts(db: &mut PgConnection, pages: &SitePages) -> Option<BusinessFacts> {
    let list = category_list(db).await.ok()?;
    let (on, off): (Vec<_>, Vec<_>) = list.categories.into_iter().partition(|c| c.enabled);
    let codes: Vec<String> = off.iter().map(|c| c.code.clone()).collect();
    let counts = waitlist_counts(db, &codes).await.ok()?;
    let card = |c: CategoryListing| SampleCard {
        guide: c.license_kind == "none",
        code: c.code,
        name: c.name,
    };
    let later = |c: CategoryListing| Waiting {
        waiting: counts.get(&c.code).copied().unwrap_or(0),
        name: c.name,
    };
    Some(BusinessFacts {
        cards: on.into_iter().map(card).collect(),
        later: off.into_iter().map(later).collect(),
        guide: pages.guide.clone(),
        who: pages.who.clone(),
        fees: Fees::from_tiers(),
        old_name: old_name(),
    })
}

/// A rendered page, or a bare 500 that names nothing (R4, R5).
pub(super) fn respond(page: Result<String, askama::Error>) -> Response {
    match page {
        Ok(html) => Html(html).into_response(),
        Err(_) => {
            tracing::error!("site page failed to render");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The served home page: a missing market value is the bare 500 with one warning and no values
/// (R4, R5); any other render failure as [`respond`].
fn respond_home(page: Result<String, askama::Error>) -> Response {
    match page {
        Err(askama::Error::Custom(_)) => {
            tracing::warn!("home page market values missing");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        page => respond(page),
    }
}

/// WEB-001, WEB-005, WEB-009, WEB-022, WEB-028: the home page, its numbers read as it renders,
/// with an empty request-box token.
///
/// # Errors
///
/// The template's error, or a custom error when the market values are missing.
pub async fn home_html(pool: &PgPool, pages: &SitePages) -> Result<String, askama::Error> {
    home_read(pool, pages, None, String::new()).await
}

/// WEB-007, WEB-028: the home page on one pooled connection: the banner, then the
/// numbers from `cache` while fresh or while another request reads them, else read (and
/// kept when the read succeeds). A read past [`HOME_NUMBERS_LIMIT`] is a failed one, and its
/// connection is closed, not given back with the query still running. A failed
/// acquire shows neither (one warning, no values, R5).
async fn home_read(
    pool: &PgPool,
    pages: &SitePages,
    cache: Option<&HomeNumbersCache>,
    csrf: String,
) -> Result<String, askama::Error> {
    let Ok(mut db) = pool.acquire().await else {
        tracing::warn!("home page database read failed; the page shows no banner and no numbers");
        return home_page(pages, false, None, (None, csrf));
    };
    let banner_shown = banner_shown_on(&mut db).await;
    let texting = homeowner_texting(&mut db, pages).await;
    let numbers = match cache.map(HomeNumbersCache::claim) {
        Some(Claim::Kept(kept)) => kept,
        claimed => {
            let read = tokio::time::timeout(HOME_NUMBERS_LIMIT, numbers(&mut db, pages.min_jobs));
            let read = read.await.unwrap_or_else(|_| {
                tracing::warn!("home numbers read took too long; the page shows none");
                db.close_on_drop();
                None
            });
            if let (Some(Claim::Read(reading)), Some(found)) = (claimed, &read) {
                reading.keep(found.clone());
            }
            read.flatten()
        }
    };
    home_page(pages, banner_shown, numbers, (texting, csrf))
}

/// WEB-017, CON-005: the homeowner texting number as the home pages show it, from
/// `businesses::api::homeowner_texting_number` at the current instant; `None` before Gate C, with
/// texting off or paused, or on a failed read (one warning, never the number).
async fn homeowner_texting(db: &mut PgConnection, pages: &SitePages) -> Option<String> {
    let number = pages
        .homeowner
        .0
        .as_deref()
        .and_then(|n| n.downcast_ref().cloned());
    let read = homeowner_texting_number(db, (number, pages.launch), Timestamp::now()).await;
    let shown = read.unwrap_or_else(|_| {
        tracing::warn!("homeowner texting read failed; the home pages show no texting number");
        None
    });
    shown.map(|number| shown_number(&number))
}

/// WEB-017: a configured `+1` and ten-digit number as "(928) 555-0100"; any other form as given.
pub(crate) fn shown_number(number: &str) -> String {
    match number.strip_prefix("+1") {
        Some(d) if d.len() == 10 && d.is_ascii() => {
            format!("({}) {}-{}", &d[..3], &d[3..6], &d[6..])
        }
        _ => number.to_owned(),
    }
}

/// The home page with its banner, numbers, texting number (`texting`, shown with its consent line,
/// WEB-017) and request-box token `csrf` decided, its market names read from
/// `markets.yaml`; no database. `pub(crate)` for the crate's copy checks.
///
/// # Errors
///
/// The template's error, or `askama::Error::Custom` when the market values are missing.
pub(crate) fn home_page(
    pages: &SitePages,
    banner_shown: bool,
    numbers: Option<Shown>,
    (texting, csrf): (Option<String>, String),
) -> Result<String, askama::Error> {
    let market = home_market().map_err(|e| askama::Error::Custom(Box::new(e)))?;
    HomePage {
        banner_shown,
        numbers,
        who: pages.who.clone(),
        fees: Fees::from_tiers(),
        market,
        csrf,
        words_max: WORDS_MAX_CHARS,
        texting,
    }
    .render()
}
