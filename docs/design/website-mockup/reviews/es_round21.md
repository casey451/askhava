# Spanish copy review, round 21 (fresh reader)

This is an AI review. It does not replace a native human reviewer.
Read as text only (page HTML, the in-page copy lists, and the scripts); nothing was viewed in a browser, so line breaks and fit are not checked.

## Scores
| Page | Score | Reason |
|---|---|---|
| index.es | 9.2 | Warm, short, idiomatic; one real grammar slip in the three steps (line 1). |
| how-it-works.es | 9.1 | Clear and complete; "clasifica" is the wrong verb for "rank", and one contact line is missing "con usted". |
| business.es | 9.0 | Accurate on every number and condition; more translated in tone, and "tarjeta" is used for two different things. |
| about.es | 9.2 | Best headline of the set; the owner line is clumsy and "clasifica, califica" jingles. |

No page reaches 9.5 as it stands. Lines 1-5 are the ones that hold the scores down; 6-8 are polish.

## Replacements, most damaging first
1. **index** (step 2)
   - ES: Tienen 24 horas para cotizar. No todos responden.
   - EN: Businesses get 24 hours to quote. Not all answer.
   - Problem: no subject. After "Las cotizaciones llegan...", "Tienen" grammatically points to the quotes.
   - New: **Los negocios tienen 24 horas para cotizar. No todos responden.**
2. **business** (fees)
   - ES: No necesita tarjeta hasta que confirme una elección.
   - EN: No card needed until you confirm a pick.
   - Problem: this page has used "tarjeta" for the job card all along, so "no necesita tarjeta" misreads.
   - New: **No necesita tarjeta de pago hasta que confirme una elección.**
3. **how-it-works** (step 3)
   - ES: Laftly no clasifica a los negocios; revise cada uno por su cuenta.
   - EN: Laftly doesn't rank businesses, so check each one yourself.
   - Problem: "clasificar" reads first as "sort into categories", which Laftly does by trade. The "so" is also lost.
   - New: **Laftly no pone a un negocio por encima de otro, así que revise cada uno por su cuenta.**
4. **about** (rules)
   - ES: Laftly no clasifica, califica ni recomienda negocios.
   - EN: Laftly doesn't rank, rate or recommend businesses.
   - Problem: same verb, plus a tongue-twister.
   - New: **Laftly no pone a un negocio por encima de otro, ni los califica ni los recomienda.**
5. **how-it-works** (privacy)
   - ES: Usted decide cómo se comunicará el negocio que elija: con una llamada por un número que oculta el suyo, o por un correo que usted comparta.
   - EN: You decide how the business you pick reaches you. It can call through a number that hides yours, or use an email you share.
   - Problem: "se comunicará" lacks "con usted"; the sentence feels unfinished.
   - New: **Usted decide cómo se comunica con usted el negocio que elija: puede llamarle por un número que oculta el suyo, o escribirle a un correo que usted comparta.**
6. **about** (who runs it)
   - ES: El dueño de Laftly LLC es quien la dirige. Si usted pide ayuda, también es quien le responde.
   - EN: Laftly LLC is run by its owner. Ask for help, and that's who answers.
   - Problem: two "es quien" constructions; flat where the English is personal.
   - New: **A Laftly LLC la dirige su dueño. Y si usted pide ayuda, el dueño es quien le contesta.**
7. **business** (intro)
   - ES: El propietario de una casa nos dice qué hay que hacer.
   - EN: A homeowner tells us what needs doing.
   - Problem: literal and stiff; the rest of the site says "qué necesita su casa".
   - New: **Un propietario nos cuenta qué necesita su casa.**
8. **about** (lafting)
   - ES: Cada tronco se corta para asentarse sobre el de abajo, y se traban en las esquinas.
   - EN: Each log is cut to sit on the one below, and they lock at the corners.
   - Problem: singular subject, plural verb.
   - New: **Cada tronco se corta para asentarse sobre el de abajo, y todos se traban en las esquinas.**

The home page's Spanish also sits in the copy list inside index.html (likewise for the other pages), so change the shared source, not only the .es file.

## Meaning differences from the English
- index step 2: who has 24 hours is unclear (line 1).
- how-it-works and about: "rank" became "clasifica" (lines 3 and 4).
- business: "a number that hides theirs" became "un número de Laftly que oculta el número real". Adds "de Laftly", which the page says elsewhere in both languages. Harmless.
- No other differences found. Fees, hours, deadlines, refund steps, the 180-day rule, privacy conditions and "not every business answers" all match.
- None of the listed banned words, and no em dashes, appear in the Spanish pages.

## For the native human reviewer (not counted as fixes)
- "Tarifa por presentarle al cliente" is consistent and clear to a business. On homeowner pages it calls the reader "el cliente" mid-sentence, which is slightly odd. It is a site-wide term, so I would not change it on my say alone.
- "Tarjeta de trabajo" (job card): ask whether it brings a work permit to mind for this audience. "Ficha del trabajo" is the alternative.
