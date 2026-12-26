//! The `web` process: the `server` binary (`docs/architecture.md` section 2; SEC-029).
//!
//! Installs the TLS provider, refuses to start on bad settings (SEC-002),
//! starts the JSON log, builds the router over the app pool (with the test-control routes only in a
//! `test-control` build, SEC-035; its clock, taken once, times the router's business pages and
//! webhooks, D-5836) (each request queues its request-log
//! line, OPS-011; Twilio's inbound-text and status webhooks once `LAFTLY_PUBLIC_BASE_URL` is
//! set, SEC-016, T241; the page pick's code keys once the vault keys are set, D-1516; Stripe's
//! webhook and the release once `LAFTLY_STRIPE_WEBHOOK_SECRET` is set, T254; every request under
//! the `LAFTLY_REQUEST_TIMEOUT_SECS` limit, D-1870; the business sign-in pages, which refuse to
//! start without the new-device code settings in test and live, T280) and serves it, with
//! the socket peer as connect info (SEC-040), on `0.0.0.0:$PORT` (the host sets `PORT`) until SIGINT or SIGTERM, then
//! finishes the requests in flight and exits 0; it exits non-zero once its database round trip
//! has failed for `LAFTLY_LIVENESS_LIMIT_SECS` (`liveness`, OPS-049, T106). `server migrate` instead
//! applies the pending migrations as the migration role and exits: the
//! release step of the `migrate` service (D-092, SEC-052). `server bootstrap-owner` creates the
//! one owner once, as the migration role, from the token in `LAFTLY_OWNER_BOOTSTRAP_TOKEN` and
//! a password read from standard input, and prints the first authenticator's secret and the
//! recovery codes once to the operator's own terminal (SEC-044, SEC-007, D-1918).
//! `server new-recovery-codes` replaces the paper codes there too (D-7686), and
//! `server reset-owner-password` a forgotten password (D-7687). `server replay`
//! restores an operator's decrypted export into the fresh database and replays from the vendors'
//! records (`laftly_server::replay_drill`; OPS-013, OPS-018, OPS-019, T206). `server rotate-keys`
//! runs the vault key rotation batches to 0 and `server retire-index-version <version>` retires an
//! index key version (`laftly_server::rotate_keys`; PRIV-024, T830).

mod reset_owner_password;

use std::future::IntoFuture;
use std::io;
use std::net::Ipv4Addr;
use std::sync::Arc;

use laftly_core::api::{Clock, TestControl};
use laftly_server::business_leave_routes::card_detach;
use laftly_server::help_forms::help_mail;
use laftly_server::liveness::watched_start;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> io::Result<()> {
    check_command(&std::env::args().skip(1).collect::<Vec<_>>())?;
    laftly_server::install_crypto_provider()?;
    let (settings, _log_guard) = laftly_server::start_up()?;
    let pairs = laftly_server::env_pairs()?;
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        return run_migrations(&settings).await;
    }
    if std::env::args().nth(1).as_deref() == Some("bootstrap-owner") {
        return bootstrap_owner(&settings, pairs).await;
    }
    if let Some(done) = run_command(&settings, &pairs).await {
        return done;
    }
    // The security-event cap and the SEC-040 client address, once per process (T319, D-3134).
    let client_ip =
        laftly_core::api::ClientIpPolicy::from_pairs(pairs.clone()).map_err(io::Error::other)?;
    laftly_portals::api::configure_security_events(
        settings.security_events_per_minute(),
        client_ip,
    );
    let port = port_from_env()?;
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    let pool = laftly_core::api::app_pool(&settings).map_err(io::Error::other)?;
    // Nothing is served under a key set missing a held index version (D-4418, D-4473).
    let vault = laftly_server::business_portal::vault_from_settings(&settings, pairs.clone())?;
    let alive = liveness_limit(&pairs)?;
    let ready = ready_database(&settings, pool.clone(), vault.as_ref(), &pairs);
    watched_start(&pool, alive, ready).await?;
    let control = TestControl::from_settings(&settings, pairs.clone()).map_err(io::Error::other)?;
    let clock = control.clock();
    let hooks = served_hooks(&settings, &pool, &clock, &pairs)?;
    let limit = laftly_server::request_timeout::RequestTimeout::from_settings(&settings);
    let statics = laftly_server::static_files::StaticRoot::from_settings(&settings);
    let hook_parts = (hooks, limit, statics).into();
    let parts = business_parts(&settings, &pool, vault, hook_parts, &pairs)?;
    let ai = shared_ai(&settings, &pool, parts, &pairs);
    let (parts, ai) = watched_start(&pool, alive, ai).await?;
    let watch = laftly_server::liveness::watch_web(pool.clone(), alive);
    let app = laftly_server::build_router_with_clock(
        pool.clone(),
        control.router_for(pool),
        parts,
        clock,
    );
    let app = ai
        .into_iter()
        .fold(app, |app, ai| app.layer(axum::Extension(ai)));
    serve_until_stop(listener, app, watch).await
}

