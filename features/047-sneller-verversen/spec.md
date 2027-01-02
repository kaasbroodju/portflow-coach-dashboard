# 047 – Sneller verversen: alleen ophalen wat veranderd is

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-01

## Doel

Als **coach** of **gildemeester** wil ik met Verversen snel de nieuwste evaluaties zien, zonder dat het dashboard elke keer het hele portfolio van iedere student opnieuw ophaalt.

Nu haalt elke ronde van [spec 005](../005-gegevens-ophalen/spec.md) per student en per portfolio alle doelen, de feedback items van de tien vaardigheden, de verzoekenlijst en de ontvangers van elk open verzoek op ([spec 046](../046-ingediend-bij-collega/spec.md), F10–F11). Dat zijn er ruim 20 per portfolio, ook als er niets is veranderd. Deze spec laat het dashboard eerst goedkoop controleren of er bij een student iets veranderd is, en alleen dan alles ophalen.

Gebaseerd op het werk van Morris in [pull request #2](https://github.com/petersnoek-hu/portflow-coach-dashboard/pull/2) (daar spec 042, gebouwd op een oudere main). Ten opzichte van die versie is de controle uitgebreid met de verzoekenlijst, omdat spec 046 daarvan afhangt, en is zijn F5 (statussen apart bijwerken) vervallen. De gildekleuren uit dezelfde pull request horen niet bij deze spec.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Evaluatie, zelfevaluatie, evaluatieverzoek, beoordelaar ([begrippen.md](../../docs/begrippen.md))
- Ophaalronde, Verversen ([spec 005](../005-gegevens-ophalen/spec.md), [spec 041](../041-verversen-contextueel/spec.md), [architectuur.md](../../docs/architectuur.md#verversen))

## Gekozen aanpak

**Vingerafdruk per portfolio.** Na elke volledige ophaalronde van een student bewaart het dashboard per portfolio een vingerafdruk (hash) van twee lijsten uit Portflow:

1. de **reviewlijst** (`GET /portfolios/{id}/progress-review/reviews`): per ingediende review `id` en `updated_at`. Hierdoor valt ook een niveau op dat na het indienen is aangepast, of een review die is verwijderd;
2. de **verzoekenlijst** (`GET /portfolios/{id}/progress-review/requests`, [API §4.12](../../docs/portflow-API-reverse-engineer.md)): per verzoek `id`, `updated_at` en de vier aantallen uitnodigingen (`not_started`, `in_progress`, `submitted`, `denied`). Hierdoor valt op dat een nieuw verzoek is verstuurd, of dat een beoordelaar (jij of een collega) is begonnen, heeft geweigerd of heeft ingediend.

Is bij de volgende ronde de vingerafdruk van elk portfolio van een student gelijk, dan is er sinds het vorige ophalen niets veranderd en wordt de student overgeslagen. De klok van de computer wordt niet vergeleken met die van Portflow; tijdzones en een afwijkende klok maken dus niet uit.

Gekozen door de gebruiker (2026-12-01), na de analyse van pull request #2:
- de controle gebruikt reviews **én** verzoeken (2 aanroepen per portfolio), niet alleen de reviews;
- Shift+klik haalt alles volledig op;
- de knop toont "Controleren…" en "· N nieuw" zoals Morris het bouwde (spec 041, F8 wordt daarvoor aangepast);
- drie losse verbeteringen uit de pull request gaan mee: stoppen bij een korte pagina, twee indexen en het doordraaiende icoon.

## Functionele eisen

- [x] **F1 – Alleen veranderde studenten.** Bij Verversen vraagt het dashboard voor elke student van de ronde ([spec 041](../041-verversen-contextueel/spec.md): die van het scherm, of iedereen) per portfolio eerst de reviewlijst en de verzoekenlijst op. Is de vingerafdruk van elk portfolio van de student gelijk aan die van zijn vorige volledige ophaalronde, dan worden zijn doelen, feedback items en ontvangers van verzoeken **niet** opgehaald en blijven zijn gegevens staan. Anders wordt de student volledig opgehaald zoals in spec 005 (F4: vervangen, niet aanvullen).
  - *Acceptatie:* 13 studenten, bij 1 is een review aangepast → voor 12 studenten alleen de twee lijsten per portfolio, voor 1 student de volledige ronde.
  - *Acceptatie:* een student zonder vingerafdruk (nog nooit opgehaald, net opnieuw gekoppeld, of de eerste ronde na deze update) wordt altijd volledig opgehaald.
  - *Acceptatie:* een review is verwijderd → de student wordt volledig opgehaald en de evaluatie verdwijnt.
  - *Acceptatie:* een student heeft een nieuw portfolio gedeeld → de student wordt volledig opgehaald.
- [x] **F2 – Ook wijzigingen bij een collega.** Een verandering in de verzoekenlijst zonder nieuwe review (een collega begint aan een verzoek of weigert het, de student verstuurt een nieuw verzoek) geldt ook als een wijziging. Zo blijven de status van een verzoek en de namen bij "ingediend bij collega" ([spec 046](../046-ingediend-bij-collega/spec.md), F10–F11) kloppen.
  - *Acceptatie:* een verzoek aan een collega gaat van *niet begonnen* naar *geweigerd* → na Verversen staat er geen paarse `?` meer.
  - *Acceptatie:* een verzoek aan jou en een collega; jij hebt ingediend, de collega nog niet → het verzoek blijft open (paars, met de naam van de collega), ook bij een ronde waarin de student is overgeslagen.
- [x] **F3 – Bij twijfel volledig.** Geeft een van de twee lijsten een fout of een onverwachte vorm, dan wordt de student volledig opgehaald; een student wordt nooit overgeslagen op basis van onvolledige informatie. Een `401` stopt de ronde, zoals in spec 005, F11. Mislukt het volledig ophalen, dan wordt de vingerafdruk gewist, zodat de volgende ronde de student opnieuw volledig ophaalt.
  - *Acceptatie:* de reviewlijst geeft `500` → de student wordt toch volledig opgehaald.
- [x] **F4 – Alles verversen met Shift+klik.** **Shift+klik** op Verversen haalt dezelfde studenten als een gewone ronde volledig op, ook als er niets veranderd is (op een pagina met studenten dus de studenten van het scherm; elders iedereen). De hovertekst van de knop wordt: "Evaluaties ophalen uit Portflow · Shift+klik: alles opnieuw ophalen".
  - *Acceptatie:* na Shift+klik zijn voor elke student van het scherm de doelen en feedback items opgehaald, ook als er niets veranderd is.
- [x] **F5 – Gecontroleerd is bijgewerkt.** Een overgeslagen student krijgt hetzelfde ophaalmoment (`students.fetched_at`) als een volledig opgehaalde student: zijn gegevens zijn op dat moment gecontroleerd en actueel. Zo blijft [spec 041](../041-verversen-contextueel/spec.md), F9–F10 ("nog niet opgehaald") kloppen en haalt een volgende ronde zo'n student niet steeds opnieuw erbij.
  - *Acceptatie:* een verzoek aan jou zonder zelfevaluatie per vaardigheid; de student wordt bij Verversen overgeslagen → in Te beoordelen staat "geen zelfevaluatie", niet "nog niet opgehaald".
- [x] **F6 – Voortgang en uitkomst op de knop.** Wijzigt [spec 041](../041-verversen-contextueel/spec.md), F8. Zonder Shift+klik staat er tijdens de ronde **"Controleren… 12 van 30"** (een overgeslagen student telt mee als gedaan) en na afloop **"Bijgewerkt om 10:47 · 3 nieuw"**: het aantal studenten dat volledig is opgehaald omdat er iets veranderd was (mislukte studenten niet meegeteld). Was er niets veranderd: **"Bijgewerkt om 10:47 · niets nieuw"**. Na Shift+klik blijft het zoals in spec 041, F8: "Ophalen… 4 van 30 studenten", daarna "Bijgewerkt om …" zonder aantal. Het aantal staat niet in de hovertekst; de melding over mislukte studenten blijft zoals hij is.
  - *Acceptatie:* een ronde met 30 studenten waarvan 3 veranderd → tijdens de ronde "Controleren… n van 30", daarna "Bijgewerkt om … · 3 nieuw".
- [x] **F7 – Draaiend icoon.** Tijdens een ronde draait het icoon van Verversen **tegen de klok in** (dezelfde kant op als de pijlen) met een CSS-animatie die aan staat zolang de knop `aria-busy="true"` heeft. De statusupdates passen alleen dit attribuut, de hovertekst en de tekst van de knop aan, zodat het icoon doordraait in plaats van bij elke update opnieuw te beginnen.
- [x] **F8 – Voortgangsbalk** *(alleen Rust; toegevoegd 2027-01-02 op verzoek van de gebruiker)*. De knop heeft een vaste breedte en toont tijdens een ronde een balk in twee stappen: controleren en ophalen, elk de helft. Een student zonder nieuws hoeft niet te worden opgehaald, dus dat deel telt meteen mee. De balk loopt daardoor nooit terug.
  - *Acceptatie:* gegeven 32 studenten van wie 16 iets nieuws hebben, dan staat de balk na het controleren op 75%.
  - Tekst: "Controleren… 12 van 32", daarna "Ophalen… 3 van 16". Dit vervangt in Rust de teksten tijdens de ronde uit F6, ook bij Shift+klik.
  - Tijdens de ronde volgen de studenten op de pagina hooguit eens per 3 seconden, en alles aan het eind, zodat de pijl (F7) niet hapert.
  - *Acceptatie:* tijdens een ronde met 30 studenten draait het icoon zonder te haperen terwijl de teller oploopt.

### Buiten scope

- Een vaste houdbaarheid (TTL) per student, zoals 30 minuten in het zijproject P2M.
- Per doel of per vaardigheid ophalen wat veranderd is: bij een wijziging wordt de hele student opgehaald.
- Automatisch verversen terwijl de app openstaat (blijft buiten scope, zoals in spec 005).
- Bewijsstukken en bestanden (spec 034, 038): die worden al apart en per student opgehaald.
- De gildekleuren uit pull request #2 (een eigen spec).
- Het apart laden van de Ollama-status in Instellingen en de Windows-uitleg in de README uit pull request #2 (los over te nemen).

## Schermen

Geen nieuw scherm en geen nieuwe knop. Alleen de knop Verversen in de bovenbalk ([spec 005](../005-gegevens-ophalen/spec.md), [spec 041](../041-verversen-contextueel/spec.md)) verandert: Shift+klik, de hovertekst, de teksten van F6 en het icoon van F7.

## Data

- **Bron:** `GET /portfolios/{id}/progress-review/reviews` (nieuw voor het dashboard; live onderzocht door Morris op 2026-11-23) en `GET /portfolios/{id}/progress-review/requests` (al in gebruik sinds spec 046). Daarnaast dezelfde endpoints als spec 005 en 046.
- **Benodigde velden:** per review `id` en `updated_at`; per verzoek `id`, `updated_at` en de vier `*_invitations_count`.
- **Bewaard:** alleen een vingerafdruk (hash) per portfolio, geen namen of teksten uit deze lijsten.
- **Verversen:** handmatig (knop), zoals nu.
- **Privacy:** geen nieuwe gegevens die getoond of bewaard worden; alles blijft lokaal.

## Technische eisen

- Alle Portflow-aanroepen blijven in `portflow_api.py`. Het reviews-endpoint komt in het API-document als **§4.15**; de regel "niet getest" over `…/progress-review/reviews` onder §4.14 wordt daarbij aangepast.
- Het besluit "overslaan of volledig ophalen" staat op één plek en heeft tests.
- Aan het begin van de ronde worden de lijsten van alle studenten tegelijk gecontroleerd (hooguit 8 tegelijk, zoals nu); daarna worden ongewijzigde studenten direct overgeslagen.
- Bij volledig ophalen wordt de verzoekenlijst van de controle hergebruikt; die wordt niet nog een keer opgehaald.
- De vingerafdruk komt in een nieuwe kolom van `student_portfolios`, die bij het starten wordt toegevoegd aan een bestaande database. De eerste ronde na de update haalt dus iedereen volledig op.
- **Stoppen bij een korte pagina:** `get_all_pages` stopt bij een pagina met minder dan 50 items, in plaats van nog een lege pagina op te vragen. Dat geldt alleen voor endpoints waarvan live is nagekeken dat ze zich aan `per_page` houden; Morris deed dat voor `goals`, `feedback-items`, `invitations/received`, `collections` en `progress-review/reviews`. `progress-review/requests` en `collections/{id}/evidence` worden vóór het bouwen live nagekeken (alleen lezen); een endpoint dat niet klopt, blijft doorbladeren tot een lege pagina. `shared-with-me` blijft zoals het is. Vastleggen in het API-document, §3.
- **Indexen** op `evaluations(student_id)` en `evaluations(review_request_id)`.
- Tests met een nagebootste Portflow die het aantal aanroepen tellen.
- Morris' code en tests uit pull request #2 zijn het uitgangspunt; die worden ingepast in de huidige `_run` en `_fetch_student` (spec 041, F9 en spec 046, F10–F11).
- Bij het bouwen: spec 041, F8 aanpassen (verwijzing naar F6 hier), spec 005 en `docs/architectuur.md#verversen` een regel geven, pull request #2 laten verwijzen naar deze spec.

## Open vragen

- [x] **Controle:** reviews én verzoeken (gekozen 2026-12-01), niet alleen reviews zoals in pull request #2.
- [x] **Alles ophalen:** Shift+klik (gekozen 2026-12-01).
- [x] **Knoptekst:** "Controleren…" en "· N nieuw" zoals Morris (gekozen 2026-12-01); spec 041, F8 wordt aangepast.
- [x] **Extra's:** stoppen bij een korte pagina, indexen en het doordraaiende icoon gaan mee (gekozen 2026-12-01).
- [x] **Overgeslagen student en `fetched_at`:** bijwerken (F5), zodat spec 041, F9–F10 blijven kloppen.

## Logboek

- 2026-12-01 – spec aangemaakt op basis van pull request #2 van Morris (daar spec 042, inmiddels bezet door het AI-logboek). Na analyse: Morris' controle ziet alleen ingediende reviews en zijn F5 overschrijft de status uit spec 046; daarom de verzoekenlijst in de vingerafdruk en F5 vervallen. Keuzes van de gebruiker vastgelegd (zie Open vragen); status uitgewerkt
- 2026-12-01 – live nagekeken (alleen lezen): `progress-review/requests` en `collections/{id}/evidence` houden zich aan `per_page` (1, 2 en 50 gaven precies zoveel items), dus stoppen bij een korte pagina geldt voor alle endpoints van `get_all_pages`
- 2026-12-01 – gebouwd: `portflow_api.reviews` en stoppen bij een korte pagina; vingerafdruk in `student_portfolios.signature` (`portflow_fetch.portfolio_signature`), besluit in `portflow_fetch.is_unchanged`; controle van alle portfolio's tegelijk in `Fetcher._check`, die de verzoekenlijst doorgeeft aan het volledig ophalen; `_mark_checked` (F5); Shift+klik in `app.js` en `full=1` in de route; teksten in `Fetcher.status`; icoon via `aria-busy` (`updateRefresh` in `app.js`). Indexen op `evaluations`. Tests in `tests/test_faster_refresh.py` (nagebootste Portflow die aanroepen telt); bestaande tests die twee rondes zonder wijziging deden, gebruiken nu Shift+klik of controleren de reviewlijst. Hele suite groen (766 tests)
- 2026-12-01 – in de ontwikkelversie geprobeerd met een kopie van de database (30 studenten, verder niets gewijzigd): de eerste ronde haalde iedereen volledig op ("· 30 nieuw", ruim 40 s), de tweede ronde duurde 11 s ("· niets nieuw"), Shift+klik haalde weer alles op en toonde geen aantal. Het icoon draait tijdens de ronde en wordt niet vervangen. Van die 11 s gaat ongeveer 6 s op aan het ophalen van de gedeelde portfolio's en de verzoeken aan jou (spec 015, 030); dat valt buiten deze spec. F2 alleen met tests nagekeken, niet met een echt verzoek aan een collega. Door de gebruiker nog niet bekeken
- 2026-12-01 – door de gebruiker bekeken in de ontwikkelversie: werkt. Status klaar
- 2027-01-02 – F8 gebouwd in Rust. Het haperen van de pijl gemeten met 62 verzonnen studenten: elke stap hield het tekenen ongeveer 150 ms op, nu vrijwel niet meer
- 2027-01-02 – zijbalk en gebruikersmenu lezen hun instellingen niet meer bij elk getekend beeld uit de database (F7, F8)
