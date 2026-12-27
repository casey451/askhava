# Architecture section 3: every table

Each table in the database, by the module that owns it. A module's tables sit in a PostgreSQL schema of its own name, and only that module reads or writes them. Links between modules are plain IDs, never foreign keys. `adapters`, `site` and `server` own no tables; the web chat's text goes to `intake`.

A pull request that adds a table adds its line here. `tests/docs/test_architecture_tables.py` compares this page with `migrations/` and fails when they differ. "Sealed" means encrypted under the vault key. A digest is a keyed fingerprint: it can find a phone or an email but cannot show it.

## `core`

- `core.task`: the task queue: kind, IDs, due time, attempts and the worker's lease.
- `core.rate_limit`: counters per phone, IP address and business (SEC-014).
- `core.pending_dead_day`: tasks that ran out of attempts, counted by day and kind until an alert is raised.

## `ops`

- `ops.audit_log`: who changed what, and when. Append-only.
- `ops.alert`: each alert, with its severity and subject ID.
- `ops.alert_ack`: when an alert was acknowledged, by the owner or by the system.
- `ops.alert_push`: when an alert was pushed to the owner's phone.
- `ops.push_item`: things other than alerts to push in the daytime (OPS-032).
- `ops.push_slot`: each daytime push that was handled.
- `ops.owner_digest`: each weekly digest: sent, opened, reminded.
- `ops.owner_away`: one row: the date the owner is away until.
- `ops.pause_switch`: what is paused now: everything, a town, a trade, charging or texting.
- `ops.switch_history`: every change of a pause switch.
- `ops.safe_mode`: one row: whether safe mode is on, and since when.
- `ops.status_banner`: each time the site's status banner was shown or hidden.
- `ops.delivery_alert`: which text delivery alerts are about homeowners and which about businesses.
- `ops.delivery_line`: when text delivery to each of the two groups was last back to normal.
- `ops.coverage`: counts of active businesses by town and by trade.
- `ops.trade_request`: homeowner requests counted by trade and month.
- `ops.help_request`: each request for help, by homeowner, business or email.
- `ops.help_message`: its messages. Holds a reference to `privacy.message_body`, never the words.
- `ops.help_keyword`: when a homeowner last texted HELP.
- `ops.not_a_fit_answer`: why a business said a job was not a fit.
- `ops.minutes_entry`: the minutes the owner spent each week, for the scorecard (OPS-039).

## `catalog`

- `catalog.category`: the trades Laftly takes, each switched on or off.
- `catalog.job_type`: the jobs inside each trade.
- `catalog.license_rule`: which license a trade needs.
- `catalog.fee_rule`: the fee tier for a trip-fee quote, by trade.
- `catalog.not_offered`: work Laftly does not take.
- `catalog.market`: each market, with its state and time zone.
- `catalog.market_town`: the towns in a market and their ZIP codes.
- `catalog.zcta_centroid`: the center point of each ZIP code, for distance.

## `privacy`

- `privacy.contact`: the contact vault: names, phones, emails and addresses, each sealed on its own.
- `privacy.contact_index`: keyed digests that find a contact by phone without storing the phone.
- `privacy.stated_name`: names a homeowner gave in earlier texts, sealed, so later texts lose them too.
- `privacy.typed_contact`: marks contacts made from a number someone typed (PRIV-032).
- `privacy.update_email`: the address a homeowner chose for quote updates, sealed.
- `privacy.conversation_email`: the address a homeowner gave in the conversation, sealed.
- `privacy.message_body`: scrubbed words kept for a reason, such as a problem report. Deleted after 30 days.
- `privacy.photo`: each photo's job and storage key. The encrypted photo is in object storage, never here (PRIV-023).
- `privacy.photo_generation`: a counter for each job that stops a delayed upload from undoing a deletion.
- `privacy.photo_link`: short-lived links to a photo, stored as hashes.
- `privacy.read_count`: how many times the vault was read, by hour and purpose.
- `privacy.retention_hold`: records that must not be deleted yet.
- `privacy.business_mailbox`: business members' email addresses, sealed.
- `privacy.business_mailbox_index`: digests that find a business email address.
- `privacy.staff_phone`: business members' texting phones, sealed.

## `ai`

- `ai.reading`: what the AI read from a request: fields only, no personal details.
- `ai.call_stat`: each AI call and how it ended.
- `ai.call_budget`: how many AI calls each message, job and day has used (AI-028).
- `ai.provider_terms`: the AI provider's terms and its zero-retention date, entered by the owner (AI-008).
- `ai.privacy_policy_version`: which privacy policy versions tell people about the AI.
- `ai.switch_history`: every change of the AI switch.

## `messaging`