/// Runs the later commands (all but `migrate` and `bootstrap-owner`) and gives the result; `None`
/// when none is named, so the web service starts.
async fn run_command(
    settings: &laftly_core::api::Settings,
    pairs: &[(String, String)],
) -> Option<io::Result<()>> {
    let pairs = pairs.to_vec();
    Some(match std::env::args().nth(1).as_deref() {
        Some("new-recovery-codes") => new_recovery_codes(settings).await,
        Some("reset-owner-password") => reset_owner_password::run(settings, pairs).await,
        Some("replay") => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            laftly_server::replay_drill(settings, pairs, &args).await
        }
        Some("rotate-keys" | "retire-index-version") => rotate_keys(settings, pairs).await,
        _ => return None,
    })
}

/// Refuses, before anything starts, a command this binary does not have or one with words it does not
/// take, so a mistyped `migrate` never serves and `migrate --dry-run` never migrates (OPS-013,
/// Hermes L-1487). The message holds none of the words given. No word at all serves.
fn check_command(args: &[String]) -> io::Result<()> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        []
        | [
            "migrate"
            | "bootstrap-owner"
            | "new-recovery-codes"
            | "reset-owner-password"
            | "rotate-keys",
        ]
        | ["retire-index-version", _]
        | ["replay", ..] => Ok(()),
        _ => Err(io::Error::other(
            "usage: server [migrate | bootstrap-owner | new-recovery-codes | \
             reset-owner-password | replay <options> | rotate-keys | retire-index-version <version>]",
        )),
    }
}

/// The start-up steps that need the database before anything else is built: the index key check
/// (D-4418), the update footer beside it, and the stored catalog (LIC-001).
async fn ready_database(
    settings: &laftly_core::api::Settings,
    pool: sqlx::PgPool,
    vault: Option<&laftly_privacy::api::Vault>,
    pairs: &[(String, String)],
) -> io::Result<()> {
    laftly_server::check_index_keys(&pool, vault).await?;
    laftly_server::set_update_footer_from(settings, pairs.to_vec())?;
    laftly_server::catalog_start::store_catalog(&pool).await?;
    Ok(())
}

/// Serves `app` until SIGINT/SIGTERM or the liveness watch fails.
async fn serve_until_stop(
    listener: TcpListener,
    app: axum::Router,
    watch: impl std::future::Future<Output = io::Error>,
) -> io::Result<()> {
    let serve = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(laftly_server::shutdown_signal()?);
    tokio::select! {
        served = serve.into_future() => served,
        failed = watch => Err(failed),
    }
}

/// The one AI client of this process, built once and shared by the routes (T299, D-2065), and
/// `parts` with it given to the web chat's keys (T1000, AI-029).
async fn shared_ai(
    settings: &laftly_core::api::Settings,
    pool: &sqlx::PgPool,
    parts: laftly_server::RouterParts,
    pairs: &[(String, String)],
) -> io::Result<(
    laftly_server::RouterParts,
    Option<laftly_intake::api::SharedAi>,
)> {
    let ai = laftly_server::ai_client::ai_from_settings(settings, pool, pairs).await?;
    Ok((parts.with_chat_ai(ai.clone()), ai))
}

