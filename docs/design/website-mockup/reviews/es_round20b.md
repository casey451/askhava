# Spanish copy review, round 20b (fresh reader)

Scope: visible text on the four Spanish pages, plus alt/aria text and script-shown text (hero story, captions, form errors, notices), read against the English. Text only; nothing was viewed in a browser, so line breaks and fit of the replacements are unchecked. No site file was changed. This review does not replace a native human reviewer.

## Scores
| Page | Score | Reason |
|---|---|---|
| index | 9.1 | Warm, short and natural; held back by "lugares de pago", which misreads, and "Dirección: Oculto". |
| how-it-works | 9.1 | Clear and easy to follow; one tangled privacy line and the stiff "servicio de solicitud de cotizaciones". |
| business | 8.8 | Complete and exact, but the densest page: "lugares de pago", "el de él" and a few headings and labels read as translated. |
| about | 9.0 | The headline is excellent; "elección" appears with no explanation and the self-description is stiff. |

None reaches 9.5 yet. No outright grammar errors apart from the "Oculto" agreement; the rest is phrasing.

## Lines to replace (most damaging first)
| # | Page | Exact Spanish | English | Problem | Exact replacement |
|---|---|---|---|---|---|
| 1 | index (biz.lede) | sin rondas de ofertas y sin lugares de pago. | no bidding rounds, no paid placement. | "Lugares de pago" normally means places where you go to pay. The point is lost. | sin rondas de ofertas y sin pagar por aparecer primero. |
| 1 | business (bz.pickdef) | Sin rondas de ofertas y sin lugares de pago. | No bidding rounds, no paid placement. | Same. | Sin rondas de ofertas y sin pagar por aparecer primero. |
| 2 | about | El negocio paga solo por una elección que confirma. | A business pays only for a pick it confirms. | "Elección" is defined on index and business, not here; it reads as jargon. | El negocio paga solo si un propietario lo elige y el negocio confirma. |
| 3 | business (bz.reach) | usted llama al propietario por un número que oculta el de él, o usa un correo que el propietario comparta. | you call the homeowner through a number that hides theirs, or use an email they share. | "El de él" is clumsy and assumes a man. | usted llama al propietario por un número de Laftly que oculta el número real, o usa un correo que el propietario comparta. |
| 4 | how-it-works | Usted decide cómo se comunica con usted el negocio que elija. Puede llamarle por un número que oculta el suyo, o usar un correo que usted comparta. | You decide how the business you pick reaches you. It can call through a number that hides yours, or use an email you share. | "Usted... con usted", and "Puede llamarle" first reads as the homeowner calling. | Usted decide cómo se comunicará el negocio que elija: con una llamada por un número que oculta el suyo, o por un correo que usted comparta. |
| 5 | index (priv.hid, 3 uses) | Oculto | Hidden | Wrong gender beside "Dirección". The business page already says "No se muestra". | No se muestra |
| 6 | about (ab.why), how-it-works | Laftly es un servicio de solicitud de cotizaciones | Laftly is a quote-request service | Stacked nouns; the most translated-sounding phrase on the site. Skip if counsel fixed this wording. | Laftly es un servicio para pedir cotizaciones |
| 6 | about (meta descriptions) | Laftly es un servicio de solicitud de cotizaciones fundado en 2027. | Laftly is a quote-request service founded in 2027. | Same; year untouched. | Laftly es un servicio para pedir cotizaciones fundado en 2027. |
| 7 | business (h1) | Pague solo si lo eligen y confirma. | Pay only for a pick you confirm. | Jumps from "they" to an unnamed subject; index already has the clear version. | Pague solo si lo eligen y usted confirma. |
| 8 | business (bz.pay2) | Si se le pasa, la elección se cancela: sin tarifa, y el propietario vuelve a sus otras cotizaciones. | Miss it and the pick lapses: no fee, and the homeowner returns to their other quotes. | "Se cancela" suggests someone cancels it; it expires. "Sin tarifa" is clipped. | Si se le pasa, la elección vence: usted no paga tarifa, y el propietario vuelve a sus otras cotizaciones. |
| 9 | business (bz.pay5) | agregue una segunda dirección que alguien sí revise. | add a second address someone watches. | "Dirección" can read as a street address. | agregue un segundo correo que alguien revise seguido. |
| 10 | business | Cuándo debe la tarifa | When you owe it | Can start to read as "when the fee should...". | Cuándo se debe la tarifa |
| 11 | how-it-works | Si nada le convence, no elija ninguna. | If nothing fits, pick no one. | "Ninguna" has no nearby noun; the sentence before is about "el negocio". | Si nada le convence, no tiene que elegir. |

## Meaning differences
- about (who.help): English says the owner also **reads** any message the system flags. Spanish says the system **sends** it to the owner ("también se lo envía al dueño"). Align one with the other. Listed, not rewritten, because it sits in the text-help paragraph.
- business (bz.pay2): "lapses" became "se cancela" (row 8).
- No other difference in facts or conditions found: fees, the $75 cap, 24 hours, 30 minutes and the urgent exception, 4 business hours / 60 minutes, two calls 3 hours apart within 72 hours, 180 days, 90 days, 2 and 4 days all match.

## Inconsistent terms
- Hidden details: "Oculto" (index) / "No se muestra" (business). Use "No se muestra".
- Headline: "y usted confirma" (index) / "y confirma" (business). Use the first.
- "Elegir" everywhere, but "escoge su cotización" in the definition of "elección". Acceptable, as it avoids a circular definition.
- "Lo que se mantiene privado" (index) / "Lo que sigue siendo privado" (how-it-works), same English heading. Prefer the first.
- "Tarjeta de trabajo" is consistent, but some US readers may think of a work-permit card. "Ficha del trabajo" avoids that. A judgment call for the native reviewer; if adopted, change it everywhere, including the aria labels.

## Concerns only (no rewrite)
- "Tarifa por presentarle al cliente": understandable, though "le" can briefly seem to mean Laftly. It is the fee term, so ask the native reviewer or counsel.
- "Transmite esta solicitud" (business disclaimer) is stiffer than "Pasa la solicitud" in the footer.
- "Envíe AYUDA": confirm the system accepts AYUDA as well as HELP.
- "Fundada en 2027" / "fundado en 2027" is a future year as of this review; true only once that date arrives.
- Launch offer: matches the English; "la apertura de su oficio en Laftly" is slightly formal but clear.
- Placeholder notice "Esta página se diseña después." is awkward; it should be gone before launch.

## Keep as is
"Sin llamar a medio mundo. Sin pagar por un quizás."; "dígalo como se lo diría a un vecino"; "Las reglas que no se negocian"; "Siempre hay algo que arreglar. Dígalo una vez."; "Vea primero el trabajo. Decida después."