- `messaging.outbox`: texts to send, and what became of them.
- `messaging.inbox`: texts received: the provider's ID and the time only, never the words or the number.
- `messaging.inbox_contact`: which vault contact sent each text.
- `messaging.email_outbox`: emails to send, and what became of them.
- `messaging.email_event`: what the email provider reported about each email.
- `messaging.delivery_event`: what the text provider reported about each text.
- `messaging.text_retry`: failed texts and when to try again.
- `messaging.send_cleanup`: sends whose result still has to be written down.
- `messaging.webhook_event`: provider events already seen, so none counts twice.
- `messaging.suppression`: the opt-out list, as keyed digests. Checked before every text and automated call.
- `messaging.optout_event`: every opt-out and START, with its channel.
- `messaging.optout_event_digest`: the numbers those events are about, as digests.
- `messaging.suppression_recovery`: opt-outs held safely until the event can be recorded.
- `messaging.sender_directory`: which phones belong to businesses, as digests.
- `messaging.sender_held`: business phones waiting for the owner's approval.
- `messaging.portal_notice`: important texts that could not be delivered, kept for the portal to show.
- `messaging.notice_log`: each notice about a job that a business was sent (BIZ-045).
- `messaging.update_channel`: whether a homeowner wants updates by text, email or both.
- `messaging.mode_state`: whether texting is on, for homeowners and for businesses. Append-only.
- `messaging.spanish_switch`: the switch for Spanish conversations and the translation review behind it. Append-only.
- `messaging.business_eligibility`: the text provider's written answer on texting businesses. Append-only.

## `payments`

- `payments.customer`: each business's Stripe customer.
- `payments.payment_method`: saved cards, as Stripe IDs.
- `payments.card_authorization`: what a business agreed to when it saved a card.
- `payments.fee_terms`: one row: the fee terms in force.
- `payments.pick_fee`: the fee fixed at each pick, written once (FEE-005).
- `payments.fee_limit`: a business's own monthly limit on fees.
- `payments.intent_start`: when a pick's Stripe payment was first asked for (FEE-047).
- `payments.pick_intent`: the one Stripe payment each pick owns.
- `payments.pay_timer`: deadlines to fix a card, or while Stripe is down.
- `payments.charge_attempt`: each try at a charge.
- `payments.charge_three_ds`: whether the bank's 3-D Secure check passed.
- `payments.charge_evidence`: what is kept for a dispute, per charge (FEE-042). Append-only.
- `payments.ledger_entry`: the ledger. Append-only.
- `payments.refund`: each refund.
- `payments.dispute`: each card dispute.
- `payments.free_win`: each free first win used.
- `payments.free_win_claim`: which identity digests a free win used up.
- `payments.entity_key`: digests of a business's license, card and contact, so one owner can't take a second free win.
- `payments.webhook_event`: Stripe events already seen.
- `payments.reconcile_open`: charges the nightly check could not settle yet.
- `payments.reconcile_charge`: Stripe charges the nightly check did not know.
- `payments.reconcile_checkpoint`: when the last finished nightly check started.
- `payments.reconcile_partial_alert`: the charges already reported to the owner for a refund shortfall.
- `payments.reconcile_progress`: where an unfinished nightly check has got to.
- `payments.expense`: the owner's own expense list. Never in the ledger (FEE-046).

## `licensing`

- `licensing.list_import`: each daily list loaded, from the state or the city.
- `licensing.agency_record`: the state license records on those lists.
- `licensing.city_license_entry`: the city license entries on those lists.
- `licensing.business_license`: other agencies' licenses, such as pest control, for each business.
- `licensing.license_check`: each check of a business against the state list, and its result.

## `businesses`

- `businesses.business`: each business account and its state.
- `businesses.business_name`: the names it uses with the public.
- `businesses.signup`: how far its sign-up has got, and where it heard of Laftly.
- `businesses.source_code`: link codes that say which group or flyer a visitor came from (BIZ-053).
- `businesses.terms_acceptance`: each time it accepted the business terms.
- `businesses.esign_consent`: each consent box a member ticked, by channel (CON-019).
- `businesses.welcome`: when its welcome message was asked for and sent.
- `businesses.recruit_stop`: addresses that asked for no more recruiting email, as digests.
- `businesses.town`: the towns it serves.
- `businesses.service_area`: its base ZIP and how far it travels (BIZ-058).
- `businesses.job_type_choice`: the jobs it takes.
- `businesses.capability`: its largest job, and whether it takes recurring work.
- `businesses.team_member`: its people and their roles.
- `businesses.staff_phone`: their phones, by ID. The number is in `privacy`.
- `businesses.mailbox_check`: which email addresses have been verified.
- `businesses.email_check`: each person's inbox test at sign-up.
- `businesses.backup_address`: each person's backup email address, by ID.
- `businesses.notice_channel`: whether it gets notices by email, text or both.
- `businesses.open_cards_time`: when each person gets the open-cards email.
- `businesses.emergency_switch`: who takes emergency emails at any hour, and their test email.
- `businesses.review_link`: links to its Google and Yelp pages.
- `businesses.complaint`: each complaint and the business's reply.
- `businesses.leave_reason`: why it left or stayed paused.

## `jobs`