/// The webhooks, voice hooks, pick code keys and Stripe hooks, the webhooks and Stripe hooks on
/// `clock`, `control.clock()` taken once: the test-control clock in a `test-control` build, the
/// system clock in the release build, so inbound texts, calls, picks and releases there keep
/// business time with the worker (SEC-035, D-5836).
fn served_hooks(
    settings: &laftly_core::api::Settings,
    pool: &sqlx::PgPool,
    clock: &Arc<dyn Clock>,
    pairs: &[(String, String)],
) -> io::Result<laftly_server::Hooks> {
    use laftly_server::{pick_code_keys, release_sink, voice_hooks, webhooks_with_clock};
    let webhooks = webhooks_with_clock(settings, pool.clone(), pairs.to_vec(), Arc::clone(clock))?;
    let voice = voice_hooks(settings, webhooks.as_ref(), pairs.to_vec())?;
    let pick_keys = pick_code_keys(settings, pairs.to_vec())?;
    let stripe = release_sink::stripe_webhook_with_clock(
        settings,
        pool.clone(),
        pairs.to_vec(),
        Arc::clone(clock),
    )?;
    Ok((webhooks, voice, pick_keys, stripe))
}

/// `server rotate-keys` or `server retire-index-version <version>` over one app-role connection,
/// before anything binds or serves; counts go to standard output (PRIV-024, T830, D-5412).
async fn rotate_keys(
    settings: &laftly_core::api::Settings,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pool = laftly_core::api::app_pool(settings).map_err(io::Error::other)?;
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| io::Error::other("the database could not be reached"))?;
    let mut out = io::stdout();
    laftly_server::rotate_keys::run(settings, pairs, &mut conn, &args, &mut out).await
}

/// The liveness limit (OPS-049) and the `/healthz` thresholds (OPS-007), read once at start
/// (T106); a bad value stops start-up, naming its key.
fn liveness_limit(
    pairs: &[(String, String)],
) -> io::Result<laftly_server::liveness::LivenessLimit> {
    use laftly_server::healthz::{HealthLimits, configure};
    configure(HealthLimits::from_pairs(pairs.to_vec())?);
    laftly_server::liveness::LivenessLimit::from_pairs(pairs.to_vec())
}

/// `parts` with the served business sign-in, sign-up, portal `vault` (built and checked at start,
/// D-4418) and Confirm settings from `settings` and the process environment (T280, T302, T300,
/// T261), the step-up page's Verify part (T364), the quote page's update keys (T729), the homeowner sign-in's Verify part (T307), the web chat's code-step keys (T489) and the
/// site pages' settings (T102) with the business number for the business page's WEB-024 line
/// (T769, D-4931) and the homeowner number with the Gate C launch date for the home pages' texting
/// number (T725, WEB-017, D-4709) and the owner reports' settings (T305, D-5775) and the Get help answer email's key (T309) and the main number its callers' greeting needs (T688, CALL-020), with [`with_report_and_detach`]'s two parts; each errors as its own builder does, naming a key, never a value.
fn business_parts(
    settings: &laftly_core::api::Settings,
    pool: &sqlx::PgPool,
    vault: Option<laftly_privacy::api::Vault>,
    parts: laftly_server::RouterParts,
    pairs: &[(String, String)],
) -> io::Result<laftly_server::RouterParts> {
    let signin = laftly_server::business_signin::ServedSignIn::from_settings(
        settings,
        pool.clone(),
        pairs.to_vec(),
    )?;
    let signup =
        laftly_server::business_signup::ServedSignUp::from_settings(pool.clone(), pairs.to_vec())?;
    let step_up = laftly_server::business_step_up::step_up_codes(settings, pairs.to_vec())?;
    let address = laftly_server::address_changes::address_parts(settings, pairs.to_vec())?;
    let confirm = laftly_server::confirm_settings(settings, pairs.to_vec())?;
    let chat = laftly_server::chat_codes::chat_keys(settings, pairs.to_vec())?;
    let homeowner = laftly_server::homeowner_portal::homeowner_verify(settings, pairs.to_vec())?;
    let photos = laftly_server::homeowner_portal::photo_parts(settings, pairs.to_vec())?;
    let data_link = laftly_server::data_link_postal(settings, pairs.to_vec())?;
    let codes = || laftly_server::action_links::confirm_link_codes(settings, pairs.to_vec());
    let number = laftly_server::business_number(settings.business_number())?;
    let texting = laftly_server::homeowner_number(settings, pairs)?;
    let chat = laftly_server::chat_codes::with_live_texting(
        chat,
        (texting.clone(), settings.launch_date()),
    );
    let pages = laftly_site::api::SitePages::from_settings(settings)
        .with_homeowner_texting(texting, settings.launch_date());
    let quote_keys = laftly_server::quote_page_keys(settings, pairs.to_vec())?;
    let reports = laftly_server::owner_reports::ReportSettings::from_settings(settings)
        .map_err(io::Error::other)?;
    let review_days = signup_review_days(pairs)?;
    Ok(with_report_and_detach(settings, parts, pairs)?
        .with_sign_in(signin)
        .with_sign_up(signup)
        .with_step_up(step_up)
        .with_address_changes(address)
        .with_homeowner_verify(homeowner)
        .with_photos(photos)
        .with_data_link_postal(data_link)
        .with_help_mail(help_mail(settings, pairs.to_vec())?)
        .with_vault(vault)
        .with_business_number(number.clone())
        .with_confirm_part(confirm)
        .with_confirm_link_codes(codes()?)
        .with_confirm_codes(codes()?)
        .with_quote_page_keys(quote_keys)
        .with_chat_codes(chat)
        .with_site_pages(pages.with_business_number(number))
        .with_environment(settings.environment())
        .with_report_settings(reports)
        .with_owner_flag_limits(settings.owner_flag_limits())
        .with_review_target_days(review_days)
        .with_main_number(settings.main_number().map(str::to_owned)))
}

