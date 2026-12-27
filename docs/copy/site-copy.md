# Site copy

The approved wording for laftly.com, block by block (WORD-029, D-474). Page templates take their words from here; `scripts/check_copy.py` checks every block not marked `fixed`, and the copy panel (`docs/copy/copy-panel.md`) reviews every change. Blocks marked `fixed` are wording the spec sets word for word, cited by requirement.

**Status: home page per D-3331 (Casey's V5 guide, November 12, 2026), confirmed by Casey as the replacement of the October 28 draft (D-4098).** The texting number shows only after Gate C (WEB-017); until then the start line names the chat only.

Market names: each block below reads as today's one market renders it. On the page, "Lake Havasu City", "Arizona" and "Havasu" come from `docs/catalog/markets.yaml` (its `name`, `state_name` and `short_name`), never typed into the template (D-1515, INT-048). The page title ("Local quotes for Havasu homes") and the numbers heading ("Havasu requests so far") take `short_name` the same way. The "Who runs Laftly" block is fixed and keeps its words.

## Home · kicker (homeowner)
> Lake Havasu City, Arizona

## Home · headline (homeowner)
> Get local quotes without giving out your number.

## Home · lede (homeowner)
> Tell us what needs doing. We'll ask Havasu businesses that do that work and show you their quotes on one page.

## Home · request box label (homeowner)
> What needs doing?

## Home · request box hint (homeowner)
> For example: the AC runs but blows warm air.

## Home · request box button (homeowner)
> Get quotes

## Home · texting consent line (homeowner, fixed)
> Texting Laftly is your OK to get automated texts about your own request. Msg & data rates may apply. Reply STOP to opt out. Terms and Privacy. (CON-005; carrier rules)

## Home · cost line (homeowner, fixed)
> Free for you. The business you pick pays Laftly a set introduction fee. (CON-003)

## Home · more link (homeowner)
> See how it works

## Home · coverage title (homeowner)
> Pools, AC, boats, yards and more

## Home · coverage line (homeowner)
> We're adding more. Send us any job and we'll tell you if we cover it. See the full list

"See the full list" links to the coverage page, `/coverage` (T201). The coverage list itself comes from the catalog's open categories, never typed by hand, and never names pest control on the home page (WEB-010).

## Home · start line (homeowner)
> Start in the chat on this site. You don't need to know which trade to ask for.

## Home · step 1 (homeowner)
> Tell us what you need. Answer a few short questions and add a photo if you have one. Unless it's an emergency, you see the request before it goes out. Your name and number are never on it.

## Home · step 2 (homeowner)
> Havasu businesses quote. It goes to Havasu businesses that take this kind of job. Each one has 24 hours to quote. Every quote lists the same details: the price, what's included and when they can come. Not every business answers.

## Home · step 3 (homeowner)
> You pick one, or none. Check their license and reviews, then choose. You hire the business directly.

## Home · fair kicker (homeowner)
> How we keep it fair

## Home · fair 1 (homeowner)
> Businesses see the job, not you. Your number is never shared. Your first name and address go only to the business you pick.

## Home · fair 2 (homeowner)
> Nobody pays to be first. Quotes show in the order they came in. Laftly doesn't rank or rate businesses, and no business can pay for a better spot.

## Home · fair 3 (homeowner)
> Asking costs you nothing. Laftly is a quote-request service; the business you choose pays Laftly a set introduction fee. That's $25, $75 or $199, by quote size. You pay Laftly nothing. If no quote fits, close the request.

## Home · business title (business)
> Quote for free. Pay only when you confirm a pick.

## Home · business text (business)
> When a homeowner sends a job you do, we email you the details and you decide whether to quote. Every card says how many businesses got it. You quote once. No bidding rounds, no paid placement.

## Home · business fee (business)
> If the homeowner picks you, you pay a fixed introduction fee by job size, never a share of the job.

## Home · business fee card (business)
> The introduction fee for each job size

The business page's fee card, same markup and words (D-7035): "Your quote" against "Introduction fee"; Under $500, $25; $500 to $1,500 ("Example: a $150-a-month pool service counts as $600."), $75; Over $1,500, $199. The heading follows DESIGN_SPEC section 6 (line 111) and BIZ-030 ("Pay only when you confirm a pick").

## Home · business line (business, fixed)
> Job requests and picks come by email. We don't text or call businesses. (WEB-024)

## Home · who runs Laftly (homeowner, fixed)
> Laftly is run by Laftly LLC, a Lake Havasu City business. Its owner lives in Havasu. The owner has a full-time day job. Sign-up reviews are usually answered within 4 days, help and charge questions usually within 2 days, and this page shows when the owner is away. (WEB-022, WEB-021)

## Home · 911 note (homeowner, fixed)
> Laftly isn't an emergency service and doesn't judge what needs an emergency response. If your message mentions gas, smoke, fire, a CO alarm going off, a downed power line or someone hurt or trapped, we send one automatic reminder to call 911. Don't rely on Laftly in an emergency: call 911. (WEB-022)

## Footer · tagline (homeowner, fixed)
> Local quotes. Your choice. (WEB-004)

## Footer · not a contractor (homeowner, fixed)
> Laftly is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly. (WORD-002, WEB-015)

## Not found · headline (homeowner)
> We can't find that page.

## Not found · sentence (homeowner)
> That link may be old, so use the links at the top to go home or to Help.

## Home texting · request box (homeowner)
> Text Laftly at (928) 555-0100 to get quotes. That number is text-only.

Shown only while homeowner texting is live (from Gate C, WEB-017; T725, D-4709, D-5279), in place of the request box, with the configured number (the one here is a fake). The texting consent line above follows it directly, word for word, and the cost line after that; the chat is not offered there, since while texting is live the chat only shows the number and asks her to text it (CON-025). Not a `Home · ` block, so the page checks of the page before Gate C do not collect it.

## Home texting · start line (homeowner)
> Start by texting Laftly. You don't need to know which trade to ask for.

Takes the place of the start line in "How it works" only while the number shows in the hero (D-5279); it names no number and no place on the page, so the number shows once, beside its consent line.

## Spanish home · texting consent line (homeowner, fixed)
> Enviar un texto a Laftly es su permiso para recibir textos automáticos sobre su solicitud. Pueden aplicar cargos por mensajes y datos. Responda PARAR para dejar de recibir textos. Términos y Privacidad. (CON-005; carrier rules)

Draft for native-speaker review (TXT-003, D-4748, D-5402): the Spanish of the texting consent line above, with its meaning and its two links ("Términos" to the SMS terms, "Privacidad" to the privacy page), and PARAR for STOP (WORD-013). On the Spanish home page (`app/site/templates/es_home.html`) only while the texting number shows, directly after the line "Mande un mensaje de texto a Laftly al (928) 555-0100 para pedir cotizaciones. Este número solo recibe textos, no llamadas." (the number a fake here).
