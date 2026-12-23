//! Building [`RouterParts`]: one method for each optional part `main` adds.
//!
//! Requirements: SEC-029.

use std::sync::Arc;

use axum::Extension;
use laftly_core::api::{IdSecret, OwnerFlagLimits};
use laftly_portals::api::ConfirmSettings;
use laftly_privacy::api::Vault;
use secrecy::SecretString;

use super::super::{
    RequestTimeout, StaticRoot, action_links, address_changes, business_leave_routes,
    business_signin, business_signup, chat_codes, help_forms, homeowner_portal, owner_reports,
    owner_tools,
};
use super::{BusinessParts, Hooks, RouterParts, SiteParts};

impl RouterParts {
    /// Adds the served business sign-in pages (T280, D-3055); without it none are served.
    #[must_use]
    pub fn with_sign_in(mut self, signin: business_signin::ServedSignIn) -> Self {
        self.business.signin = Some(signin);
        self
    }

    /// Adds the served business sign-up (T302, D-3676); without it none is served.
    #[must_use]
    pub fn with_sign_up(mut self, signup: business_signup::ServedSignUp) -> Self {
        self.business.signup = Some(signup);
        self
    }

    /// Adds the leave button's Stripe card detach (T734, D-5670;
    /// `business_leave_routes::card_detach`); without it the leave is served and every detach is
    /// counted as failed.
    #[must_use]
    pub fn with_card_detach(mut self, detach: business_leave_routes::ServedDetach) -> Self {
        self.business.card_detach = detach;
        self
    }

    /// Adds the step-up page's Verify part (T364, D-3744; `business_step_up::step_up_codes`);
    /// without it the step-up routes are still served and a send sends nothing.
    #[must_use]
    pub fn with_step_up(mut self, codes: Option<laftly_portals::api::StepUpCodes>) -> Self {
        self.business.step_up = codes;
        self
    }

    /// Adds the notice and backup address changes' vault, ID secret and code mailer (T542;
    /// `address_changes::address_parts`); without it the page is served and a change answers 500.
    #[must_use]
    pub fn with_address_changes(mut self, parts: Option<address_changes::AddressParts>) -> Self {
        self.business.address = parts;
        self
    }

    /// Adds the homeowner sign-in's Verify part (T307, D-3877; `homeowner_portal::homeowner_verify`);
    /// without it the homeowner portal is still served, a code send sends nothing and a code check
    /// calls nothing.
    #[must_use]
    pub fn with_homeowner_verify(
        mut self,
        verify: Option<homeowner_portal::HomeownerVerify>,
    ) -> Self {
        self.business.homeowner = verify;
        self
    }

    /// Adds the homeowner photo routes' keys (T674; `homeowner_portal::photo_parts`); without
    /// them an upload fails and every `/photos/{token}` is the 404.
    #[must_use]
    pub fn with_photos(mut self, photos: Option<homeowner_portal::PhotoParts>) -> Self {
        self.business.photos = photos;
        self
    }

    /// Adds the data-request link email's footer postal line (T804; [`data_link_postal`]);
    /// without it a listed number's portal request gets no link and is told nothing was sent.
    #[must_use]
    pub fn with_data_link_postal(
        mut self,
        postal: Option<laftly_messaging::api::PostalAddress>,
    ) -> Self {
        self.business.data_link_postal = postal;
        self
    }

    /// Adds the configured business sending number ([`business_number`]) the portal's notice
    /// settings read the texting switch with (T526, TXT-035, D-3881); without it business texting
    /// counts as off there.
    #[must_use]
    pub fn with_business_number(
        mut self,
        number: Option<laftly_messaging::api::SendingNumber>,
    ) -> Self {
        self.business.business_number = number;
        self
    }

    /// Adds the Get help answer email's key and postal line (T309, BIZ-047; [`help_forms::help_mail`]);
    /// without it the help forms are served and a checked Get help post answers 500.
    #[must_use]
    pub fn with_help_mail(mut self, mail: Option<help_forms::HelpMail>) -> Self {
        self.business.help_mail = mail;
        self
    }

    /// Adds what the owner health page shows of the settings (T304, OPS-008, D-3890;
    /// [`owner_tools::SecretReport::from_settings`]); without it the page says nothing was checked.
    #[must_use]
    pub fn with_secret_report(mut self, report: owner_tools::SecretReport) -> Self {
        self.business.report = report;
        self
    }

    /// Adds what the owner reports take from the settings (T305, OPS-039, OPS-040, FEE-046,
    /// D-3890, D-5318; [`owner_reports::ReportSettings::from_settings`]); without it the defaults.
    #[must_use]
    pub fn with_report_settings(mut self, reports: owner_reports::ReportSettings) -> Self {
        self.business.reports = reports;
        self
    }

    /// Adds the owner digest page's flag numbers (T815, OPS-027, OPS-031, OPS-034;
    /// `Settings::owner_flag_limits`); without it the defaults.
    #[must_use]
    pub fn with_owner_flag_limits(mut self, limits: OwnerFlagLimits) -> Self {
        self.business.owner_flags = limits;
        self
    }

    /// Adds the checked BIZ-027 review target (`LAFTLY_BIZ_REVIEW_TARGET_DAYS`); without it
    /// the owner home uses the default of 4.
    #[must_use]
    pub fn with_review_target_days(mut self, days: u32) -> Self {
        self.business.review_target_days = Some(days);
        self
    }