/// BIZ-027: the checked review target from `pairs`, naming the key on a bad value.
fn signup_review_days(pairs: &[(String, String)]) -> io::Result<u32> {
    Ok(
        laftly_businesses::api::SignupSettings::from_pairs(pairs.to_vec())
            .map_err(io::Error::other)?
            .review_target_days,
    )
}

/// `parts` with the owner health page's secret report (T304, OPS-008) and the leave button's
/// Stripe card detach (T734, BIZ-051, D-5930).
fn with_report_and_detach(
    settings: &laftly_core::api::Settings,
    parts: laftly_server::RouterParts,
    pairs: &[(String, String)],
) -> io::Result<laftly_server::RouterParts> {
    let report = laftly_server::owner_tools::SecretReport::from_settings(settings, pairs.to_vec());
    let detach = card_detach(settings, pairs.to_vec())?;
    Ok(parts.with_secret_report(report).with_card_detach(detach))
}

/// Applies every pending migration over `LAFTLY_MIGRATION_DATABASE_URL`, never the app
/// role's URL, so the app role owns nothing (D-092, SEC-052). Errors name no value.
async fn run_migrations(settings: &laftly_core::api::Settings) -> io::Result<()> {
    let url = settings
        .migration_database_url()
        .map_err(io::Error::other)?;
    laftly_core::api::migrate(url)
        .await
        .map_err(io::Error::other)
}

/// Creates the one owner (SEC-044, D-1918): the token from the host variable, the password as one
/// line on standard input (not echoed on a terminal), over the migration role's URL (the app role
/// cannot insert an owner). It needs the server's vault keys, which seal the authenticator secret
/// (L-0393). A second run fails once an owner is stored. The enrolment secrets go to standard output
/// once, for Casey's own terminal; errors name no value. SIGINT or SIGTERM ends it.
async fn bootstrap_owner(
    settings: &laftly_core::api::Settings,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let vault = laftly_server::business_portal::vault_from_settings(settings, pairs)?
        .ok_or_else(|| io::Error::other("this command needs VAULT_KEY and VAULT_INDEX_KEY"))?;
    let password = read_password()?;
    let stopped = laftly_server::shutdown_signal()?;
    tokio::select! {
        biased;
        created = create_owner(settings, &vault, &password) => created,
        () = stopped => Err(io::Error::other(STOPPED)),
    }
}

