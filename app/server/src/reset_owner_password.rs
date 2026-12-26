//! `server reset-owner-password`: a new owner password from the server when the old one is forgotten
//! (SEC-005, SEC-007, SEC-043, D-7687).
//!
//! Three lines on standard input, none echoed on a terminal: the new password, the same again, then an
//! authenticator code or a paper recovery code, last so that it is still fresh. It runs over the
//! migration role's URL. Errors name no value.

use std::io;

use laftly_portals::api::{
    OwnerAuthError, PasswordProblem, ResetCode, password_problem, reset_owner_password,
};
use secrecy::ExposeSecret;
use sqlx::Connection;

use crate::{WAITING, read_line};

const STOPPED: &str = "stopped; nothing was changed";
const UNSURE: &str = "the password may not be changed; try to sign in with the new one, and run \
                      this again if that fails";

/// Reads the three lines, checks what needs no database, then resets. SIGINT or SIGTERM ends it.
pub(crate) async fn run(
    settings: &laftly_core::api::Settings,
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let notice = b"This sets a new owner password. You will be signed out everywhere.\n";
    io::Write::write_all(&mut io::stderr(), notice)?;
    let new = typed("New owner password (not shown): ")?;
    if new != typed("New owner password again (not shown): ")? {
        return refused("the two new passwords don't match");
    }
    if let Some(problem) = password_problem(&new) {
        return refused(weak(problem));
    }
    let code = typed("Authenticator code or paper recovery code (not shown): ")?;
    let Some(code) = ResetCode::read(&code) else {
        return refused("that is neither a 6-digit authenticator code nor a recovery code");
    };
    let stopped = laftly_server::shutdown_signal()?;
    tokio::select! {
        biased;
        done = reset(settings, pairs, (&new, &code)) => done,
        () = stopped => Err(io::Error::other(UNSURE)),
    }
}

/// One line without its end; an input that ended is an error, never an empty line.
fn typed(prompt: &str) -> io::Result<String> {
    let line = read_line(prompt, STOPPED)?;
    if line.is_empty() {
        return Err(io::Error::other("input ended early; nothing was changed"));
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

fn refused(why: &str) -> io::Result<()> {
    Err(io::Error::other(format!("{why}; nothing was changed")))
}

fn weak(problem: PasswordProblem) -> &'static str {
    match problem {
        PasswordProblem::TooShort => "the new password is too short, use at least 15 characters",
        PasswordProblem::Breached => "that password is on a list of leaked passwords",
    }
}

/// Resets over the migration role's URL. Only an authenticator code needs the vault keys, so only it
/// reads them.
async fn reset(
    settings: &laftly_core::api::Settings,
    pairs: Vec<(String, String)>,
    (new, code): (&str, &ResetCode),
) -> io::Result<()> {
    let vault = match code {
        ResetCode::Paper(_) => None,
        ResetCode::Authenticator(_) => {
            laftly_server::business_portal::vault_from_settings(settings, pairs).map_err(|why| {
                io::Error::other(format!(
                    "the vault keys can't be used ({why}); use a paper recovery code; nothing was \
                     changed"
                ))
            })?
        }
    };
    let url = settings
        .migration_database_url()
        .map_err(io::Error::other)?;
    let mut db = sqlx::PgConnection::connect(url.expose_secret())
        .await
        .map_err(|_| io::Error::other("the migration database is unreachable"))?;
    let now = jiff::Timestamp::now();
    let waiting = match reset_owner_password(&mut db, (new, code), vault.as_ref(), now).await {
        Ok(waiting) => waiting,
        Err(error) => return failed(error),
    };
    let mut out = "Owner password reset. You were signed out everywhere.\n".to_owned();
    out.push_str(match code {
        ResetCode::Paper(_) => "That recovery code is used up.\n",
        ResetCode::Authenticator(_) => {
            "Wait for your authenticator's next code before you sign in.\n"
        }
    });
    if waiting {
        out.push_str(WAITING);
    }
    // The password is stored: a failed last line is no failure.
    let _ = io::Write::write_all(&mut io::stdout(), out.as_bytes());
    Ok(())
}

fn failed(error: OwnerAuthError) -> io::Result<()> {
    refused(match error {
        OwnerAuthError::Refused => "the code is wrong or already used",
        OwnerAuthError::Vault => {
            "checking an authenticator code needs VAULT_KEY and VAULT_INDEX_KEY; use a paper \
             recovery code"
        }
        OwnerAuthError::TooFewMethods => {
            "a paper recovery code works only with two sign-in methods; use an authenticator code"
        }
        OwnerAuthError::NotOwner => "there is no owner yet, run bootstrap-owner first",
        OwnerAuthError::WeakPassword(problem) => weak(problem),
        OwnerAuthError::Unsure => return Err(io::Error::other(UNSURE)),
        other => return Err(io::Error::other(other)),
    })
}