- `jobs.job`: each job and its status (section 6).
- `jobs.status_history`: every change of status.
- `jobs.job_facts`: a job's category and possible job types, each change a new row. Append-only.
- `jobs.job_question_set`: which set of questions the job was asked.
- `jobs.job_number`: the number people see for a job.
- `jobs.job_number_next`: the next number to give out.
- `jobs.quote_token`: links to the homeowner's quote page, as hashes.
- `jobs.feedback`: private feedback, and whether it may be shared (JOB-017).

## `calls`

- `calls.number_pool`: which masked line belongs to which job and business.
- `calls.pool_alert`: alerts raised about the pool of lines.
- `calls.pin_try`: wrong PINs by caller, as digests.
- `calls.pin_call`: the PIN tries made in one call.
- `calls.call_start`: when each call started.
- `calls.call_log`: each call's result. No recording and no words.
- `calls.link_request`: a caller's unknown phone waiting to be linked to its business.
- `calls.link_request_digest`: that phone, as digests.
- `calls.link_reply_refusal`: refused LINK replies, counted by day.
- `calls.safety_switch`: the switch for the homeowner safety call and the attorney's approval (CALL-019). Append-only.
- `calls.safety_dial`: proof that a safety call was placed.

## `quotes`

- `quotes.job_card`: which business was sent which job.
- `quotes.shown_card`: what each card said when it was shown.
- `quotes.job_description`: the homeowner's scrubbed words that describe the job.
- `quotes.quote`: each quote, in the business's own words.
- `quotes.quote_facts`: the facts every quote must state, such as parts and trip fee (PICK-040).
- `quotes.auto_confirm`: each "Auto-confirm and pay if picked" tick (PICK-048).
- `quotes.stripe_written_answer`: Stripe's written answer on charging without the business present.

## `picks`

- `picks.pick`: each pick and its status.
- `picks.code_attempt`: each pick code sent, and the tries at it.
- `picks.verify_cap_day`: days on which the limit on codes was reached.
- `picks.terms_line`: when the homeowner was shown the line about the terms.
- `picks.contact_choice`: whether the homeowner chose to be called or emailed (PICK-018).
- `picks.share_consent`: each tick of the box that lets the business have the name and address (PICK-049).
- `picks.backup_choice`: the backup quote the homeowner named (PICK-047).
- `picks.backup_move`: each time a pick moved to the backup.
- `picks.confirm_reminder`: each reminder to confirm.
- `picks.window_extension`: more time to confirm: a Hold, or emails that bounced.
- `picks.address_wait`: picks waiting for the homeowner's address.
- `picks.release`: each release of contact details to a business, paid or free of a fee.
- `picks.fraud_hold`: picks stopped by a card fraud warning. They are never released.

## `intake`

- `intake.homeowner`: each homeowner, by contact ID.
- `intake.property`: a homeowner's properties, by contact ID and town. The address is in `privacy`.
- `intake.conversation`: each request in progress, and where it came from.
- `intake.web_chat_session`: each web chat: IDs, digests, times and code tries, never the words.
- `intake.intake_answer`: answers and step marks for each request.
- `intake.request_job`: the jobs each request opened.
- `intake.consent_record`: each homeowner consent to texts.
- `intake.consent_phone_wait`: numbers whose old consent records are gone and whose phone goes at the next clean-up.
- `intake.terms_acceptance`: each time a homeowner accepted the terms, at a pick.
- `intake.emergency_event`: each emergency warning and the reply to it.
- `intake.homeowner_pause`: jobs a homeowner paused by texting CANCEL (CON-029).
- `intake.page_notice`: notices kept for the web chat page to show.
- `intake.recruiting_demand`: requests no business covers yet (OPS-041).
- `intake.golden_result`: results of the sample-request check (OPS-040).

## `recovery`

- `recovery.backup_check`: each export or restore and whether it worked.
- `recovery.restore_drill`: each restore drill.
- `recovery.replay_run`: each replay after a restore, with its counts.
- `recovery.replay_item`: texts and charges a replay left for the owner to look at.

## `portals`

- `portals.session`: every signed-in session.
- `portals.business_session`: which business a session is for.
- `portals.owner_session`: when the owner's session was last used and last passed the second step.
- `portals.login_link`: sign-in links, as hashes.
- `portals.code_send`: the one code sent for each sign-in link.
- `portals.code_try`: the five tries at that code.
- `portals.code_challenge`: codes a homeowner needs to sign in, or to copy or delete data (SEC-055).
- `portals.owner`: the one owner account and its password hash.
- `portals.owner_factor`: the owner's passkeys and authenticator secrets.
- `portals.owner_recovery_code`: the owner's recovery codes, as hashes.
- `portals.owner_challenge`: a passkey sign-in or set-up in progress.
- `portals.shared_inbox`: who said their inbox is shared (SEC-027).
- `portals.data_request_link`: email links that confirm a copy or delete request, stored without the link.
- `portals.security_event`: failed sign-ins, refused requests and bad signatures.