/// What a stopped `bootstrap-owner` says: it may have been stopped as the owner was being stored.
const STOPPED: &str = "stopped; run it again, and if it then says there is an owner, sign in with \
                       the secrets already shown";

/// Stores the owner only once the secrets are written out: the rows, their audit row included, are
/// committed after the write, so a run whose output failed leaves nothing and can be repeated
/// (SEC-044, L-1493).
async fn create_owner(
    settings: &laftly_core::api::Settings,
    vault: &laftly_privacy::api::Vault,
    password: &str,
) -> io::Result<()> {
    use laftly_portals::api::{BOOTSTRAP_TOKEN_VAR, bootstrap_owner};
    use secrecy::ExposeSecret;
    use sqlx::Connection;
    let token = std::env::var(BOOTSTRAP_TOKEN_VAR).ok();
    let url = settings
        .migration_database_url()
        .map_err(io::Error::other)?;
    let mut db = sqlx::PgConnection::connect(url.expose_secret())
        .await
        .map_err(|_| io::Error::other("the migration database is unreachable"))?;
    let password = password.trim_end_matches(['\r', '\n']);
    let now = jiff::Timestamp::now();
    let mut tx = db.begin().await.map_err(io::Error::other)?;
    let enrolment = bootstrap_owner(&mut tx, (token.as_deref(), vault), password, now)
        .await
        .map_err(io::Error::other)?;
    show_once(&enrolment).map_err(|_| {
        io::Error::other("the secrets could not be shown, so no owner was created; run it again")
    })?;
    tx.commit().await.map_err(|_| {
        io::Error::other(
            "the owner may not be stored: run it again, and if it then says there is an owner, \
             sign in with the secrets already shown",
        )
    })?;
    // The owner is stored: a failed last line is no failure.
    let _ = io::Write::write_all(&mut io::stdout(), b"Owner created.\n");
    Ok(())
}

/// Replaces the owner's paper recovery codes (SEC-007, D-7686): the owner's password as one line on
/// standard input, over the migration role's URL (the app role can insert no code, D-1917). Holding
/// that URL is the real guard; the password stops a mistake. The new codes go to standard output
/// once and are committed only after, so a run whose output failed leaves the old ones (L-1493).
/// SIGINT or SIGTERM ends it.
async fn new_recovery_codes(settings: &laftly_core::api::Settings) -> io::Result<()> {
    let warning = b"This makes 10 new recovery codes. Your old codes stop working.\n";
    io::Write::write_all(&mut io::stderr(), warning)?;
    let password = read_line(OWNER_PASSWORD, "stopped; no recovery code was changed")?;
    if password.is_empty() {
        return Err(io::Error::other("input ended early; nothing was changed"));
    }
    let stopped = laftly_server::shutdown_signal()?;
    tokio::select! {
        biased;
        replaced = replace_codes(settings, &password) => replaced,
        () = stopped => Err(io::Error::other(UNSURE)),
    }
}

/// What `new-recovery-codes` says when it cannot tell whether the new codes were stored.
const UNSURE: &str = "the new codes may not be stored; run it again and use only the last ones";

/// Checks the password and stores the new codes once they were shown.
async fn replace_codes(settings: &laftly_core::api::Settings, password: &str) -> io::Result<()> {
    use laftly_portals::api::{OwnerAuthError, owner_by_password, replace_recovery_codes};
    use secrecy::ExposeSecret;
    use sqlx::Connection;
    let url = settings
        .migration_database_url()
        .map_err(io::Error::other)?;
    let mut db = sqlx::PgConnection::connect(url.expose_secret())
        .await
        .map_err(|_| io::Error::other("the migration database is unreachable"))?;
    let now = jiff::Timestamp::now();
    let password = password.trim_end_matches(['\r', '\n']);
    let owner = owner_by_password(&mut db, password, now)
        .await
        .map_err(|error| match error {
            OwnerAuthError::Refused => {
                io::Error::other("the password is wrong; nothing was changed")
            }
            OwnerAuthError::NotOwner => {
                io::Error::other("there is no owner yet; run bootstrap-owner first")
            }
            other => io::Error::other(other),
        })?;
    let mut tx = db.begin().await.map_err(io::Error::other)?;
    let new = replace_recovery_codes(&mut tx, owner, now)
        .await
        .map_err(io::Error::other)?;
    show_codes(&new).map_err(|_| {
        io::Error::other("the codes could not be shown; nothing was changed, so run it again")
    })?;
    tx.commit().await.map_err(|_| io::Error::other(UNSURE))?;
    // The codes are stored: a failed last line is no failure.
    let done = b"Recovery codes replaced. You were signed out everywhere.\n";
    let _ = io::Write::write_all(&mut io::stdout(), done);
    Ok(())
}

