//! Owner money view, expense entry and monthly CSV (FEE-046, FEE-028; T434, D-410, D-444, D-492,
//! D-3445, D-3744, D-3890).
//! [`money_view_page`] renders `templates/money_view.html` from T210's
//! `payments::api::owner_money_view` only: the ledger lines (T067's `MoneyView`) beside the four
//! lines collected, set aside (sales tax), expenses and left, and the month's expenses. It computes
//! no figure itself; it only words cents as dollars. [`post_expense`] parses the entry form once
//! ([`parse_expense`]) and stores it with `payments::api::add_owner_expense`, which never writes a ledger
//! row (FEE-028); a bad field re-renders the page with that field's error and the values kept.
//! The route (T305) supplies the set-aside rate, CSRF token and authenticated owner.

use askama::Template;
use askhava_core::api::arizona;
use askhava_payments::api::{
    ExpenseError, Month, NewExpense, OwnerMoneyView, add_owner_expense, money_view_csv,
    owner_money_view,
};
use jiff::Timestamp;
use jiff::civil::Date;
use serde::Deserialize;
use sqlx::PgPool;

use crate::owner_portal::OwnerToolError;

/// The money view page's path (FEE-046); `server` serves it (T305).
pub const OWNER_MONEY_ROUTE: &str = "/owner/money";
/// The monthly CSV download's path (FEE-046), the month as a query value.
pub const OWNER_MONEY_CSV_ROUTE: &str = "/owner/money/csv";
/// The expense entry `POST`'s path (FEE-046).
pub const OWNER_EXPENSE_ROUTE: &str = "/owner/money/expense";

/// The `?month=YYYY-MM` query of the page and the CSV (FEE-046, D-3890).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MonthQuery {
    /// The month asked for; the current Arizona month when absent.
    pub month: Option<String>,
}

/// The expense entry form (FEE-046). `server` checks CSRF.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ExpenseForm {
    /// The displayed month, used only to redisplay an invalid entry.
    pub viewed_month: Option<String>,
    /// A11Y-031: one ID per rendered form, retained on validation errors.
    pub submission_id: String,
    /// The date spent, `YYYY-MM-DD`.
    pub spent_on: String,
    /// Who was paid.
    pub vendor: String,
    /// The amount in dollars, such as `12.50`, `$1,200` or `40`.
    pub amount: String,
    /// The expense's category, such as `Software`.
    pub category: String,
    /// An optional note.
    #[serde(default)]
    pub note: String,
}

/// What the expense `POST` did (FEE-046).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpenseAnswer {
    /// Stored; redirect to this path (the page of the expense's month).
    Added(String),
    /// Nothing stored: the page again, with the field's error and the values kept.
    Refused(String),
}

#[derive(Template)]
#[template(path = "money_view.html")]
struct MoneyPage<'a> {
    month: String,
    month_value: String,
    view: &'a OwnerMoneyView,
    csrf: &'a str,
    entered: &'a ExpenseForm,
    problem: Option<(&'static str, &'static str)>,
}

impl MoneyPage<'_> {
    /// Formats one signed amount supplied by the money view.
    fn dollars(&self, cents: &i64) -> String {
        signed_dollars(*cents)
    }

    fn error_for(&self, field: &str) -> Option<&'static str> {
        self.problem
            .filter(|(f, _)| *f == field)
            .map(|(_, why)| why)
    }
}

fn db<E>(_: E) -> OwnerToolError {
    OwnerToolError::Database
}

/// FEE-046, JOB-007: the first day of the month `raw` names (`YYYY-MM`), or of `now`'s Arizona
/// month when `raw` is absent or blank; `None` for anything else.
#[must_use]
pub fn month_start(raw: Option<&str>, now: Timestamp) -> Option<Date> {
    match raw.map(str::trim).filter(|r| !r.is_empty()) {
        None => Some(now.to_zoned(arizona()).date().first_of_month()),
        Some(r) => Date::strptime("%Y-%m-%d", format!("{r}-01")).ok(),
    }
}

