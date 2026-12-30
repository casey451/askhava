//! Presents trade choices and reads the homeowner's selection.
//! Requirements: CARD-001, INT-012, INT-014, INT-015, INT-032.

use super::*;

/// The "Which fits best?" options (INT-014): with no job type of `trade` named,
/// its job types (or `<trade>_other` when the rules know none) and then the other trades'
/// candidates, asked only with two or more; with candidates across trades, all of them;
/// otherwise no question.
pub(super) fn which_fits(
    trade: &str,
    named: bool,
    jobs: &[(String, String)],
) -> Option<Vec<String>> {
    let others = jobs
        .iter()
        .filter(|(t, _)| t != trade)
        .map(|(_, j)| j.clone());
    if !named {
        let mut own: Vec<String> = job_types_of(trade).into_iter().map(str::to_owned).collect();
        if own.is_empty() {
            own.push(format!("{trade}_other"));
        }
        own.extend(others);
        (own.len() > 1).then_some(own)
    } else if jobs.iter().any(|(t, _)| t != trade) {
        Some(jobs.iter().map(|(_, j)| j.clone()).collect())
    } else {
        None
    }
}

/// What intake does after a reply to "Which fits best?" (INT-014, INT-015).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FitStep {
    /// The homeowner chose this job type: the candidates are that job type alone, under its trade.
    Chosen(Candidates),
    /// Ask once more, with the same numbered options in the same order.
    AskAgain(Vec<String>),
    /// "Not sure", a second unusable reply or no question: every candidate stays, so only a
    /// license covering all of them gets the card (CARD-001).
    KeepAll(Candidates),
}

impl Candidates {
    /// Reads the `asked`-th (1 or 2) reply to "Which fits best?" (INT-012, INT-014, INT-015): a
    /// lone option number or the whole words of exactly one option chooses it; otherwise the
    /// question is asked once more, then every candidate stays.
    #[must_use]
    pub fn fit_step(&self, words: &str, asked: u8) -> FitStep {
        let Some(options) = &self.which_fits else {
            return FitStep::KeepAll(self.clone());
        };
        let folded = fold(words);
        if let Some(job) = fit_choice(options, &folded) {
            return self
                .chosen(job)
                .map_or_else(|| FitStep::KeepAll(self.clone()), FitStep::Chosen);
        }
        if asked < 2 && !not_sure(&folded) {
            FitStep::AskAgain(options.clone())
        } else {
            FitStep::KeepAll(self.clone())
        }
    }

    /// The candidates once the homeowner chose `job`: that job type alone, under the trade it
    /// belongs to, so its licenses get the card (CARD-001). The trade is the one that offered
    /// the label, else the keyword rule's, else the `<trade>_other` prefix. `None` (every candidate
    /// stays) if none names it or two trades offered the same label ("leak repair" of a roof and of
    /// a sink), so a choice never carries an empty or a guessed trade.
    pub(super) fn chosen(&self, job: &str) -> Option<Candidates> {
        let trade = match self.offering(job).as_slice() {
            [one] => *one,
            [] => rules()
                .find(|r| r.job_type == Some(job))
                .map(|r| r.trade)
                .or_else(|| job.strip_suffix("_other"))?,
            _ => return None,
        };
        Some(Candidates {
            job_types: vec![(trade.to_owned(), job.to_owned())],
            which_fits: None,
        })
    }

    /// The trades whose options held `job`: each candidate of that name, and a trade with no job
    /// type named (`<trade>_other`), which offers its whole list.
    pub(super) fn offering(&self, job: &str) -> Vec<&str> {
        let mut trades = Vec::new();
        for (t, j) in &self.job_types {
            let whole_list = j.strip_suffix("_other") == Some(t.as_str());
            if j == job || (whole_list && job_types_of(t).contains(&job)) {
                push_new(&mut trades, t.as_str());
            }
        }
        trades
    }
}

/// The one option a folded reply names (INT-012): by a lone number, or by the whole words
/// of exactly one option; a number and words naming a different option make the reply unusable.
fn fit_choice<'a>(options: &'a [String], folded: &str) -> Option<&'a String> {
    let by_words = options_named(options, folded);
    match lone_number(folded, options) {
        Some(job) if by_words.iter().all(|w| *w == job) => Some(job),
        Some(_) => None,
        None => match by_words.as_slice() {
            [one] => Some(one),
            _ => None,
        },
    }
}

/// The options a folded reply names by whole words: the option's own phrase, a keyword of it, or
/// for `<trade>_other` a phrase of that trade that names no job type of it.
fn options_named<'a>(options: &'a [String], folded: &str) -> Vec<&'a String> {
    let padded = format!(" {folded} ");
    let kw = keyword_reading(folded);
    let named = |option: &&String| match option.strip_suffix("_other") {
        Some(t) => kw.trades.contains(&t) && !kw.named_jobs().any(|(had, _)| *had == t),
        None => {
            first_at(&padded, &[fold(option).as_str()]).is_some()
                || kw.named_jobs().any(|(_, j)| j == option)
        }
    };
    options.iter().filter(named).collect()
}

/// Adds a (trade, job type) pair unless it is already there.
pub(super) fn add_once(jobs: &mut Vec<(String, String)>, trade: &str, job: &str) {
    let pair = (trade.to_owned(), job.to_owned());
    if !jobs.contains(&pair) {
        jobs.push(pair);
    }
}

/// Only tests call this: `order_dispatch` reads the two trades with [`keyword_reading`] itself.
/// The first two trades a first message names, first-named first (INT-032): the job starts for
/// the first, and the "That's 2 jobs" reply offers ALSO for the second.
#[must_use]
pub fn two_trades(words: &str) -> Option<(&'static str, &'static str)> {
    match keyword_reading(words).trades.as_slice() {
        [first, second, ..] => Some((first, second)),
        _ => None,
    }
}

/// Whether a reply is ALSO or TAMBIÉN alone, which starts the second job (INT-032).
#[must_use]
pub fn starts_second(words: &str) -> bool {
    matches!(fold(words).as_str(), "also" | "tambien")
}