/// The line of a command that found a method added with recovery codes still waiting (D-7680).
const WAITING: &str = "A sign-in method added with recovery codes is still waiting. \
                       If that wasn't you, remove it.\n";

/// Writes the new recovery codes, and what to know with them, to standard output and flushes it.
fn show_codes(new: &laftly_portals::api::NewRecoveryCodes) -> io::Result<()> {
    use secrecy::ExposeSecret;
    if output_is_discarded()? {
        return Err(io::Error::other("standard output is discarded"));
    }
    let mut out = "New recovery codes (write them on paper):\n".to_owned();
    for code in &new.codes {
        out.push_str(code.expose_secret());
        out.push('\n');
    }
    if new.too_few_methods {
        out.push_str("They will not work until you add a second sign-in method.\n");
    }
    if new.method_waiting {
        out.push_str(WAITING);
    }
    io::Write::write_all(&mut io::stdout(), out.as_bytes())?;
    io::Write::flush(&mut io::stdout())
}

/// Writes the authenticator secret and the recovery codes to standard output and flushes it.
fn show_once(enrolment: &laftly_portals::api::OwnerEnrolment) -> io::Result<()> {
    use secrecy::ExposeSecret;
    if output_is_discarded()? {
        return Err(io::Error::other("standard output is discarded"));
    }
    let mut out = format!(
        "Authenticator secret: {}\nRecovery codes (write them on paper):\n",
        enrolment.totp_secret.expose_secret()
    );
    for code in &enrolment.recovery_codes {
        out.push_str(code.expose_secret());
        out.push('\n');
    }
    out.push_str("Next: sign in and add a second sign-in method at ");
    out.push_str(laftly_portals::api::OWNER_SECURITY_ROUTE);
    out.push_str(". Until you do, your paper recovery codes will not work.\n");
    io::Write::write_all(&mut io::stdout(), out.as_bytes())?;
    io::Write::flush(&mut io::stdout())
}

/// Whether standard output is `/dev/null`, where every write succeeds and nothing is kept: Rust's
/// start-up opens a closed standard output (`>&-`) there too, so this covers both (L-1493).
fn output_is_discarded() -> io::Result<bool> {
    use std::os::{fd::AsFd, unix::fs::MetadataExt};
    let out = std::fs::File::from(io::stdout().as_fd().try_clone_to_owned()?).metadata()?;
    let null = std::fs::metadata("/dev/null")?;
    Ok((out.dev(), out.ino()) == (null.dev(), null.ino()))
}

/// The prompt for the owner password in use, or for the first one.
const OWNER_PASSWORD: &str = "Owner password (not shown): ";

/// The owner password for `bootstrap-owner`, read by [`read_line`].
fn read_password() -> io::Result<String> {
    read_line(OWNER_PASSWORD, "stopped; no owner was created")
}

/// Reads one line of standard input after `prompt`. On a terminal the typing is not echoed: `stty -echo` before
/// the read and `stty echo` after, with std alone (no new crate, D-1918); a pipe is read as is. Ctrl-C
/// and SIGTERM end the wait instead of the process, so the echo comes back then too (L-1495), and the
/// error is `stopped_words`.
fn read_line(prompt: &str, stopped_words: &'static str) -> io::Result<String> {
    use std::io::IsTerminal;
    if !io::stdin().is_terminal() {
        return one_line();
    }
    let stopped = laftly_server::shutdown_signal()?;
    io::Write::write_all(&mut io::stderr(), prompt.as_bytes())?;
    // Ctrl-C reaches `stty` too and can fail it after it did its work, so echo is always put back.
    let hidden = set_echo(false);
    let read = hidden.and_then(|()| typed_line(stopped, stopped_words));
    set_echo(true)?;
    io::Write::write_all(&mut io::stderr(), b"\n")?;
    read
}

