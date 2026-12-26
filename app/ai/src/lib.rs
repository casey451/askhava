//! Everything that uses the AI (`laftly-ai`, layer 3).
//!
//! It reads a homeowner's request, checks AI-written text, and decides whether the AI may run at
//! all. It accepts only `ScrubbedText`, sends it to the Claude Messages API and nowhere else,
//! offers the model no tools, and keeps only the fields its schemas name. Nothing the AI returns is
//! ever run as an instruction. Other crates use only [`api`].
//! Requirements: AI-001, AI-004, AI-005, AI-006, AI-008, AI-010, AI-013, AI-014, AI-015, AI-019,
//! AI-021, AI-022, AI-023, AI-024, AI-025.

pub mod api;
mod budget;
mod budget_purge;
mod checklist;
mod health_figures;
mod models;
mod output_checks;
mod schemas;
mod service;
mod switch;
mod writer;
mod writing;

#[cfg(test)]
mod tests;
