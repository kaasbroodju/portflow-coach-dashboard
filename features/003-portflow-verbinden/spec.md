# 003 – Portflow verbinden

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-08

## Doel

Als **coach** of **gildemeester** wil ik één keer inloggen bij Portflow en daarna verbonden blijven zolang de app draait, zodat het dashboard gegevens kan ophalen zonder dat ik steeds een token hoef te regelen. Lukt automatisch verversen niet, dan wil ik dat duidelijk zien en met één klik opnieuw kunnen inloggen.

Inspiratie: de console-app ([`docs/portflow-console-app.py`](../../docs/portflow-console-app.py), functies `get_bearer_token`, `_capture_token_via_browser`, `ensure_own_portfolio_id`). Achtergrond: [architectuur.md](../../docs/architectuur.md#inloggen).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Hoe het werkt (achtergrond)

- Portflow heeft **geen login- of refresh-endpoint**. Een token ontstaat als de Portflow-tool in Canvas geladen wordt; dan doet Portflow verzoeken met `Authorization: Bearer <token>`.
- De app opent daarom een eigen **browservenster** (Chrome of Edge via Playwright, Firefox via WebDriver BiDi; welke browser staat in [spec 045](../045-browserkeuze/spec.md), met een **blijvend browserprofiel**), laat de gebruiker zo nodig inloggen via HU-SSO en **vangt het token op**. Omdat het profiel bewaard blijft, is de HU-login bij een volgende keer vaak nog geldig. Inloggen gaat dan zonder dat de gebruiker iets hoeft te doen.
- Het token is een JWT dat **8 uur** geldig is (gemeten op 2026-11-09: `exp − iat` = 8 uur). Het bevat geen naam; de naam komt uit `GET /portfolios/{eigen portfolio-id}`.
- **Verversen** = hetzelfde opvangen met hetzelfde profiel.
- **Bevinding 2026-11-09:** onzichtbaar (headless) verversen blijft hangen op de SURFconext-pagina "Selecteer een account om in te loggen bij Canvas". De Canvas-sessie is een sessiecookie die verdwijnt als het venster sluit, dus SURFconext vraagt elke keer opnieuw om een accountkeuze (een klik). Daarom is **zichtbaar verversen de standaard**. Onzichtbaar verversen blijft als instelling bestaan, voor het geval dit later verandert.

## Functionele eisen

### Verbinden

- [x] **F1 – Verbinden met Portflow.** Een knop **"Verbinden met Portflow"** (in het verbindingspaneel en in Instellingen) opent een Chrome-venster op de Portflow-tool in Canvas. De gebruiker logt zo nodig in. Zodra een token is opgevangen en gecontroleerd (`GET /capabilities` geeft 200), sluit het venster vanzelf en is de app verbonden.
  - *Acceptatie:* bij een geldige HU-login in het profiel opent het venster, sluit het binnen enkele seconden en toont de bovenbalk "Verbonden".
- [x] **F2 – Eigen portfolio en naam.** Tijdens het verbinden leest de app het eigen portfolio-id uit de Portflow-pagina en haalt de naam op met `GET /portfolios/{id}`. De naam vervangt "Gebruiker" in de zijbalk (met initialen) en komt in de lijst met coaches en gildemeesters ([gegevensmodel.md](../../docs/gegevensmodel.md#gebruiker)).
  - *Acceptatie:* na het verbinden staat onderin de zijbalk de Portflow-naam van de gebruiker.
- [x] **F3 – De app blijft bruikbaar.** Tijdens het inloggen kun je in het dashboard verder werken; de bovenbalk toont "Inloggen…" en het paneel zegt "Log in in het Chrome-venster". Er loopt hooguit één inlogpoging tegelijk.
  - *Acceptatie:* tijdens het inloggen laden andere pagina's gewoon; een tweede klik op Verbinden start geen tweede venster.
- [x] **F4 – Afbreken en time-out.** Sluit de gebruiker het venster, of is er na 5 minuten geen token, dan stopt de poging. De app meldt dat ontwikkelingsgericht ("Inloggen is niet afgerond. Probeer het opnieuw.") en keert terug naar de vorige toestand.
  - *Acceptatie:* venster dichtklikken → melding en status "Niet verbonden" (of de vorige status).
- [x] **F5 – Token plakken (reserve).** In het paneel staat onder "Lukt het niet?" de mogelijkheid om een token te plakken. Bij plakken controleert de app de vorm (JWT), de vervaltijd en de toegang (`GET /capabilities`). Is het eigen portfolio-id onbekend, dan vraagt de app erom, met uitleg waar je het vindt (in de URL van je eigen portfolio), en controleert het (`access_type == "owner"`).
  - *Acceptatie:* een verlopen of ongeldig token wordt geweigerd met een begrijpelijke uitleg; een geldig token geeft "Verbonden".

### Verbonden blijven

- [x] **F6 – Bij het starten.** Bij het starten leest de app het bewaarde token:
  - nog geldig → meteen verbonden;
  - verlopen → eerst stil verversen (F7);
  - geen token, of verversen mislukt → het inlogvenster (F1) opent **meteen**.
  - *Acceptatie:* starten met een geldig token → "Verbonden" zonder venster; starten zonder token → het Chrome-venster opent en de status is "Inloggen…".
- [x] **F7 – Verversen.** Zolang de app draait, ververst hij het token **1 uur voor het verlopen**. Standaard opent daarvoor een **zichtbaar** Chrome-venster met hetzelfde profiel, waarin de gebruiker zo nodig het account kiest; het venster sluit vanzelf zodra het token gevonden is (time-out 5 minuten). Met de instelling "Zichtbaar verversen" uit probeert de app het eerst onzichtbaar (headless, time-out 60 seconden).
  - *Acceptatie:* met een token dat over 59 minuten verloopt, start de app binnen een minuut een verversing; na succes ligt de nieuwe vervaltijd ongeveer 8 uur verder.
- [x] **F8 – Zichtbaar of onzichtbaar.** In Instellingen staat **"Zichtbaar verversen"**, standaard **aan**. Staat de instelling uit en lukt onzichtbaar verversen niet, dan valt de app terug op een zichtbaar venster.
  - *Acceptatie:* standaard opent bij verversen een zichtbaar venster en wordt headless niet geprobeerd; met de instelling uit: eerst headless, bij mislukken een zichtbaar venster.
- [x] **F9 – Opnieuw inloggen nodig.** Lukt ook het zichtbare venster niet (de HU-login is verlopen en de gebruiker logt niet in, of het venster wordt gesloten), dan wordt de status oranje **"Opnieuw inloggen nodig"** met de vervaltijd. Er verschijnt een knop **"Opnieuw inloggen"** die F1 start. Een nieuwe automatische poging opent **geen** venster meer (anders springt er elk kwartier een venster open terwijl de gebruiker misschien weg is). Alleen met "Zichtbaar verversen" uit probeert de app het hooguit één keer per 15 minuten opnieuw onzichtbaar.
  - *Acceptatie:* gesimuleerde mislukte verversing → oranje status met de knop; de huidige (nog geldige) gegevens blijven bruikbaar; daarna geen automatische vensters meer; met de instelling uit hooguit één onzichtbare poging per 15 minuten.
- [x] **F10 – Verlopen.** Is het token verlopen, of geeft Portflow `401`, dan wordt de status rood **"Verlopen"** en verschijnt op elke pagina een banner: "Je Portflow-verbinding is verlopen (sinds {tijd}). Log opnieuw in om weer actuele gegevens te zien. [Opnieuw inloggen]". De tijd van de getoonde gegevens komt erbij met de spec *Gegevens ophalen*. Bewaarde gegevens blijven zichtbaar ([architectuur.md](../../docs/architectuur.md#verversen)).
  - *Acceptatie:* token met verlopen `exp` → rode status en banner; de banner verdwijnt na opnieuw inloggen.
- [x] **F11 – Verbinding verbreken.** In het paneel en in Instellingen: **"Verbinding verbreken"** verwijdert het token (na bevestiging). Het browserprofiel blijft staan.
  - *Acceptatie:* na verbreken is de status "Niet verbonden" en staat er geen token meer in de database.

### Weergave

- [x] **F12 – Status in de bovenbalk.** De statusknop rechtsboven toont altijd de toestand:

  | Toestand | Stip | Tekst | Subtekst |
  |---|---|---|---|
  | Niet verbonden | grijs | Niet verbonden | — |
  | Inloggen | blauw, pulserend | Inloggen… | Log in in het Chrome-venster (de naam van de inlogbrowser, [spec 045](../045-browserkeuze/spec.md)) |
  | Verbonden | groen | Verbonden | tot 16:59 |
  | Verversen | groen, pulserend | Verversen… | — |
  | Opnieuw inloggen nodig | oranje | Opnieuw inloggen nodig | verloopt om 16:59 |
  | Verlopen | rood (`#C17661`) | Verlopen | sinds 16:59 |

  - *Acceptatie:* elke toestand is met een test op te roepen en toont de stip, de tekst en de subtekst uit de tabel.
- [x] **F13 – Verbindingspaneel.** Een klik op de statusknop opent een paneel met:
  - ingelogd als {naam};
  - eigen portfolio-id;
  - token geldig tot {tijd} (nog {x} uur {y} min);
  - laatst ververst {tijd} (automatisch of handmatig);
  - de knoppen die bij de toestand horen (Verbinden / Opnieuw inloggen / Annuleren / Verbinding verbreken);
  - "Lukt het niet? Token plakken".

  Escape of een klik ernaast sluit het paneel.
  - *Acceptatie:* bij "Verbonden" toont het paneel naam, vervaltijd en "Verbinding verbreken".
- [x] **F14 – Live bijwerken.** De status werkt zichzelf bij zonder de pagina te verversen: elke 2 seconden tijdens inloggen of verversen, anders elke minuut (via `app.js` en een status-endpoint).
  - *Acceptatie:* na het sluiten van het inlogvenster wordt de bovenbalk binnen 2 seconden groen, zonder herladen.
- [x] **F15 – Instellingen.** Een sectie **"Portflow-koppeling"** in Instellingen toont dezelfde gegevens en knoppen als het paneel, plus het veld **Canvas-adres van de Portflow-tool** (standaard `https://canvas.hu.nl/accounts/1/external_tools/1134`) en het vinkje **"Zichtbaar verversen"** (F8).
  - *Acceptatie:* het Canvas-adres aanpassen en opslaan → de volgende inlogpoging opent dat adres.

### Installatie en fouten

- [x] **F16 – Playwright of Chrome ontbreekt.** Ontbreekt het Python-pakket `playwright`, of Google Chrome, dan legt het paneel uit wat er nodig is, met de exacte opdracht (bijvoorbeeld `pip install playwright` of `python -m playwright install chromium`). De app installeert niets zelf. Token plakken blijft mogelijk.
  - *Acceptatie:* zonder Playwright toont "Verbinden" de uitleg in plaats van een fout.
- [ ] **F17 – Browserprofiel in gebruik.** Staat er nog een app-browservenster open (het profiel is vergrendeld), dan meldt de app: "Er staat nog een inlogvenster open. Sluit dat en probeer opnieuw."
  - *Acceptatie:* een tweede poging terwijl het profiel vergrendeld is, geeft deze melding.

### Inlogvenster vooraan

Aanleiding: [issue #9](https://github.com/petersnoek-hu/portflow-coach-dashboard/issues/9). Het inlogvenster verdwijnt soms achter andere vensters. De app draait als onzichtbaar achtergrondproces (Windows: `pythonw`, macOS: `nohup` vanuit de launcher). Daarom mag het venster van het besturingssysteem niet altijd naar voren komen. Zie *Onderzoek* hieronder.

- [x] **F18 – Inlogvenster naar voren.** Opent de app het inlogvenster (F1, F6, F7, F9), ook bij het automatisch verversen (F7), dan zorgt hij dat het venster bovenop de andere vensters staat, in alle drie de inlogbrowsers (Chrome, Edge, Firefox; [spec 045](../045-browserkeuze/spec.md)):
  - **Windows:** de app zet het nieuwe venster kort op "altijd bovenop" en daarna weer terug. Het venster neemt de toetsenbordfocus niet over. Daarnaast knippert de knop in de taakbalk.
  - **macOS:** de app maakt het programma van het inlogvenster het voorste programma via System Events (het eigen browserproces, herkend aan het procesnummer, niet de browser waarin de gebruiker het dashboard bekijkt). De eerste keer vraagt macOS om toestemming ("… wil System Events besturen"). Weigert de gebruiker, dan probeert de app het zonder System Events (dat lukt op macOS 14 en nieuwer niet altijd) en vraagt hij niet opnieuw; de toestemming is later te geven in Systeeminstellingen › Privacy en beveiliging › Automatisering.
  - Lukt het naar voren halen niet, dan gaat het inloggen gewoon door, zonder foutmelding.
  - *Acceptatie (Windows):* dashboard in een gemaximaliseerde browser, "Verbinden met Portflow" klikken → het inlogvenster staat zichtbaar boven de dashboardbrowser. Tien keer achter elkaar, met Chrome, Edge en Firefox.
  - *Acceptatie (macOS):* hetzelfde, met de dashboardbrowser in een gewoon (niet schermvullend) venster. De eerste keer verschijnt de toestemmingsvraag; na "Sta toe" komt het venster naar voren, ook bij volgende keren zonder vraag.
  - *Getest door:* Windows door Hans (beheerde HU-laptop), via een beta-versie ([spec 020](../020-installatie/spec.md), B1–B6). macOS door de gebruiker.
- [x] **F19 – Uitleg als het venster zoek is.** Het paneel (F3) wijst de weg: "Log in in het {browser}-venster. Zie je het niet? Kijk in de taakbalk." (Windows) of "… Kijk in het Dock." (macOS). Dezelfde zin staat in de tooltip van de statusknop. De subtekst in de bovenbalk (F12) blijft kort ("Log in in het {browser}-venster"), omdat de knop lange tekst afkort.
  - *Acceptatie:* tijdens het inloggen toont het paneel de zin met het woord dat bij het besturingssysteem van de computer hoort waarop de app draait; de subtekst in de bovenbalk is niet langer geworden.

### Buiten scope

- Gegevens ophalen en verversen (studenten, evaluaties): eigen spec
- Studenten kiezen uit "gedeeld met mij": [spec 004 – Studenten toevoegen](../004-studenten-toevoegen/spec.md)
- Een browserextensie voor je eigen browser

## Schermen

| Scherm | Bestand | Opmerking |
|---|---|---|
| Statusknop rechtsboven | [`screenshots/kompas-dashboard-ontwerp.png`](../../screenshots/kompas-dashboard-ontwerp.png), "Portflow · Verbonden" | In het ontwerp alleen "Verbonden"; de overige toestanden staan in F12 |
| Paneel, banner, Instellingen | — | Nog geen ontwerp; volg [design-system.md](../../docs/design-system.md) |

Schets van het paneel (bij "Verbonden"):

```
┌──────────────────────────────────────┐
│ ● Verbonden met Portflow             │
│   Ingelogd als  A. Coach             │
│   Eigen portfolio  23588             │
│   Geldig tot  16:59 (nog 3 u 12 min) │
│   Laatst ververst  08:59 · automatisch│
│                                      │
│   [Opnieuw verbinden] [Verbreken]    │
│   Lukt het niet? Token plakken       │
└──────────────────────────────────────┘
```

## Data

- **Bron:** Portflow via de browsersessie; API: `GET /capabilities` (controle), `GET /portfolios/{eigen id}` (naam). Zie [architectuur.md](../../docs/architectuur.md#portflow-api).
- **Bewaren:**
  - **Token** in de database (tabel `settings`, sleutel `portflow_token`); het databasebestand krijgt de rechten `600`. Reservekopieën bevatten geen token. *(Gewijzigd 2026-11-11; eerder in `.env`.)*
  - **Eigen portfolio-id, naam, vervaltijd en "laatst ververst"** in de database (geen geheimen).
  - **Browserprofiel** in `data/browser-profile/`. Daarin staan HU- en Canvas-cookies; de map staat niet in git.
- **Privacy:** het token komt **nooit** in de browser-JavaScript, in logregels of in foutmeldingen. Het status-endpoint geeft alleen de toestand, naam en tijden terug.

## Technische eisen

- Nieuwe dependency: **playwright** (Python-pakket, circa 43 MB). Gebruikt de geïnstalleerde Google Chrome (`channel="chrome"`), anders Playwright-Chromium. Leg dit vast in de techstacktabel van architectuur.md.
- Alle Portflow-aanroepen in `dashboard/portflow_api.py`; het opvangen van het token in een eigen module (bijvoorbeeld `dashboard/portflow_login.py`) die in een **achtergrondthread** draait, met een lock zodat er maar één browser tegelijk loopt.
- De toestanden uit F12 zijn één toestandsmachine op één plek, met tests voor elke overgang. De browser wordt in tests vervangen door een nepfunctie: geen echte Portflow-aanroepen in tests. Gebruik nep-JWT's met een zelfgekozen `exp`.
- `app.js` (het eerste JavaScript) doet alleen het paneel en het live bijwerken; zonder JavaScript blijft de status zichtbaar (na herladen).
- Het status-endpoint en de POST-acties vallen onder de bestaande controle op host en herkomst ([`dashboard/__init__.py`](../../dashboard/__init__.py)).
- **F18 zonder nieuwe dependencies.** Windows: `ctypes` met `SetWindowPos` (`HWND_TOPMOST`, daarna `HWND_NOTOPMOST`, met `SWP_NOACTIVATE`) en `FlashWindowEx`. macOS: `osascript` (zit in macOS). Het naar voren halen staat in één eigen functie per besturingssysteem, die in tests vervangen wordt door een nepfunctie.
- **Het venster vinden.** Windows: de app vergelijkt de zichtbare vensters vóór en na het starten en neemt het nieuwe browservenster (klasse `Chrome_WidgetWin_1` of `MozillaWindowClass`). Dat geldt ook voor Firefox, omdat `firefox.exe` op Windows via een tussenproces start en het procesnummer dus niet dat van het venster is. macOS: bij Firefox het procesnummer van het gestarte proces, bij Chrome en Edge het procesnummer uit de koppeling `SingletonLock` in het profiel (`<computernaam>-<procesnummer>`).
- Alles staat in [`dashboard/window_front.py`](../../dashboard/window_front.py), draait in een eigen thread, stopt zodra het inloggen klaar is en geeft nooit een fout door.

### Onderzoek (2026-12-07)

- **Windows** laat een proces alleen een venster naar voren halen als dat proces zelf vooraan staat of de laatste invoer van de gebruiker kreeg. Anders knippert alleen de taakbalkknop ([Microsoft: SetForegroundWindow](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setforegroundwindow)). De gebruiker klikt in de dashboardbrowser, maar het venster komt van `pythonw`. Dat verklaart het issue. `page.bring_to_front()` van Playwright loopt tegen dezelfde regel aan. De stapelvolgorde aanpassen met "altijd bovenop" valt niet onder die regel, omdat het venster de focus niet overneemt; of dat op een beheerde HU-laptop werkt, moet getest worden.
- **macOS** activeert een nieuw gestart programma meestal vanzelf, daarom viel het daar minder op. Sinds macOS 14 mogen programma's elkaar niet meer zomaar activeren ("cooperative activation"); `NSRunningApplication.activate` met `ignoringOtherApps` werkt dan soms niet ([Apple](https://developer.apple.com/documentation/appkit/passing-control-from-one-app-to-another-with-cooperative-activation), [Apple-forum](https://developer.apple.com/forums/thread/739524)). Betrouwbaar is `System Events` (`set frontmost`), maar dat vraagt eenmalig toestemming van de gebruiker. Staat het dashboard schermvullend in een eigen Space, dan opent het inlogvenster in een andere Space.

## Open vragen

- [x] Verversmarge: 1 uur voor het verlopen; opnieuw proberen hooguit eens per 15 minuten.
- [x] Headless mislukt: terugvallen op een zichtbaar venster dat vanzelf sluit, met de instelling "Altijd zichtbaar verversen".
- [x] Starten zonder token: het inlogvenster opent meteen.
- [x] Verbinding verbreken: alleen het token; het browserprofiel blijft.
- [x] Rollen bij de naam ("Coach · Gildemeester") horen bij de spec *Eerste start*, niet hier.
- [x] **F18, macOS:** de app mag eenmalig om toestemming vragen voor System Events, zodat het naar voren halen altijd lukt (2026-12-07).
- [x] **F18, verversen:** het venster komt ook naar voren bij het automatisch verversen (F7); anders verloopt de verbinding ongemerkt (2026-12-07).
- [x] **F18, testen:** Hans test op Windows via een beta-versie; de gebruiker test op macOS (2026-12-07).

## Logboek

- 2026-11-09 – spec aangemaakt
- 2026-11-09 – open vragen beantwoord; status uitgewerkt
- 2026-11-09 – gebouwd. Echt getest met Portflow: inloggen via het Chrome-venster, naam en portfolio-id ophalen, live bijwerken van de status, herstart met een geldig token zonder venster. Onzichtbaar verversen bleek te blijven hangen op de accountkeuze van SURFconext; met de gebruiker besloten dat zichtbaar verversen de standaard wordt (F7, F8, F9 aangepast). Herhaalpogingen openen geen venster meer. 46 tests slagen.
- Niet echt getest: het verversen een uur voor het verlopen (alleen met nep-tijd in tests), een `401` tijdens gebruik, en F17 (vergrendeld browserprofiel; de melding is gebouwd maar niet getest). Status klaar, met F17 open.
- 2026-11-11 – op verzoek van de gebruiker staat het token nu in de database in plaats van in `.env` (F11, Data). Een bestaand token is eenmalig overgezet; `.env` is verwijderd
- 2026-11-30 – de tokencontrole (F1, F5) gebruikt `GET /capabilities` in plaats van `GET /dashboard`: zonder `section_id` gaf `/dashboard` een `422`, waardoor een geldig token werd afgekeurd en het inloggen bleef wachten tot de time-out. Bijdrage van Asjer van Asten (PR #6). Gecontroleerd: een ongeldig token geeft `401`; een geldig token nog niet zelf getest.
- 2026-11-30 – spec 045: "Chrome" in deze spec is voortaan de gekozen inlogbrowser (Chrome, Edge of Firefox), met een eigen profiel per browser; de teksten noemen die browser
- 2026-12-07 – F18 (inlogvenster naar voren) en F19 (uitleg als het venster zoek is) toegevoegd naar aanleiding van issue #9, met onderzoek naar Windows en macOS. Nog niet gebouwd; drie open vragen
- 2026-12-07 – open vragen beantwoord door de gebruiker: op macOS met toestemmingsvraag voor System Events, ook naar voren bij automatisch verversen, Hans test op Windows via een beta. F18 aangepast. Status uitgewerkt voor F18–F19; nog niet gebouwd
- 2026-12-07 – F18 en F19 gebouwd: `dashboard/window_front.py` (Windows: `SetWindowPos` "altijd bovenop" aan en uit plus `FlashWindowEx`; macOS: System Events, en zonder toestemming `NSRunningApplication`), aangeroepen vanuit `portflow_login.py` en `firefox_login.py` als het venster zichtbaar is. Afwijking van de spec, met de gebruiker besproken: de uitleg van F19 staat in het paneel en de tooltip, niet in de subtekst van de bovenbalk, omdat die knop lange tekst afkort (F19 aangepast). Tests in `tests/test_window_front.py` en `tests/test_browsers.py`. Echt getest op de Mac (macOS 26.6): een Chrome- en een Firefox-venster met een tijdelijk profiel kwamen vóór Finder te staan via `NSRunningApplication`, en het procesnummer uit `SingletonLock` klopte. Niet getest: de route via System Events met de toestemmingsvraag, en alles op Windows (Hans test met een beta). Status in bouw tot de Windows-test
- 2026-12-08 – F2: de naam staat niet meer onderin de zijbalk maar bovenaan in het gebruikersmenu achter de avatar rechtsboven ([spec 060](../060-gebruikersmenu-rechtsboven/spec.md))
- 2026-12-08 – F18 getest via de beta (commit `0f6b7f2`); volgens de gebruiker werkte het. F18 afgevinkt, issue #9 opgelost. Status klaar, met F17 nog open (niet getest)
- 2026-12-14 – met [spec 074](../074-naar-portflow/spec.md) blijft het inlogvenster standaard geminimaliseerd open en ververst het token daarin (instelling in Instellingen › Browsers). Met die instelling uit gelden F1–F19 zoals hierboven
- 2027-01-02 – aangepast door [spec 087](../087-ux-review/spec.md), R9 (Rust-versie): bij een goede verbinding toont de statusknop alleen een groene stip en "Portflow" (F12)