/// One line of standard input, or the error once `stopped` ends first. The read can't be cut short, so
/// it has a thread of its own that ends with the process.
fn typed_line(
    stopped: impl Future<Output = ()> + Send + 'static,
    stopped_words: &'static str,
) -> io::Result<String> {
    let (line, typed) = std::sync::mpsc::channel();
    let stop = line.clone();
    std::thread::spawn(move || line.send(one_line()).is_ok());
    tokio::spawn(async move {
        stopped.await;
        stop.send(Err(io::Error::other(stopped_words))).is_ok()
    });
    typed.recv().map_err(io::Error::other)?
}

fn one_line() -> io::Result<String> {
    let mut line = String::new();
    io::stdin().read_line(&mut line).map(|_| line)
}

fn set_echo(on: bool) -> io::Result<()> {
    let status = std::process::Command::new("stty")
        .arg(if on { "echo" } else { "-echo" })
        .stdin(std::process::Stdio::inherit())
        .status()?;
    if status.success() {
        Ok(())
    } else if on {
        // Restore failed: typing may still be hidden, so the operator needs to put echo back.
        Err(io::Error::other(
            "could not turn terminal echo back on; restore the terminal if typing stays hidden",
        ))
    } else {
        Err(io::Error::other("could not turn terminal echo off"))
    }
}

/// Reads the listening port from `PORT`. The error never echoes the value.
fn port_from_env() -> io::Result<u16> {
    let raw = std::env::var("PORT").map_err(|_| io::Error::other("PORT is not set"))?;
    raw.parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "PORT is not a port number"))
}

