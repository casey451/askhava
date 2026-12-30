//! Renders job choices, checks the answers and selects the next sign-up screen.
//! Requirements: BIZ-049, BIZ-004, BIZ-007, BIZ-010, BIZ-030, A11Y-012, A11Y-030.

use askama::Template;
use laftly_businesses::api::ServiceArea;
use laftly_businesses::api::{
    Capability, CapabilityAnswers, JobTypeChoice, LargestJob, TradeOffer, kept_ticks, pre_ticked,
};
use std::collections::BTreeSet;

use super::{service_area_lines, words};

/// BIZ-049: the capability step's path; `?step=<slug>` picks one guided screen.
pub const CAPABILITY_ROUTE: &str = "/b/signup/capability";

/// The final form action after a complete review. It is never a screen slug.
pub const CAPABILITY_SAVE_STEP: &str = "save";

/// BIZ-049: one screen of the capability step. `All` is every question as checkboxes on
/// one page; the others are the guided sequence, one question per screen, in [`Self::GUIDED`]
/// order, ending with `Check`, which reads the answers back (BIZ-030).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityStep {
    /// Every question on one page.
    All,
    /// The job-type checklist.
    JobTypes,
    /// The towns served (BIZ-010).
    Towns,
    /// The largest job.
    Largest,
    /// Recurring work.
    Recurring,
    /// After-hours emergency jobs (BIZ-007).
    AfterHours,
    /// The answers read back before saving.
    Check,
}

impl CapabilityStep {
    /// The guided sequence, in order.
    pub const GUIDED: [Self; 6] = [
        Self::JobTypes,
        Self::Towns,
        Self::Largest,
        Self::Recurring,
        Self::AfterHours,
        Self::Check,
    ];

    /// The `step` value in the path.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::JobTypes => "jobs",
            Self::Towns => "towns",
            Self::Largest => "largest",
            Self::Recurring => "recurring",
            Self::AfterHours => "after-hours",
            Self::Check => "check",
        }
    }

    /// The step a `step` value names; unknown is `None`.
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        [Self::All]
            .into_iter()
            .chain(Self::GUIDED)
            .find(|s| s.slug() == slug)
    }

    /// The guided screen after this one; `None` after `Check` and for `All`.
    #[must_use]
    pub fn next(self) -> Option<Self> {
        let at = Self::GUIDED.iter().position(|s| *s == self)?;
        Self::GUIDED.get(at + 1).copied()
    }
}

/// BIZ-049: a missing or bad capability answer, with its field and message (A11Y-030).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityProblem {
    /// No town chosen or a selected town is no longer offered.
    Towns,
    /// No largest-job choice, or a typed amount that is not money.
    Largest,
    /// No recurring-work answer.
    Recurring,
    /// No after-hours answer.
    AfterHours,
    /// A ticked job type the license does not cover: the save stored nothing.
    NotCovered,
}

impl CapabilityProblem {
    /// The form element the summary links to.
    #[must_use]
    pub const fn field(self) -> &'static str {
        match self {
            Self::Towns => "towns",
            Self::Largest => "largest",
            Self::Recurring => "recurring",
            Self::AfterHours => "after_hours",
            Self::NotCovered => "job-types",
        }
    }

    /// What to do, shown in the summary and by the field.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Towns => "Choose at least one town you work in.",
            Self::Largest => {
                "Choose the largest job you'll quote, or type an amount in dollars, like 2500."
            }
            Self::Recurring => "Choose yes or no for recurring work.",
            Self::AfterHours => "Choose yes or no for after-hours emergency jobs.",
            Self::NotCovered => words::NOT_COVERED,
        }
    }
}

/// BIZ-049, A11Y-012: the capability answers so far, read from posted `(name, value)` pairs.
/// Every screen carries the other answers as hidden fields, so the guided sequence and the
/// one-page form post the same pairs and reach the same answers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapabilityValues {
    /// The ticked job types.
    pub ticked: BTreeSet<JobTypeChoice>,
    /// The ticked town codes.
    pub towns: BTreeSet<String>,
    /// The largest-job choice: `none`, `1500`, `5000` or `typed`.
    pub largest: String,
    /// The typed amount.
    pub amount: String,
    /// `yes` or `no` for recurring work.
    pub recurring: String,
    /// `yes` or `no` for after-hours emergency jobs.
    pub after_hours: String,
    /// The typed base ZIP, carried from the service-area screen (BIZ-058).
    pub base_zip: String,
    /// The typed radius in miles, carried from the service-area screen (BIZ-058).
    pub radius: String,
}

/// A job type's form value, "category:job type".
fn choice_value(c: &JobTypeChoice) -> String {
    format!("{}:{}", c.category, c.job_type)
}

impl CapabilityValues {
    /// BIZ-049: the first screen's values: every job type the license covers ticked.
    #[must_use]
    pub fn fresh(offer: &[TradeOffer]) -> Self {
        Self {
            ticked: pre_ticked(offer).into_iter().collect(),
            ..Self::default()
        }
    }

