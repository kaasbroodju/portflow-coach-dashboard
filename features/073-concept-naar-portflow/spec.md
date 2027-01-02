# 073 – Beoordeling als concept naar Portflow sturen

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-14

## Doel

Als **coach** of **gildemeester** wil ik de beoordeling die ik op de evaluatiepagina heb ingevuld ([spec 055](../055-evaluatie-invullen/spec.md)) met één knop als **concept** in Portflow zetten. In Portflow hoef ik dan alleen nog mijn rol te kiezen en op **Evaluatie indienen** te klikken.

Nu kopieer ik elke toelichting apart (spec 055, F9), plak ik die in Portflow en kies ik daar de niveaus nog een keer. Dat is dubbel werk, en er kunnen fouten in sluipen.

Het **indienen** zelf blijft in Portflow: daar zie ik als laatste wat de student te zien krijgt.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Alleen bij een open verzoek **aan de gebruiker**, net als het invullen (spec 055, F11).

## Betrokken begrippen

- Evaluatieverzoek, beoordeling: [begrippen.md](../../docs/begrippen.md)
- Vaardigheden OC … RE en niveaus `0` … `4`: [vaardigheden-openict.md](../../docs/vaardigheden-openict.md), [voortgangsregels.md](../../docs/voortgangsregels.md)
- Schrijvende Portflow-aanroepen: [API §4.16](../../docs/portflow-API-reverse-engineer.md#416-schrijvende-aanroepen-voor-een-beoordeling-gevonden-en-getest-2026-12-14)

## Functionele eisen

- [x] **F0 – Algemene toelichting.** In het rechterdeel van de evaluatiepagina (spec 055) staat **boven de vaardigheden** een tekstvak **Algemene toelichting**, voor de toelichting bij de hele beoordeling. Het wordt net als de rest als concept bewaard (spec 055, F8) en heeft ook een knop **Kopiëren**. Dit vervangt "Geen algemene toelichting" in spec 055, F6.
  - *Acceptatie:* bij een verzoek met OC en KO staan drie tekstvakken: eerst Algemene toelichting, daarna OC en KO; een getypte algemene toelichting staat er nog na Evaluaties en terug.
- [x] **F1 – Knop "Naar Portflow als concept".** *(Wordt in [spec 074](../074-naar-portflow/spec.md), F1, vervangen door **Verstuur naar Portflow als concept**, met samenvatting.)* **Helemaal onderaan** het rechterdeel (de zijbalk van de evaluatie), onder de laatste vaardigheid, staat een knop **Naar Portflow als concept**. De knop staat er alleen als het verzoek open is en aan de gebruiker gericht is. Zonder geldige Portflow-verbinding kun je er niet op klikken, en er staat bij waarom.
  - *Acceptatie:* een open verzoek aan mij toont de knop; een verzoek aan een collega of een beoordeeld verzoek toont hem niet.
- [ ] **F2 – Starten als dat nodig is.** Staat de uitnodiging in Portflow nog op "niet begonnen", dan start het dashboard de beoordeling eerst. Bij de student verandert de status dan in "in uitvoering".
  - *Acceptatie:* een verzoek dat op "niet begonnen" stond, staat na het versturen in Portflow op "in uitvoering".
- [x] **F3 – Niveau en toelichting per vaardigheid.** Voor elke vaardigheid in het concept zet het dashboard het gekozen niveau en de toelichting in de beoordeling in Portflow. De tekst wordt HTML: elke alinea een `<p>`, en tekens als `<` en `&` blijven gewone tekst. Een vaardigheid zonder niveau en zonder tekst blijft in Portflow zoals hij was.
  De algemene toelichting (F0) gaat op dezelfde manier naar de toelichting bij de hele beoordeling in Portflow; is hij leeg, dan blijft die in Portflow zoals hij was.
  - *Acceptatie:* concept OC niveau 2 met "Goed overzicht." → in Portflow staat bij Overzicht creëren niveau 2 met de tekst "Goed overzicht.".
- [x] **F4 – Niets anders wissen.** Wat het dashboard niet invult (subcriteria, een lege algemene toelichting, vaardigheden die niet in het concept staan), stuurt het ongewijzigd terug zoals het in Portflow stond.
  - *Acceptatie:* een beoordeling met een toelichting bij een subcriterium heeft die toelichting na het versturen nog steeds.
- [ ] **F5 – Niet indienen bij versturen als concept.** *(Gewijzigd op 2026-12-14: indienen is toegestaan, maar alleen via **Indienen in Portflow (definitief)** in [spec 074](../074-naar-portflow/spec.md), F6.)* Versturen als concept dient de beoordeling niet in. Na het versturen staat er: "Staat als concept in Portflow. Kies daar je rol en dien de evaluatie in.", met een knop **Openen in Portflow (via Canvas)** (F9).
  - *Acceptatie:* na het versturen is de status van het verzoek in Portflow "in uitvoering", niet "ingediend", en in Portflow staat de ingevulde beoordeling.
- [x] **F6 – Leeg overzetten, gevuld vragen.** Vóór het schrijven leest het dashboard de beoordeling in Portflow. Een veld dat daar **leeg** is (geen niveau en geen tekst bij een vaardigheid; geen algemene toelichting), vult het zonder te vragen. Staat er **al iets**, dan toont het dashboard per veld wat er in Portflow staat en wat er komt, en vraagt het of dat overschreven mag worden. Kies je nee, dan blijft dat veld in Portflow ongewijzigd en worden de andere velden wel verstuurd. Onder de knop staat altijd dat je de beoordeling niet tegelijk in Portflow open moet hebben, omdat Portflow anders je tekst kan overschrijven. Wat al in Portflow staat, is standaard niet aangevinkt.
  - *Acceptatie:* in Portflow staat al tekst bij OC en KO is leeg → het dashboard vraagt alleen naar OC; zeg je nee, dan heeft KO daarna je tekst en OC de oude.
- [x] **F7 – Concept blijft, met datum.** Na het versturen blijft het concept in het dashboard bewaard. Onder het concept, onderaan de zijbalk, staat na een witregel "Verstuurd naar Portflow op: <datum en tijd>" (bijvoorbeeld "Verstuurd naar Portflow op: 14 december 2026, 15:42"). Bij opnieuw versturen wordt die datum bijgewerkt. Het tijdstip wordt lokaal bewaard bij het concept.
  - *Acceptatie:* na versturen, naar Evaluaties en terug: het concept staat er nog, met daaronder "Verstuurd naar Portflow op: …" met het tijdstip van versturen.
- [x] **F8 – Fouten.** Lukt het versturen niet (verbinding verlopen, Portflow geeft een fout, de API is veranderd), dan meldt het dashboard dat in gewone taal. Het concept in het dashboard blijft bewaard, en **Kopiëren** (spec 055, F9) blijft werken.
  - *Acceptatie:* met een verlopen token staat er "Verbinding met Portflow verlopen, log opnieuw in" en het concept staat er nog.
- [ ] **F9 – Altijd een link naar Portflow, via Canvas.** Onderaan de zijbalk staat, ook vóór het versturen, de link **Openen in Portflow (via Canvas)**. Hij opent de Portflow-tool in Canvas (het Canvas-adres uit de instellingen van de Portflow-verbinding) in een **nieuw tabblad**; het dashboard blijft staan. Portflow begint daar op je eigen portfolio: direct naar de evaluatie kan niet (zie Data). Daarom staat erbij dat je de evaluatie onder Interacties vindt. Na het versturen (F5) staat dezelfde link in de melding. Gevraagd door de gebruiker op 2026-12-14.
  - *Acceptatie:* een klik op de link opent een nieuw tabblad met Portflow in Canvas; het tabblad met het dashboard blijft op de evaluatiepagina.

### Buiten scope

- Indienen in Portflow: niet in deze functie. Dat kan sinds 2026-12-14 via [spec 074](../074-naar-portflow/spec.md), F6, na een samenvatting en bevestiging.
- Een rol kiezen: dat gebeurt bij het indienen in Portflow.
- Vermeldingen ("@bestand") omzetten naar klikbare vermeldingen in Portflow; die worden gewone tekst.
- Subcriteria (beroepstaken) invullen.
- Zelfevaluaties, opmerkingen of bewijsstukken naar Portflow sturen.

## Schermen

Schets (nog geen ontwerp in `design/`): het rechterdeel van de evaluatiepagina (spec 055).

```
│ Jouw beoordeling                 │
│ Algemene toelichting             │
│ ┌──────────────────────────────┐ │
│ │                              │ │
│ └───────────────────[Kopiëren]─┘ │
│ OC Overzicht creëren · vraagt 2  │
│ …                                │
│ ┌──────────────────────────────┐ │
│ │ [Naar Portflow als concept]  │ │
│ │ Je dient zelf in, in Portflow│ │
│ └──────────────────────────────┘ │
│ na versturen:                    │
│ ✓ Staat als concept in Portflow. │
│   Kies daar je rol en dien de    │
│   evaluatie in.                  │
│   [Openen in Portflow]           │
│                                  │
│ Verstuurd naar Portflow op:      │
│ 14 december 2026, 15:42          │
```

Gedrag:

- Tijdens het versturen: de knop toont "Bezig…" en je kunt er niet nog eens op klikken.
- Na het versturen haalt het dashboard deze student opnieuw op (zoals Verversen, spec 041), zodat de status klopt.
- De uitleg boven het rechterdeel ("er gaat niets naar Portflow") verandert: je kunt kopiëren of als concept naar Portflow sturen; indienen doe je in Portflow.

## Data

- **Bron:** Portflow API, [§4.16](../../docs/portflow-API-reverse-engineer.md#416-schrijvende-aanroepen-voor-een-beoordeling-gevonden-en-getest-2026-12-14): `POST …/invitations/{id}/start-review`, `GET …/reviews/{id}`, `PUT …/reviews/{id}`. **Niet** `…/submit`.
- **Benodigde velden:** het `id` van de uitnodiging uit `invitations/received` (§4.6). Dat bewaart het dashboard nu niet (`received_requests`), dus er komt een kolom `invitation_id` bij. Verder het `review_id` (uit de respons van start-review of uit §4.13), `criterion_evaluations` en `criteria[].goal_id` van de review, en de `level_set` per doel.
- **Koppelingen:** vaardigheid ↔ doel via de naam (zoals nu, API §9.1), niveau `0` … `4` ↔ `level_set` via het label ("Startniveau" = 0).
- **Lokaal:** de algemene toelichting (F0) en het tijdstip van versturen (F7) bij het concept in `review_drafts` (of een kleine tabel ernaast); "Alles verwijderen" wist ze.
- **Link naar Portflow (F9):** alleen via Canvas. Getest op 2026-12-14: de directe link naar de beoordeling (API §4.16) werkt alleen met een losse Portflow-sessie in de browser, niet met de sessie binnen Canvas. Een Canvas-launch met `launch_url` naar een andere pagina weigert Portflow ("Invalid openid connect request"); met `launch_url` naar `/lti/launches` plus parameters start Portflow wel, maar op het eigen portfolio.
- **Verversen:** alleen op de knop.
- **Privacy:** het dashboard stuurt alleen wat de gebruiker zelf heeft ingevuld, met het eigen token van de gebruiker, naar het portfolio van die student. Er wordt niets gelogd met tekst van de beoordeling erin.

## Technische eisen

- Dit verandert de beslissing "alleen lezen" in [architectuur.md](../../docs/architectuur.md#portflow-api) (gekozen door de gebruiker op 2026-12-14; geen toestemming van HU of Drieam nodig). Pas die bij het bouwen aan: lezen met `GET`, en als enige uitzondering het starten en opslaan van een eigen beoordeling. Nooit verwijderen of weigeren. Zet de keuze ook in de tabel met beslissingen. *(Indienen is sinds 2026-12-14 toegestaan via spec 074, F6.)*
- Spec 055 bijwerken: F6 (algemene toelichting, F0 hier), F9 en *Buiten scope* (versturen kan nu als concept).
- Alle schrijvende aanroepen staan in `portflow_api.py`, apart herkenbaar (bijvoorbeeld `start_review`, `save_review`). Indienen (`submit_review`) komt er met spec 074, F6; deze functie roept het niet aan.
- Eerst één keer live testen op het verzoek dat de gebruiker daarvoor aanwees (een echt verzoek; de naam van de student komt niet in de repository) ([API §4.16](../../docs/portflow-API-reverse-engineer.md#416-schrijvende-aanroepen-voor-een-beoordeling-gevonden-en-getest-2026-12-14)): verwacht de server snake_case of camelCase, `level` als getal of als tekst, en wat geeft start-review terug? Leg de uitkomst vast in §4.16.
- Tests met verzonnen namen en een nep-API. Test vooral F4 (niets wissen) en dat er nooit `…/submit` wordt aangeroepen.

## Open vragen

- [x] Mag het dashboard naar Portflow schrijven? Ja; er hoeft geen toestemming te worden gevraagd (gebruiker, 2026-12-14).
- [x] Live test: op een echt verzoek dat de gebruiker heeft aangewezen (KPM & JKO); de naam van de student staat niet in de repository.
- [x] Ziet de student het concept al vóór het indienen? Nee (gebruiker, 2026-12-14).
- [x] Algemene toelichting: een extra tekstvak in het dashboard, boven de vaardigheden (F0).
- [x] Staat er in Portflow al iets? Leeg → overzetten; gevuld → vragen (F6).
- [x] Lokaal concept na het versturen: bewaren, met daaronder "Verstuurd naar Portflow op: <datum en tijd>" (F7).
- [x] Plek van de knop: helemaal onderaan de zijbalk van de evaluatie (F1).

## Logboek

- 2026-12-14 – spec aangemaakt na onderzoek in de openbare JavaScript van Portflow (API §4.16); nog niets live getest
- 2026-12-14 – open vragen beantwoord door de gebruiker: schrijven mag, algemene toelichting erbij (F0), leeg overzetten en gevuld vragen (F6), concept bewaren met verzenddatum (F7), knop onderaan de zijbalk. Status uitgewerkt
- 2026-12-14 – live getest op het aangewezen verzoek (start-review, opslaan in snake_case, niveau als tekst-id; testwaarden daarna weer leeggemaakt; niet ingediend), vastgelegd in API §4.16
- 2026-12-14 – gebouwd: `portflow_send.py`, `portflow_api.start_review`/`save_review`, kolom `received_requests.invitation_id`, tabel `review_draft_extras`, zijbalk met algemene toelichting, knop, vraag en verzenddatum; tests in `tests/test_portflow_send.py`. Afwijking: de waarschuwing over Portflow tegelijk open staat altijd onder de knop (niet alleen in de vraag). Op verzoek van de gebruiker F9 toegevoegd (link naar Portflow). Nog niet gedaan: een echte beoordeling via de knop versturen (F2, F5, F9 nog niet door de gebruiker bekeken). Status in bouw
- 2026-12-14 – op verzoek van de gebruiker: de link gaat via Canvas en opent in een nieuw tabblad (F9). Direct naar de evaluatie in Portflow lukt niet via Canvas (zie Data); de link opent Portflow op het eigen portfolio
- 2026-12-14 – vervolg in [spec 074](../074-naar-portflow/spec.md): knop Naar Portflow met controle, en de evaluatie openen in de inlogbrowser
- 2026-12-14 – op verzoek van de gebruiker vervangt [spec 074](../074-naar-portflow/spec.md) (in uitwerking) de knop Naar Portflow als concept door drie acties met een samenvatting: concept, bewerken in Portflow en definitief indienen. F5 (nooit indienen) vervalt daarmee zodra 074 gebouwd is
- 2026-12-14 – besluit van de gebruiker: het dashboard mag indienen, alleen via Indienen in Portflow (definitief) in spec 074 (F6). F5, *Buiten scope* en de technische eisen hierop aangepast; F1 wordt in spec 074 vervangen
- 2027-01-02 – aangepast (Rust-versie): wat in het dashboard staat telt; *Overschrijven* staat standaard aangevinkt, en een leeg niveau of lege toelichting bij een ingevulde vaardigheid wordt in Portflow ook leeg ([spec 087](../087-ux-review/spec.md), R7; F4, F6)
