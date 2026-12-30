//! Everything other crates may use from `laftly-site`: its routers and their settings.
//!
//! `server::build_router` merges the routers. Nothing outside this crate names another of its
//! modules.
//! Requirements: WEB-001, WEB-002, WEB-007, WEB-008, WEB-011, WEB-012, WEB-014, WEB-015, WEB-018,
//! WEB-021, WEB-023, WEB-024, WEB-026, WEB-027, WEB-028, TERMS-021, TERMS-023, CON-025, AI-026.

pub use crate::chat::ChatRead;
pub use crate::chat::WORDS_MAX_CHARS;
pub use crate::chat::{
    ChatClientIp, ChatCsrf, ChatKeys, CheckedPhotoPost, REQUEST_PATH, REQUEST_PHOTOS,
    chat_photo_fixture, chat_routes,
};
pub use crate::home_numbers::{HOME_NUMBERS_WINDOW, HomeNumbersCache};
pub use crate::legal_pages::{
    BUSINESS_DATA_PATH, ES_BUSINESS_DATA_PATH, ES_YOUR_DATA_PATH, LegalDoc, PRIVACY_PATH,
    SMS_TERMS_PATH, TERMS_PATH, YOUR_DATA_PATH, accessibility_statement, legal_routes,
};
pub use crate::not_found::not_found;
pub use crate::pages::page_routes_with;
pub use crate::pages::{
    BUSINESS_HELP_PATH, BUSINESS_PATH, COVERAGE_PATH, CityGuide, ES_BUSINESS_PATH, ES_HOME_PATH,
    ES_HOW_IT_WORKS_PATH, HELP_PATH, HOME_PATH, HOW_IT_WORKS_PATH, HelpFormCsrf,
    OLD_CATEGORIES_PATH, OLD_EVENTS_PATH, ROC_COMPLAINT_PATH, SERVICES_PATH, SitePages, WhoRuns,
    help_routes, help_routes_with, home_html, how_it_works_html, page_routes,
};
pub use crate::routes::{banner_shown, banner_shown_on, site_routes};