    /// The values a post holds; `job_type` and `town` repeat, the rest keep the last value.
    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let mut v = Self::default();
        for (name, value) in pairs {
            match name.as_str() {
                "job_type" => v
                    .ticked
                    .extend(value.split_once(':').map(|(c, t)| JobTypeChoice::new(c, t))),
                "town" => drop(v.towns.insert(value.clone())),
                "largest" => v.largest.clone_from(value),
                "largest_amount" => v.amount.clone_from(value),
                "recurring" => v.recurring.clone_from(value),
                "after_hours" => v.after_hours.clone_from(value),
                "base_zip" => v.base_zip.clone_from(value),
                "radius" => v.radius.clone_from(value),
                _ => {}
            }
        }
        v
    }

    /// The hidden fields that carry every answer but `step`'s own (A11Y-012).
    #[must_use]
    pub fn carried(&self, step: CapabilityStep) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if step != CapabilityStep::JobTypes {
            out.extend(self.ticked.iter().map(|c| ("job_type", choice_value(c))));
        }
        if step != CapabilityStep::Towns {
            out.extend(self.towns.iter().map(|t| ("town", t.clone())));
        }
        let singles = [
            (CapabilityStep::Largest, "largest", &self.largest),
            (CapabilityStep::Largest, "largest_amount", &self.amount),
            (CapabilityStep::Recurring, "recurring", &self.recurring),
            (CapabilityStep::AfterHours, "after_hours", &self.after_hours),
        ];
        let kept = singles
            .into_iter()
            .filter(|(s, _, v)| *s != step && !v.is_empty());
        out.extend(kept.map(|(_, n, v)| (n, v.clone())));
        out.extend(self.area_fields());
        out
    }

    /// The typed base ZIP and radius as hidden fields, on every capability screen, the one-page
    /// form included (BIZ-058, A11Y-012).
    #[must_use]
    pub fn area_fields(&self) -> Vec<(&'static str, String)> {
        let pairs = [("base_zip", &self.base_zip), ("radius", &self.radius)];
        let typed = pairs.into_iter().filter(|(_, v)| !v.is_empty());
        typed.map(|(n, v)| (n, v.clone())).collect()
    }

    /// BIZ-049, A11Y-012: validate every selected town against the current checklist
    /// before reading back or saving the answers. Report problems in page order.
    ///
    /// # Errors
    /// The [`CapabilityProblem`]s found.
    pub fn answers(
        &self,
        towns: &[(String, String)],
    ) -> Result<CapabilityAnswers, Vec<CapabilityProblem>> {
        let yes_no = |s: &str| match s {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        };
        let largest = LargestJob::parse(&self.largest, &self.amount);
        let (recurring, after_hours) = (yes_no(&self.recurring), yes_no(&self.after_hours));
        let unavailable = self
            .towns
            .iter()
            .any(|selected| !towns.iter().any(|(code, _)| code == selected));
        let problems: Vec<CapabilityProblem> = [
            (
                self.towns.is_empty() || unavailable,
                CapabilityProblem::Towns,
            ),
            (largest.is_none(), CapabilityProblem::Largest),
            (recurring.is_none(), CapabilityProblem::Recurring),
            (after_hours.is_none(), CapabilityProblem::AfterHours),
        ]
        .into_iter()
        .filter_map(|(bad, p)| bad.then_some(p))
        .collect();
        match (largest, recurring, after_hours) {
            (Some(largest), Some(recurring), Some(after_hours)) if problems.is_empty() => {
                Ok(CapabilityAnswers {
                    ticked: self.ticked.iter().cloned().collect(),
                    towns: self.towns.iter().cloned().collect(),
                    capability: Capability { largest, recurring },
                    after_hours,
                })
            }
            _ => Err(problems),
        }
    }
}

/// BIZ-049, BIZ-030: the answers read back on the check screen, towns by their names in
/// `towns`; a recurring "no" leaves the recurring job types out, as saving does.
#[must_use]
pub fn capability_summary(
    offer: &[TradeOffer],
    towns: &[(String, String)],
    answers: &CapabilityAnswers,
) -> Vec<String> {
    let kept = kept_ticks(offer, answers);
    let mut lines: Vec<String> = offer
        .iter()
        .filter_map(|t| {
            let jobs: Vec<&str> = t
                .rows
                .iter()
                .filter(|r| kept.contains(&r.choice))
                .map(|r| r.choice.job_type.as_str())
                .collect();
            (!jobs.is_empty()).then(|| format!("{}: {}", t.name, jobs.join(", ")))
        })
        .collect();
    if lines.is_empty() {
        lines.push("Jobs: none ticked".to_owned());
    }
    let named = towns.iter().filter(|(c, _)| answers.towns.contains(c));
    let names: Vec<&str> = named.map(|(_, n)| n.as_str()).collect();
    let yes = |b: bool| if b { "Yes" } else { "No" };
    lines.extend([
        format!("Towns: {}", names.join(", ")),
        format!(
            "Largest job you'll quote: {}",
            answers.capability.largest.line()
        ),
        format!("Recurring work: {}", yes(answers.capability.recurring)),
        format!("After-hours emergency jobs: {}", yes(answers.after_hours)),
    ]);
    lines
}