#[cfg(test)]
mod l1496_echo {
    use super::{read_password, set_echo};
    use std::fs;
    use std::io::{IsTerminal, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    const CHILD: &str = "LAFTLY_L1496_ECHO";
    const FAKE: &str = "fake-owner-pass-phrase";
    const OFF: &str = "could not turn terminal echo off";
    const ON: &str =
        "could not turn terminal echo back on; restore the terminal if typing stays hidden";

    fn shim_dir(script: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("laftly-l1496-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("shim dir");
        let stty = dir.join("stty");
        fs::write(&stty, script).expect("shim");
        let mut perms = fs::metadata(&stty).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&stty, perms).expect("chmod");
        dir
    }

    fn child_output(dir: &Path, mode: &str, test: &str, stdin: Option<&str>) -> String {
        let exe = std::env::current_exe().expect("test binary");
        let mut cmd = Command::new(exe);
        cmd.env("PATH", dir)
            .env(CHILD, mode)
            .args(["--exact", test, "--ignored", "--nocapture"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if stdin.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd.spawn().expect("child");
        if let Some(line) = stdin {
            let mut pipe = child.stdin.take().expect("stdin");
            pipe.write_all(line.as_bytes()).expect("write");
        }
        let output = child.wait_with_output().expect("wait");
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        text
    }

    fn run_set_echo(on: bool, script: &str) -> String {
        let dir = shim_dir(script);
        let mode = if on { "on" } else { "off" };
        let text = child_output(&dir, mode, "l1496_echo::l1496_child_set_echo", None);
        let _ = fs::remove_dir_all(dir);
        text
    }

    fn error_line(output: &str) -> &str {
        output
            .lines()
            .find_map(|line| line.strip_prefix("L1496_ERR:"))
            .unwrap_or(output)
    }

    /// Spawned by the parent tests with a PATH whose `stty` fails or succeeds on demand.
    #[test]
    #[ignore = "child of the L-1496 parent tests"]
    fn l1496_child_set_echo() {
        let on = std::env::var(CHILD).expect("child env") == "on";
        match set_echo(on) {
            Ok(()) => println!("L1496_OK"),
            Err(err) => println!("L1496_ERR:{err}"),
        }
    }

    /// L-1496: a failed `stty -echo` and a failed `stty echo` name different operations, and the
    /// restore failure tells the operator the terminal may still be silent. Messages stay value-free.
    #[test]
    fn l1496_failed_stty_names_each_direction() {
        let fail = "#!/bin/sh\nexit 1\n";
        let off = run_set_echo(false, fail);
        let on = run_set_echo(true, fail);
        assert_eq!(error_line(&off), OFF, "{off}");
        assert_eq!(error_line(&on), ON, "{on}");
        assert_ne!(error_line(&off), error_line(&on));
        for text in [&off, &on] {
            assert!(!text.contains(FAKE), "{text}");
            assert!(!text.contains("Owner password"), "{text}");
        }
    }

    /// Control: `stty` that fails only on `echo` still reports the restore, not the disable.
    #[test]
    fn l1496_restore_failure_is_not_reported_as_disable() {
        let script = "#!/bin/sh\n[ \"$1\" = echo ] && exit 1\nexit 0\n";
        let on = run_set_echo(true, script);
        assert_eq!(error_line(&on), ON, "{on}");
        let off = run_set_echo(false, script);
        assert!(off.contains("L1496_OK"), "{off}");
    }

    /// A pipe is not a terminal: `read_password` still skips `stty` and reads the line as given.
    #[test]
    fn l1496_nonterminal_read_skips_stty() {
        assert!(!std::io::stdin().is_terminal(), "need a non-terminal stdin");
        let src = include_str!("main.rs");
        let start = src.find("fn read_password()").expect("read_password");
        let body = &src[start..src.find("fn set_echo").expect("set_echo")];
        assert!(body.contains("io::stdin().is_terminal()"));
        assert_eq!(body.matches("set_echo(").count(), 2);
        let dir = shim_dir("#!/bin/sh\nexit 1\n");
        let marker = dir.join("stty-ran");
        let script = format!("#!/bin/sh\n: > '{}'\nexit 1\n", marker.display());
        fs::write(dir.join("stty"), script).expect("rewrite shim");
        let text = child_output(
            &dir,
            "pipe",
            "l1496_echo::l1496_child_read_password",
            Some(&format!("{FAKE}\n")),
        );
        assert!(text.contains(&format!("L1496_PIPE:{FAKE}")), "{text}");
        assert!(!marker.exists(), "non-terminal read ran stty");
        let _ = fs::remove_dir_all(dir);
    }

    /// Child for the non-terminal password read: stdin is a pipe holding one fake line.
    #[test]
    #[ignore = "child of the L-1496 non-terminal test"]
    fn l1496_child_read_password() {
        if std::env::var(CHILD).ok().as_deref() != Some("pipe") {
            panic!("child env");
        }
        let password = read_password().expect("pipe read");
        println!("L1496_PIPE:{password}");
    }
}

#[cfg(test)]
mod command_tests {
    //! OPS-013, L-1487: only a command this binary has goes on; anything else serves nothing.

    use super::check_command;

    fn ok(words: &[&str]) -> bool {
        let args: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        check_command(&args).is_ok()
    }

    #[test]
    fn only_known_commands_go_on() {
        for words in [
            &[][..],
            &["migrate"],
            &["bootstrap-owner"],
            &["new-recovery-codes"],
            &["reset-owner-password"],
            &["rotate-keys"],
            &["retire-index-version", "1"],
            &["replay", "--any", "thing"],
        ] {
            assert!(ok(words), "{words:?}");
        }
        for words in [
            &["migrat"][..],
            &[""],
            &["serve"],
            &["migrate", "--dry-run"],
            &["bootstrap-owner", "now"],
            &["new-recovery-codes", "now"],
            &["reset-owner-password", "now"],
            &["rotate-keys", "1"],
            &["retire-index-version"],
        ] {
            assert!(!ok(words), "{words:?}");
        }
    }

    #[test]
    fn a_refusal_repeats_no_word_it_was_given() {
        let error = check_command(&["fake-secret".to_owned()]).expect_err("refused");
        assert!(!error.to_string().contains("fake-secret"));
        assert!(error.to_string().starts_with("usage: server"));
    }
}