    /// Adds the vault the business portal's vault pages read (T300); without it they read the
    /// webhooks' vault, else none (`business_portal::PortalVault`).
    #[must_use]
    pub fn with_vault(mut self, vault: Option<Vault>) -> Self {
        self.business.vault = vault.map(Arc::new);
        self
    }

    /// Adds the Confirm route's settings (T261, D-3813, D-3717): Stripe's publishable key, the
    /// launch instant and `LAFTLY_ID_SECRET`, which [`confirm_settings`] reads. Without them the
    /// Confirm page shows "Card payments can't be taken right now." and a press charges nothing.
    #[must_use]
    pub fn with_confirm_settings(
        mut self,
        publishable_key: String,
        launch: jiff::Timestamp,
        id_secret: SecretString,
    ) -> Self {
        self.business.confirm = Some(ConfirmSettings {
            publishable_key,
            launch,
            secret: id_secret,
        });
        self
    }

    /// Adds the site pages' settings (T102): WEB-028's threshold and the "Who runs" block's facts;
    /// without them the home page uses the default threshold of 50 and leaves those facts out.
    #[must_use]
    pub fn with_site_pages(mut self, pages: laftly_site::api::SitePages) -> Self {
        self.site.pages = pages;
        self
    }

    /// Adds the web chat's code-step keys (T489, D-3144, [`chat_codes::chat_keys`]); without them
    /// the chat's code step sends and stores nothing and says codes can't be sent right now.
    #[must_use]
    pub fn with_chat_codes(mut self, chat: Option<chat_codes::ChatParts>) -> Self {
        self.site.chat = chat;
        self
    }

    /// Gives the web chat's code-step keys the web process's one AI client (T1000, AI-029,
    /// D-2065, [`chat_codes::ChatParts::with_ai`]); without keys or a client the page turn runs
    /// on the AI-off path.
    #[must_use]
    pub fn with_chat_ai(mut self, ai: Option<laftly_intake::api::SharedAi>) -> Self {
        if let Some(ai) = ai {
            self.site.chat = self.site.chat.map(|chat| chat.with_ai(ai));
        }
        self
    }

    /// Sets the environment the data pages read the AI switch in (AI-018, T221); without it they
    /// read it as `Dev`.
    #[must_use]
    pub fn with_environment(mut self, environment: laftly_core::api::Environment) -> Self {
        self.site.environment = environment;
        self
    }

    /// Adds the Confirm email link's Verify codes (T457, SEC-004, D-3889,
    /// [`action_links::confirm_link_codes`]); without them that link sends and checks no code.
    #[must_use]
    pub fn with_confirm_link_codes(mut self, codes: action_links::LinkCodes) -> Self {
        self.site.link_codes = Some(codes);
        self
    }

    /// Adds the quote page's update keys (T729, TXT-018, D-5442, [`quote_page_keys`]): the vault
    /// that seals an update address and the ID secret of its confirm link; without them the update
    /// choice stores nothing.
    #[must_use]
    pub fn with_quote_page_keys(mut self, keys: Option<(Vault, IdSecret)>) -> Self {
        self.site.quote_keys = keys;
        self
    }

    /// Adds the Confirm page's shared-inbox Verify codes (T810, SEC-027, D-5313,
    /// [`action_links::confirm_link_codes`]); without them "Text me a code" sends none and a
    /// press that owes a code is refused.
    #[must_use]
    pub fn with_confirm_codes(mut self, codes: action_links::LinkCodes) -> Self {
        self.business.confirm_codes = Some(laftly_portals::api::PressCodes::new(codes));
        self
    }

    /// Adds the Laftly main number, whose callers hear the greeting (T688, CALL-020, D-5534);
    /// `None` (the default) means no main number, so a call to it hangs up.
    #[must_use]
    pub fn with_main_number(mut self, number: Option<String>) -> Self {
        self.main_number = Extension(number.into());
        self
    }

    /// [`Self::with_confirm_settings`] with [`confirm_settings`]'s answer; `None` adds nothing.
    #[must_use]
    pub fn with_confirm_part(self, part: Option<(String, jiff::Timestamp, SecretString)>) -> Self {
        match part {
            Some((key, launch, secret)) => self.with_confirm_settings(key, launch, secret),
            None => self,
        }
    }
}

impl From<Hooks> for RouterParts {
    fn from(hooks: Hooks) -> Self {
        Self {
            hooks,
            limit: RequestTimeout::DEFAULT,
            statics: StaticRoot::default(),
            business: BusinessParts::default(),
            site: SiteParts::default(),
            main_number: Extension::default(),
        }
    }
}

impl From<(Hooks, RequestTimeout)> for RouterParts {
    fn from((hooks, limit): (Hooks, RequestTimeout)) -> Self {
        let statics = StaticRoot::default();
        Self {
            hooks,
            limit,
            statics,
            business: BusinessParts::default(),
            site: SiteParts::default(),
            main_number: Extension::default(),
        }
    }
}

impl From<(Hooks, RequestTimeout, StaticRoot)> for RouterParts {
    fn from((hooks, limit, statics): (Hooks, RequestTimeout, StaticRoot)) -> Self {
        Self {
            hooks,
            limit,
            statics,
            business: BusinessParts::default(),
            site: SiteParts::default(),
            main_number: Extension::default(),
        }
    }
}
