# 046 – Ingediend bij mij of bij een collega

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-03

## Doel

Als **coach** of **gildemeester** wil ik in één oogopslag zien welke openstaande evaluaties (`?`) bij **mij** zijn ingediend en welke bij een **collega**, zodat ik weet welke ik zelf moet oppakken en welke bij een ander liggen.

Nu krijgt elke cel met een openstaande evaluatie dezelfde blauwe achtergrond ([spec 001](../001-studentenoverzicht/spec.md), F7). Voortaan:

- **ingediend bij mij** = blauwe achtergrond (zoals nu);
- **ingediend bij een collega** = paarse achtergrond.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil: "bij mij" betekent dat het verzoek aan de gebruiker is gericht, ongeacht zijn rol.

## Betrokken begrippen

- Openstaande evaluatie (`?`), eindassessment: [voortgangsregels.md](../../docs/voortgangsregels.md#openstaand)
- Evaluatieverzoek, Te beoordelen: [begrippen.md](../../docs/begrippen.md), [spec 030](../030-te-beoordelen/spec.md)
- Niveaulabels, legenda en kleurschema's: [design-system.md](../../docs/design-system.md#niveaulabels), [spec 001](../001-studentenoverzicht/spec.md) (F7, F23), [spec 044](../044-kleurschema-niveaulabels/spec.md)

## Functionele eisen

- [x] **F1 – Bij wie ingediend.** Een openstaande evaluatie is **bij mij** ingediend als het verzoek (`review_request_id`) voorkomt in de verzoeken aan de gebruiker die "Verversen" ophaalt ([spec 030](../030-te-beoordelen/spec.md), Data), en de gebruiker zijn deel nog niet heeft ingediend of geweigerd (status *niet begonnen* of *in uitvoering*; aangescherpt 2026-11-30 bij F10); anders is hij **bij een collega** ingediend. Dezelfde regel als het label "aan jou" op de studentpagina ([spec 032](../032-studentpagina/spec.md), F4). Zijn de verzoeken aan de gebruiker nog nooit opgehaald, dan geldt elke openstaande evaluatie als "bij mij" (blauw, zoals nu).
  - *Acceptatie:* van twee openstaande verzoeken, één aan de gebruiker en één aan een andere beoordelaar, geldt het eerste als "bij mij" en het tweede als "bij een collega".
- [x] **F2 – Celkleur in de tabellen.** Een cel met een `?` die bij mij is ingediend, blijft blauw. Een cel met een `?` die bij een collega is ingediend, krijgt een **paarse** achtergrond, met paarse tekst en een vette paarse `?` (standaardkleuren onder *Schermen*; aan te passen in Instellingen, F9). Dit geldt voor elke tabel met niveaulabels: Overzicht, de compacte tabel op Evaluaties, de studentpagina en de pagina van één evaluatie (dezelfde markup, [spec 029](../029-tijdlijn-evaluaties/spec.md), F9).
  - *Acceptatie:* in de rij van een student met `1/?` bij OC (verzoek aan de gebruiker) en `?` bij PL (verzoek aan een collega) is de cel OC blauw en de cel PL paars.
- [x] **F3 – Uitleg bij aanwijzen.** De details bij hover van een cel met een `?` zeggen ook bij wie hij is ingediend: "ingediend bij jou" of "ingediend bij een collega".
- [x] **F4 – Legenda en vinkjes boven de tabel.** In de legenda boven de tabel, waar de gebruiker nu al de kleuren aan- en uitzet ([spec 001](../001-studentenoverzicht/spec.md), F23), wordt het item "openstaand" twee items: **"ingediend bij mij"** (blauw) en **"ingediend bij collega"** (paars), elk met een eigen vinkje, standaard aan. Een uitgezet vinkje maakt alleen die cellen wit met zwarte letters; de `?` blijft staan. De keuze wordt bewaard zoals de andere vinkjes, en werkt ook zonder JavaScript (knop "Toepassen"). De legenda toont de kleuren uit Instellingen (F9).
  - *Acceptatie:* met het vinkje "ingediend bij collega" uit zijn de paarse cellen wit, de blauwe blijven blauw; na herladen staat het vinkje nog steeds uit.
- [x] **F5 – Kleurschema's.** In elk kleurschema van [spec 044](../044-kleurschema-niveaulabels/spec.md) dat blauw gebruikt voor ingediend, krijgt "bij een collega" paars: Open-ICT (standaard), HCAI (het vakje van het volgende peilmoment) en het schema dat nu "Geen kleuren, alleen blauw voor ingediend" heet. Dat schema heet voortaan **"Geen kleuren, alleen ingediend gekleurd"**. Het schema "Geen kleuren" blijft zonder kleuren.
- [x] **F6 – Weekgrafiek op Evaluaties.** *Gewijzigd 2026-12-02 op verzoek van de gebruiker: "ingediend bij collega" staat er weer paars in, zoals vóór 2026-11-30 (van 2026-11-30 tot 2026-12-02 stond alleen "bij mij" erin).* De grafiek "Evaluaties per week" ([spec 029](../029-tijdlijn-evaluaties/spec.md), F1) toont per week drie delen in één staaf: **behaald** (groen, onderaan), **ingediend bij collega** (paars) en **ingediend bij mij** (blauw, bovenaan). Het getal boven de staaf is het totaal van alle drie. Bij hover staan de drie aantallen. De legenda wordt "behaald", "ingediend bij collega (?)" en "ingediend bij mij (?)". Het paars is de vette `?` van "ingediend bij collega" gemengd met 45% wit, net als het blauw (standaard `#A58DCB`), en volgt de kleuren uit Instellingen (F9). Alleen deze grafiek op Evaluaties; de studentpagina blijft zoals F7.
  - *Acceptatie:* met in week 4 drie behaalde evaluaties, twee bij de gebruiker en één bij een collega ingediend, staat bij W4 een staaf met 3 groen, 1 paars en 2 blauw, en erboven "6"; de hover noemt "3 behaald, 1 ingediend bij collega, 2 ingediend bij mij".
- [x] **F7 – Tijdlijn op de studentpagina.** *Gewijzigd 2026-12-02 op verzoek van de gebruiker: de paarse blokjes zijn terug, zoals in F6 (van 2026-11-30 tot 2026-12-02 stond alleen "bij mij" erin).* In "Evaluaties per week" van de studentpagina en de pagina van een evaluatie ([spec 032](../032-studentpagina/spec.md), F3; [spec 039](../039-evaluatie-voorbereiden/spec.md)) staat elk ingediend verzoek als blokje: **bij mij** blauw ("BD ?"), **bij een collega** paars ("PL ?"), met in de tip bij wie (F11). Beide tellen mee in het getal boven de kolom. Van onder naar boven: behaald, bij collega, bij mij. De legenda krijgt "ingediend bij collega (?)" erbij. Het paars is dat van de weekgrafiek op Evaluaties (F6). Aan- en uitzetten: [spec 051](../051-weekgrafiek-vinkjes/spec.md).
  - *Acceptatie:* een student met een open verzoek voor OC aan de gebruiker en voor PL aan een collega toont in die week een blauw blokje "OC ?" en een paars blokje "PL ?"; de tip van het paarse noemt de collega.
- [x] **F8 – Wat er meetelt.** Alleen de **weergave** verandert. Een `?` telt, zoals nu, niet mee voor "semester behaald"; de regels in [voortgangsregels.md](../../docs/voortgangsregels.md#openstaand) (geweigerd, nieuwer verzoek, eindassessment) blijven gelijk.
- [x] **F10 – Openstaand bij een collega herkennen** *(toegevoegd 2026-11-30 op verzoek van de gebruiker)*. Tot nu toe toonde het dashboard **nooit** een `?` voor een verzoek aan een collega. Het las `review_request_scored` als "beoordeeld", maar dat veld staat bij elk verzoek op `true`, ook bij een open verzoek ([API §4.5](../../docs/portflow-API-reverse-engineer.md)). Voortaan haalt "Verversen" per portfolio van een student ook de evaluatieverzoeken op (`GET /portfolios/{id}/progress-review/requests`, [API §4.12](../../docs/portflow-API-reverse-engineer.md)) en bepaalt de status van elk verzoek uit de aantallen uitnodigingen:
  - **open** zolang er een uitnodiging *nog niet begonnen* of *in uitvoering* is (ook als een andere beoordelaar al heeft ingediend of geweigerd);
  - **geweigerd** als niets meer openstaat en een beoordelaar heeft geweigerd;
  - anders **afgerond**.
  Deze status gaat voor die uit de verzoeken aan de gebruiker en voor `review_request_scored`. Een `?` staat er alleen bij een **open** verzoek (verder gelden de regels van [voortgangsregels.md](../../docs/voortgangsregels.md#openstaand)). Lukt het ophalen van de verzoeken voor een portfolio niet, dan geldt de status uit de verzoeken aan de gebruiker, en daarna de oude regel; de rest van de student wordt gewoon opgehaald.
  - *Acceptatie:* een verzoek met één uitnodiging *nog niet begonnen* (de collega) en één *ingediend* (de zelfevaluatie), niet aan de gebruiker gericht, geeft na Verversen een paarse `?`. Een verzoek waarin de gebruiker zijn deel heeft ingediend en de collega nog niet, blijft open en wordt paars (F1). Een verzoek dat de collega weigerde, geeft geen `?`.
- [x] **F11 – Bij wie precies** *(toegevoegd 2026-11-30 op verzoek van de gebruiker, open vraag 7)*. Bij een open verzoek haalt "Verversen" ook de ontvangers op (`GET /portfolios/{id}/progress-review/requests/{id}/results`, [API §4.14](../../docs/portflow-API-reverse-engineer.md)): wie nog *niet begonnen* of *in uitvoering* is, zonder de student zelf. De uitleg bij aanwijzen (F3) noemt die namen: "ingediend bij Ruben de Haan", "ingediend bij jou en Ruben de Haan" (de gebruiker als "jou"). Ook in de tip van een blokje op de studentpagina (F7). Zijn de namen niet bekend (ophalen mislukt, of nog niet ververst), dan blijft het "ingediend bij jou" of "ingediend bij een collega". Alleen voor open verzoeken: één aanroep per open verzoek. Met "Namen verbergen" ([spec 033](../033-namen-verbergen/spec.md)) wordt een ontvanger die student is ook verborgen; coaches en gildemeesters houden hun naam, zoals elders.
  - *Acceptatie:* een open verzoek met een collega "Ruben de Haan" (*niet begonnen*) en de zelfevaluatie (*ingediend*) toont bij aanwijzen "ingediend bij Ruben de Haan", in paars.
- [x] **F12 – Ook zonder niveau of met een onafgemaakte zelfevaluatie** *(toegevoegd 2026-12-03, gemeld door Morris)*. Kiest de student bij het indienen geen niveau, of stuurt hij het verzoek al naar de coach terwijl zijn zelfevaluatie nog niet af is, dan geeft Portflow per vaardigheid géén zelfevaluatie en zag het dashboard niet welke vaardigheden op een beoordeling wachten. Bij een open verzoek leest "Verversen" de vaardigheden daarom ook uit het verzoek zelf (`criteria` van [API §4.14](../../docs/portflow-API-reverse-engineer.md), dezelfde aanroep als F11) en bewaart voor elke vaardigheid zonder zelfevaluatie een open zelfevaluatie zonder niveau, met de datum van het verzoek. Die geeft de `?` zoals elke andere ([voortgangsregels](../../docs/voortgangsregels.md#openstaand)) en de vaardigheid in Te beoordelen (in plaats van "geen zelfevaluatie", [spec 041](../041-verversen-contextueel/spec.md), F10). Vult de student later zijn zelfevaluatie in, dan verandert het verzoek en haalt de volgende ronde de echte zelfevaluatie op ([spec 047](../047-sneller-verversen/spec.md)).
  - *Acceptatie:* een open verzoek voor SW waarbij de student geen niveau koos, en een open verzoek voor PL waarvan de zelfevaluatie nog *in uitvoering* is: na Verversen staat bij SW en bij PL een `?`.
- [x] **F9 – Kleuren kiezen in Instellingen.** In Instellingen, in de sectie "Kleuren in de tabellen" ([spec 044](../044-kleurschema-niveaulabels/spec.md), F1), staat onder de keuze van het schema een tabel **"Kleuren voor ingediend"** zoals onder *Schermen*: een rij "ingediend bij mij" en een rij "ingediend bij collega", met per rij een kleurkiezer voor **achtergrond**, **tekst** en **vette `?`**, en een voorbeeldlabel (`1/?`) dat meteen de gekozen kleuren toont. Standaard staan de kleuren uit *Schermen* ingevuld. De gekozen kleuren worden bewaard (per installatie, net als het schema) en gelden meteen overal waar F2, F4, F5, F6 en F7 blauw of paars gebruiken (ook de grafieken), zonder opnieuw te verversen. Een knop **"Standaardkleuren"** zet de zes kleuren terug.
  - *Acceptatie:* de gebruiker kiest bij "ingediend bij collega" een oranje achtergrond en slaat op; op Overzicht, in de legenda en in de weekgrafiek is "ingediend bij collega" daarna oranje. Na "Standaardkleuren" is het weer paars.

### Buiten scope

- De lijst "Te beoordelen" ([spec 030](../030-te-beoordelen/spec.md)): die bevat alleen verzoeken aan de gebruiker.
- Het label "Assessment ingeleverd": dat blijft zoals het is (gekozen 2026-11-30).
- Andere kleuren kiezen (de niveaulabels rood, geel, groen, de peilmomenten van HCAI): alleen de kleuren voor ingediend zijn aan te passen.

## Schermen

Geen nieuw ontwerp; de cellen, de legenda en de grafieken blijven zoals ze zijn, alleen met een tweede kleur voor "ingediend". In Instellingen komt de tabel hieronder, met in elk kleurvak een kleurkiezer (F9).

Standaardkleuren (in de stijl van het blauw van een openstaande evaluatie; ze komen ook in [design-system.md](../../docs/design-system.md#niveaulabels)):

| Ingediend | Achtergrond | Tekst | Vette `?` |
|---|---|---|---|
| bij mij (zoals nu) | `#D6E2F5` | `#2F4F86` | `#1F4A9A` |
| bij een collega | `#E4DAF3` | `#4F3A80` | `#5B2FA0` |

Het paars is iets voller dan het paars van "Assessment ingeleverd" (`#EDE9F6` / `#5A4A8A`), zodat ze niet door elkaar lopen.

## Data

- **Bron:** de verzoeken aan de gebruiker (tabel `received_requests`, [spec 030](../030-te-beoordelen/spec.md)) en de openstaande evaluaties met hun `review_request_id`, al opgehaald met "Verversen". **Nieuw (F10):** per portfolio `GET /portfolios/{id}/progress-review/requests` (gepagineerd, 50 per pagina; meestal één of twee aanroepen per student). De status per verzoek komt in de bestaande kolom `evaluations.review_request_status`; er komt geen tabel bij. **F11:** per open verzoek `GET …/requests/{id}/results`; de namen van de ontvangers die nog moeten beginnen of bezig zijn komen in een nieuwe kolom `evaluations.open_reviewers` (JSON-lijst), bij de zelfevaluaties van dat verzoek, en worden net als de rest per student vervangen.
- **Verversen:** met "Verversen", zoals nu.
- **Bewaard:** de zes gekozen kleuren (F9), in de lokale database (instellingen), naast het kleurschema.
- **Privacy:** nieuw zijn de namen van de ontvangers van een open verzoek (meestal coaches en gildemeesters; soms een student). Ze staan alleen in de lokale database, "Alles verwijderen" wist ze met de evaluaties, en "Namen verbergen" verbergt studenten onder hen.

## Technische eisen

- De kleurkiezer is de kleurkiezer van de browser (`<input type="color">`); geen extra bibliotheek ([architectuur.md](../../docs/architectuur.md)). De server controleert dat een kleur de vorm `#RRGGBB` heeft en valt anders terug op de standaardkleur.
- De gekozen kleuren komen als CSS-variabelen op de pagina, zodat de tabellen, de legenda en de grafieken ze allemaal gebruiken.

- De regel "bij mij of bij een collega" staat op één plek, bij de andere voortgangsregels (`progress.py`), en heeft tests met verzonnen namen.
- De regel komt in [voortgangsregels.md](../../docs/voortgangsregels.md#openstaand), de kleuren in [design-system.md](../../docs/design-system.md#niveaulabels) (ook de tabel met kleurschema's en de weekgrafieken).
- De kleur via een eigen CSS-klasse, zodat de vinkjes van spec 001, F23 en de kleurschema's van spec 044 blijven werken.

## Open vragen

- [x] **1. Ook in de grafieken (F6, F7)?** *Gekozen 2026-11-30: ja, overal.* Alleen de cellen in de tabellen paars, of ook de weekgrafiek op Evaluaties en de blokjes op de studentpagina?
- [x] **2. "Assessment ingeleverd":** *Gekozen 2026-11-30: nee.* Moet dat label (nu al paars) ook onderscheid maken tussen bij mij en bij een collega?
- [x] **3. Nog niet opgehaald (F1):** *Gekozen 2026-11-30: dan alles blauw, zoals nu.*
- [x] **4. Naam van het kleurschema (F5):** *Gekozen 2026-11-30: hernoemen naar "Geen kleuren, alleen ingediend gekleurd".*
- [x] **5. Kleuren:** *Gekozen 2026-11-30: akkoord met het voorgestelde paars;* de gebruiker kan ze aanpassen in Instellingen (F9).
- [x] **6. Knop "Standaardkleuren" (F9):** *Gekozen 2026-11-30: ja.* Een knop die de zes kleuren terugzet naar de standaard.
- [x] **7. Naam van de collega:** *Gekozen 2026-11-30: ja (F11).* `GET /portfolios/{id}/progress-review/requests/{id}/results` geeft per verzoek de ontvangers met hun status, ook een collega die nog niet begonnen is (gevonden 2026-11-30). Wil je bij aanwijzen "ingediend bij <naam>" zien? Dat kost bij Verversen één aanroep per openstaand verzoek aan een collega. *Voorstel:* ja, als vervolg.

## Logboek

- 2026-11-26 – spec aangemaakt op verzoek van de gebruiker: ingediend bij mij blauw, bij een collega paars; open vragen over de grafieken, het label "Assessment ingeleverd", de toestand zonder opgehaalde verzoeken, de naam van het kleurschema en de kleuren
- 2026-11-30 – open vragen 1–5 beantwoord door de gebruiker (alle voorstellen). Toegevoegd op verzoek van de gebruiker: F9, de kleuren voor ingediend aanpassen met kleurkiezers in Instellingen; F4 aangescherpt: "ingediend bij collega" als eigen vinkje in de legenda boven de tabel. Nieuwe open vraag 6 (knop "Standaardkleuren")
- 2026-11-30 – open vraag 6 beantwoord door de gebruiker: ja, een knop "Standaardkleuren"; status uitgewerkt
- 2026-11-30 – gebouwd: `Pending.to_me` en `Pending.kind` met de regel `sent_to_me` in `progress.py`; de verzoeken aan de gebruiker uit `requests_to_review.requests_to_me` (alle statussen; `None` als ze nooit zijn opgehaald). Cellen, HCAI-vakjes en uitleg bij aanwijzen in `_level_cell.html` (klasse `pending-other`), legenda-item en vinkje `pending_other` (`overview.COLOUR_KINDS`, `SCHEMES`), weekgrafiek (`pending_other` in `timeline.week_counts`) en blokjes op de studentpagina (`skill-pending_other`). Kleuren als CSS-variabelen (`--me-bg` … `--other-q`, plus `--me-bar` en `--other-bar` voor de grafieken: de kleur van de `?` met 45% wit); de gekozen kleuren in de instelling `submitted_colours`, op elke pagina via `style` op `<body>` (alleen als ze afwijken van de standaard). Kleurkiezers en de knop "Standaardkleuren" in Instellingen (`/instellingen/kleuren-ingediend`), met een voorbeeld dat meteen meekleurt (app.js). Regel in [voortgangsregels.md](../../docs/voortgangsregels.md#openstaand), kleuren in [design-system.md](../../docs/design-system.md#niveaulabels). Tests in `tests/test_submitted_to.py`; twee bestaande tests aangepast aan de nieuwe legenda en grafiektekst. Nog niet in de browser bekeken
- 2026-11-30 – onderzoek op verzoek van de gebruiker ("ik zie geen enkele student die evaluaties bij een collega heeft ingediend"): `review_request_scored` staat altijd op `true`, dus een open verzoek aan een collega verscheen nooit als `?`. Live (alleen GET) gevonden: `…/progress-review/requests` (status per verzoek) en `…/requests/{id}/results` (ontvangers met naam en status), beschreven in [API §4.12–4.14](../../docs/portflow-API-reverse-engineer.md). F10 toegevoegd en F1 aangescherpt (bij mij alleen zolang het eigen deel nog openstaat)
- 2026-11-30 – F10 gebouwd: `portflow_api.portfolio_requests`, `portflow_fetch.request_status` en per portfolio een statusoverzicht in `Fetcher._fetch_student` (gaat voor de verzoeken aan de gebruiker; een mislukte aanroep valt daarop terug); `requests_to_review.requests_to_me` telt alleen verzoeken met status niet begonnen of in uitvoering. Tests in `tests/test_submitted_to.py` (700 tests slagen). In de browser bekeken met echte gegevens na Verversen: 59 paarse en 16 blauwe cellen, ook bij het voorbeeld van de gebruiker; de kleurkiezers in Instellingen bekeken. Status klaar; open vraag 7 (naam van de collega) is een mogelijk vervolg
- 2026-11-30 – F11 gebouwd: `portflow_api.request_results` en `portflow_fetch.open_reviewers` (alleen voor open verzoeken, parallel in de ophaalronde; een mislukte aanroep laat de namen weg), kolom `evaluations.open_reviewers` (JSON, migratie in `db.py`), `Pending.reviewers` en `Pending.submitted_to` in `progress.py` (de gebruiker als "jou", op naam), gebruikt in `_level_cell.html` en de blokjes van `timeline.student_weeks`; "Namen verbergen" neemt ontvangers mee die niet op de staflijst staan. Tests in `tests/test_submitted_to.py` (706 tests slagen). Met echte gegevens na Verversen: alle 59 paarse cellen noemen een naam, ook het voorbeeld van de gebruiker; de 16 blauwe "ingediend bij jou". Status klaar
- 2026-11-30 – F6 en F7 gewijzigd op verzoek van de gebruiker: "ingediend bij collega" staat niet meer in de grafieken "Evaluaties per week" (Evaluaties, studentpagina, pagina van een evaluatie); niet als staaf of blokje, niet in het totaal, niet in de legenda. Gebouwd in `timeline.week_counts` en `timeline.student_weeks` (alleen `pending.to_me`); de paarse grafiekkleur (`--other-bar`) is weg. Tests aangepast; 706 tests slagen. Status klaar
- 2026-11-30 – bij het samenvoegen met main hernummerd van 045 naar 046: nummer 045 was intussen in gebruik voor de browserkeuze
- 2026-12-02 – F6 gewijzigd op verzoek van de gebruiker: in de grafiek "Evaluaties per week" op Evaluaties staat "ingediend bij collega" weer paars (staafdeel, totaal, hover, legenda). De blokjes op de studentpagina (F7) blijven zonder collega. Status in bouw
- 2026-12-02 – F6 gebouwd: `pending_other` terug in `timeline.week_counts` (telt mee in het totaal), een paars staafdeel `timeline-pending-other` onder het blauwe, in de hover en de legenda van `evaluations.html`; de kleur `--other-bar` (`bar_colour` van de gekozen vette `?`, standaard `#A58DCB`) in `app.css` en `overview.submitted_css`. Tests in `tests/test_submitted_to.py` en `tests/test_timeline.py` aangepast; alle 795 tests slagen. In de browser met je gegevens bekeken: W13 toont 13 behaald, 16 bij collega (paars) en 7 bij mij. Status klaar
- 2026-12-02 – F7 gewijzigd op verzoek van de gebruiker: de paarse blokjes "bij collega" komen terug op de studentpagina en de pagina van één evaluatie. De vinkjes om de soorten aan en uit te zetten staan in [spec 051](../051-weekgrafiek-vinkjes/spec.md). Status uitgewerkt
- 2026-12-02 – F7 gebouwd: `timeline.student_weeks` zet een verzoek aan een collega in `pending_other` (blokje `skill-pending_other`, kleur `--other-bar`), tussen behaald en bij mij; de legenda komt uit `_week_legend.html` (spec 051). Test `test_student_blocks_both`. In de browser bekeken: paarse blokjes "KPM ?", "OC ?" bij een student met verzoeken bij een collega. Status klaar
- 2026-12-03 – F12 toegevoegd en gebouwd na twee meldingen van Morris (geen `?` bij een verzoek zonder niveau, en bij een verzoek waarvan de zelfevaluatie nog niet af is). Live nagekeken (alleen lezen, alleen de vorm): van 30 open verzoeken aan Morris hadden er 4 geen zelfevaluatie per vaardigheid; bij alle 4 stonden de vaardigheden wel in `criteria` van §4.14 (één met een lege `aggregated_scores` na indienen zonder niveau, twee met de zelfevaluatie *in uitvoering*, één waarin de student niet bij de ontvangers stond). `portflow_fetch.request_skills` en `missing_self_rows`; tests in `tests/test_waiting_skills.py`