/// What the capability step's page shows (BIZ-049).
#[derive(Debug, Clone, Copy)]
pub struct CapabilityPage<'a> {
    /// The screen.
    pub step: CapabilityStep,
    /// The checklist from `businesses::api::checklist_offer`.
    pub offer: &'a [TradeOffer],
    /// The towns the business may pick, as (code, name).
    pub towns: &'a [(String, String)],
    /// The answers so far.
    pub values: &'a CapabilityValues,
    /// The problems after a failed save; empty at first render.
    pub problems: &'a [CapabilityProblem],
    /// The session's CSRF token (SEC-042).
    pub csrf: &'a str,
}

#[derive(Template)]
#[template(path = "capability_setup.html")]
struct CapabilityView<'a> {
    page: &'a CapabilityPage<'a>,
    problems: Vec<CapabilityProblem>,
    title: &'static str,
    show: [bool; 5],
    carried: Vec<(&'static str, String)>,
    summary: Vec<String>,
    next: &'static str,
    button: &'static str,
}

impl CapabilityView<'_> {
    /// Whether the job type is ticked now.
    fn ticked(&self, c: &JobTypeChoice) -> bool {
        self.page.values.ticked.contains(c)
    }

    /// The form value of a job type.
    fn value(c: &JobTypeChoice) -> String {
        choice_value(c)
    }

    /// Whether the town `code` is ticked now.
    fn town_ticked(&self, code: &str) -> bool {
        self.page.values.towns.contains(code)
    }

    /// Whether no row of `trade` needs a license, so its legend says "(no license needed)"; in a
    /// mixed trade each no-license row says it instead.
    fn no_license(trade: &TradeOffer) -> bool {
        trade.rows.iter().all(|r| !r.licensed)
    }

    /// The problem message for `field`, if any.
    fn error_for(&self, field: &str) -> Option<&'static str> {
        let found = self.problems.iter().find(|p| p.field() == field);
        found.map(|p| p.message())
    }
}

/// BIZ-030, BIZ-058: the check screen's lines: the capability answers, then the carried base ZIP
/// and radius when they parse.
fn check_summary(page: &CapabilityPage<'_>, answers: &CapabilityAnswers) -> Vec<String> {
    let area = ServiceArea::parse(&page.values.base_zip, &page.values.radius);
    let area_lines = area.iter().flat_map(service_area_lines);
    let lines = capability_summary(page.offer, page.towns, answers);
    lines.into_iter().chain(area_lines).collect()
}

/// BIZ-049, BIZ-004, BIZ-007, BIZ-010, BIZ-030, A11Y-012, A11Y-030: the capability step's page
/// over `templates/capability_setup.html`: the checklist pre-ticked from the license, the
/// no-license extras, towns, largest job, recurring work and after-hours, all on one page or one
/// per guided screen; the check screen reads the answers back. The form posts to
/// [`CAPABILITY_ROUTE`] with `step` set to the next screen or [`CAPABILITY_SAVE_STEP`] after review.
/// A check screen whose answers
/// are incomplete offers no "Save and continue"; it shows the one-page form with the missing
/// answers as problems.
///
/// # Errors
/// The template's render error.
pub fn capability_page(page: &CapabilityPage<'_>) -> Result<String, askama::Error> {
    use CapabilityStep as S;
    let answers = page.values.answers(page.towns);
    let mut problems = page.problems.to_vec();
    let step = match (page.step, &answers) {
        (S::Check, Err(found)) => {
            problems.extend(found.iter().filter(|f| !page.problems.contains(f)));
            S::All
        }
        (s, _) => s,
    };
    let all = step == S::All;
    let show = [
        S::JobTypes,
        S::Towns,
        S::Largest,
        S::Recurring,
        S::AfterHours,
    ]
    .map(|s| all || s == step);
    let summary = match (step, answers) {
        (S::Check, Ok(a)) => check_summary(page, &a),
        _ => Vec::new(),
    };
    let (title, button) = match step {
        S::All => ("Pick the jobs we send you", "Check your answers"),
        S::Check => ("Check your answers", "Save and continue"),
        _ => ("Pick the jobs we send you", "Next"),
    };
    let carried = if all {
        page.values.area_fields()
    } else {
        page.values.carried(step)
    };
    // Only a complete review remains Check after validation above.
    let next = match step {
        S::Check => CAPABILITY_SAVE_STEP,
        _ => step.next().unwrap_or(S::Check).slug(),
    };
    CapabilityView {
        page,
        problems,
        title,
        show,
        carried,
        summary,
        next,
        button,
    }
    .render()
}