/// FEE-046: dollars with one optional `$`, thousands groups and up to two decimal digits.
fn cents(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    let amount = trimmed.strip_prefix('$').unwrap_or(trimmed);
    let (whole, part) = amount.split_once('.').unwrap_or((amount, ""));
    let dollars = whole_dollars(whole)?;
    let fraction = match part.as_bytes() {
        [] => 0,
        [d] if d.is_ascii_digit() => i64::from(*d - b'0') * 10,
        [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => part.parse::<i64>().ok()?,
        _ => return None,
    };
    let base = dollars.checked_mul(100)?;
    base.checked_add(fraction)
}

/// FEE-046 (R1): the form parsed once into a checked [`NewExpense`].
///
/// # Errors
///
/// The [`ExpenseError`] of the first field that does not fit.
pub fn parse_expense(form: &ExpenseForm) -> Result<NewExpense, ExpenseError> {
    let date = Date::strptime("%Y-%m-%d", form.spent_on.trim()).map_err(|_| ExpenseError::Date)?;
    let amount = cents(&form.amount).ok_or(ExpenseError::Amount)?;
    NewExpense::new(date, &form.vendor, amount, &form.category, &form.note)
}

/// The field an error belongs to and the line shown beside it (FEE-046).
fn problem(e: ExpenseError) -> (&'static str, &'static str) {
    match e {
        ExpenseError::Date => (
            "spent_on",
            "Enter a date between 2000 and today, like 2026-11-04.",
        ),
        ExpenseError::Vendor => ("vendor", "Enter who you paid, up to 120 characters."),
        ExpenseError::Amount => (
            "amount",
            "Enter an amount from $0.01 to $1,000,000, like 12.50.",
        ),
        ExpenseError::Category => ("category", "Enter a category, up to 60 characters."),
        ExpenseError::Note => ("note", "Shorten the note to 500 characters or fewer."),
        ExpenseError::Month | ExpenseError::Database => ("", ""),
    }
}

/// Renders the page of `first`'s month with the form `entered` and its `problem`.
async fn render(
    pool: &PgPool,
    (first, basis_points): (Date, u16),
    (csrf, entered): (&str, &ExpenseForm),
    problem: Option<(&'static str, &'static str)>,
) -> Result<String, OwnerToolError> {
    let month = Month::new(first.year(), first.month()).map_err(|_| OwnerToolError::Refused)?;
    let view = owner_money_view(pool, month, basis_points)
        .await
        .map_err(db)?;
    MoneyPage {
        month: first.strftime("%B %Y").to_string(),
        month_value: month.to_string(),
        view: &view,
        csrf,
        entered,
        problem,
    }
    .render()
    .map_err(db)
}

/// FEE-046: the money view page of the month starting on `first`, the set-aside at
/// `basis_points`, with an empty expense form carrying `csrf`.
///
/// # Errors
///
/// [`OwnerToolError::Refused`] for a month outside 2000 to 2999; [`OwnerToolError::Database`].
pub async fn money_view_page(
    pool: &PgPool,
    first: Date,
    basis_points: u16,
    csrf: &str,
) -> Result<String, OwnerToolError> {
    render(
        pool,
        (first, basis_points),
        (
            csrf,
            &ExpenseForm {
                submission_id: sqlx::types::Uuid::new_v4().to_string(),
                ..ExpenseForm::default()
            },
        ),
        None,
    )
    .await
}

/// FEE-046, FEE-028: stores the expense `form` names at `now` (never a ledger row) and answers
/// the redirect to its month's page, or the page again with the field's error.
///
/// # Errors
///
/// [`OwnerToolError::Refused`] for a missing, invalid or reused key with changed values.
/// [`OwnerToolError::Database`] when the store or a re-render fails.
pub async fn post_expense(
    pool: &PgPool,
    owner: sqlx::types::Uuid,
    form: &ExpenseForm,
    (basis_points, csrf): (u16, &str),
    now: Timestamp,
) -> Result<ExpenseAnswer, OwnerToolError> {
    let key =
        sqlx::types::Uuid::parse_str(&form.submission_id).map_err(|_| OwnerToolError::Refused)?;
    if key.is_nil() {
        return Err(OwnerToolError::Refused);
    }
    let added = match parse_expense(form) {
        Ok(expense) => add_owner_expense(pool, (owner, key), &expense, now).await,
        Err(e) => Err(e),
    };
    match added {
        Ok(None) => Err(OwnerToolError::Refused),
        Ok(Some(_)) => {
            let first = Date::strptime("%Y-%m-%d", form.spent_on.trim()).map_err(db)?;
            let month = first.strftime("%Y-%m");
            Ok(ExpenseAnswer::Added(format!(
                "{OWNER_MONEY_ROUTE}?month={month}"
            )))
        }
        Err(ExpenseError::Database | ExpenseError::Month) => Err(OwnerToolError::Database),
        Err(e) => {
            let first = month_start(form.viewed_month.as_deref(), now)
                .filter(|date| Month::new(date.year(), date.month()).is_ok())
                .unwrap_or_else(|| now.to_zoned(arizona()).date().first_of_month());
            let page = render(pool, (first, basis_points), (csrf, form), Some(problem(e))).await?;
            Ok(ExpenseAnswer::Refused(page))
        }
    }
}

/// FEE-046: the monthly CSV of the month starting on `first`, as `payments` makes it.
///
/// # Errors
///
/// [`OwnerToolError::Refused`] for a month outside 2000 to 2999; [`OwnerToolError::Database`].
pub async fn money_view_csv_file(
    pool: &PgPool,
    first: Date,
    basis_points: u16,
) -> Result<String, OwnerToolError> {
    let month = Month::new(first.year(), first.month()).map_err(|_| OwnerToolError::Refused)?;
    money_view_csv(pool, month, basis_points).await.map_err(db)
}

/// L-0398: ungrouped digits or one to three digits followed by groups of
/// exactly three. Validate each group before adding it to the amount.
fn whole_dollars(whole: &str) -> Option<i64> {
    let mut groups = whole.split(',').peekable();
    let first = groups.next()?;
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(first) || (first.len() > 3 && groups.peek().is_some()) {
        return None;
    }
    groups.try_fold(first.parse::<i64>().ok()?, |amount, group| {
        if group.len() != 3 || !digits(group) {
            return None;
        }
        amount.checked_mul(1000)?.checked_add(group.parse().ok()?)
    })
}

/// FEE-046: the magnitude of the minimum signed balance fits only in unsigned cents.
fn signed_dollars(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let magnitude = cents.unsigned_abs();
    format!("{sign}${}.{:02}", magnitude / 100, magnitude % 100)
}

#[cfg(test)]
mod tests {
    //! The form's parsing and balance display (FEE-046).

    use super::*;

    #[test]
    fn dollar_amounts_cover_the_signed_range() {
        assert_eq!(signed_dollars(0), "$0.00");
        assert_eq!(signed_dollars(-1), "-$0.01");
        assert_eq!(signed_dollars(i64::MIN), "-$92233720368547758.08");
        assert_eq!(signed_dollars(i64::MAX), "$92233720368547758.07");
    }

    #[test]
    fn amounts_parse_to_cents_and_bad_ones_do_not() {
        assert_eq!(cents("12.5"), Some(1250));
        assert_eq!(cents("$1,200"), Some(120_000));
        assert_eq!(cents(" 0.07 "), Some(7));
        for bad in ["", "abc", "1.234", "-5", ".5", "1.2.3"] {
            assert_eq!(cents(bad), None, "{bad}");
        }
    }

    #[test]
    fn expense_grouping_preserves_exact_cents() {
        for (amount, expected) in [
            ("$1,000,000.00", 100_000_000),
            (" 12,345.6 ", 1_234_560),
            ("123,456.07", 12_345_607),
            ("123456.07", 12_345_607),
            ("92,233,720,368,547,758.07", i64::MAX),
        ] {
            assert_eq!(cents(amount), Some(expected), "{amount}");
        }
        for bad in [
            ",125",
            "1,2",
            "1,23,456",
            "1234,567",
            "1,0000",
            "12,",
            "1,,000",
            "$$3",
            "$ 5",
            "+5",
            "1,+23",
            "1.2,3",
            "1.,2",
            "1.2,",
            "1.+2",
            "92,233,720,368,547,758.08",
            "9,223,372,036,854,775,808",
        ] {
            assert_eq!(cents(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_month_is_a_query_value_or_this_arizona_month() {
        let now: Timestamp = "2026-12-01T05:00:00Z".parse().expect("now");
        let nov = Date::new(2026, 11, 1).expect("date");
        assert_eq!(month_start(None, now), Some(nov));
        assert_eq!(month_start(Some("2026-11"), now), Some(nov));
        assert_eq!(month_start(Some("2026-13"), now), None);
    }
}
