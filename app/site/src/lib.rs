//! The public website: its pages, its static files and the web chat at `/request`.
//!
//! It also owns `templates/base.html`, the layout every site and portal page extends. Renaming a
//! block there breaks every page. The look follows `docs/design/DESIGN_SPEC.md`.
//! Never break: other crates reach it only through [`api`], and template escaping stays on. Only
//! `legal.html` prints rendered Markdown, and raw HTML in a legal draft is shown as text.
//! Requirements: WEB-001, WEB-007, SEC-011.
#![recursion_limit = "256"]

pub mod api;
mod assets;
mod chat;
mod home_numbers;
mod legal_pages;
mod not_found;
mod pages;
mod routes;
#[cfg(test)]
mod tests;
