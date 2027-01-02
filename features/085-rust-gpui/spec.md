# 085 – Dashboard in Rust met GPUI

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2027-01-02

## Doel

Als **beheerder** van het dashboard wil ik de Python-webapp vertalen naar een Rust-programma met een eigen venster (GPUI), opgedeeld in modules, zodat er naast de editie voor coaches en gildemeesters ook een **studenteneditie** kan komen op dezelfde basis.

Voor coaches en gildemeesters blijft de werking gelijk: de bestaande specs blijven gelden. Deze spec beschrijft alleen de ombouw zelf: modules, volgorde, gegevens en wat er tijdens de overgang gebeurt.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- [x] Student (alleen een startpunt, F9)

## Betrokken begrippen

Alle begrippen uit [begrippen.md](../../docs/begrippen.md); er komen geen domeinregels bij. "Docent" (*teacher*) in de modulenaam staat voor coach en gildemeester samen.

## Al besloten door de gebruiker

| Onderwerp | Keuze |
|---|---|
| Techniek | GPUI voor het venster, reqwest voor de Portflow API |
| Modules | Dashboard-teacher (met een Ollama-agent als submodule), Dashboard-student, Local-repository, Remote-repository, Common |
| Database | SQLite blijft; geen MySQL |
| Overgang | De Python-app blijft werken tot alles over is; weghalen is een aparte stap |
| Volgorde | Per spec, van belangrijk naar minder belangrijk; per spec eerst de tests, dan de functie |
| Inloggen | Via een browser, met dezelfde stappen als nu |
| Vaardigheden | Voor nu de vaste tien uit LEF. Afstuderen heeft andere; `domain` krijgt daarom overal de lijst mee in plaats van hem vast in te bouwen |
| PWA (spec 086) | Vervalt; het eigen venster komt ervoor in de plaats |
| Plek van de code | In deze repository, naast `dashboard/` |
| Ontwikkelomgeving | Een `Makefile` en een `shell.nix` (NixOS) |


## Functionele eisen

- [x] **F1 – Modules met vaste grenzen.** De code staat in de modules uit *Technische eisen*. Alleen de dashboards en `common/ui` kennen GPUI, alleen `local-repository` kent SQL, en alleen `remote-repository` roept de Portflow API aan.
  - *Acceptatie:* een test leest de afhankelijkheden van alle modules en faalt als een module iets gebruikt wat niet mag.
- [ ] **F2 – Eén opdracht per taak.** `make` toont de beschikbare taken; er zijn in elk geval taken om de docenteneditie te starten, de studenteneditie te starten, te testen en alles te controleren (opmaak, clippy, tests).
  - *Acceptatie:* op NixOS werken de taken binnen `nix-shell`, zonder dat er iets anders geïnstalleerd is. Op Ubuntu noemt de `Makefile` de benodigde systeempakketten.
- [x] **F3 – Tests zonder scherm.** Alle automatische tests draaien zonder beeldscherm, zonder internet en zonder echte gegevens.
  - *Acceptatie:* `make test` slaagt met `DISPLAY` en `WAYLAND_DISPLAY` leeg.
- [x] **F4 – Bestaande gegevens.** De Rust-app opent een database van de Python-app en brengt oudere versies bij, zonder gegevensverlies. Beide apps gebruiken **hetzelfde bestand** (`data/dashboard.sqlite3`); de Rust-app wordt de vervanger. *(Gewijzigd op 2027-01-02 op verzoek van de gebruiker. Eerst werkte de Rust-app op een eigen kopie.)* Wat in die kopie (`data/rust/dashboard.sqlite3`) is gewijzigd, komt één keer in het gezamenlijke bestand, na een reservekopie van beide.
  - *Acceptatie:* elke database in `tests/old_databases/` is te openen en heeft daarna dezelfde tabellen, kolommen, indexen en triggers als een nieuwe database.
  - *Acceptatie:* gegeven wijzigingen in beide apps, dan staan na het starten van de Rust-app die van allebei in het gezamenlijke bestand, ook als beide een andere student met hetzelfde interne nummer hebben toegevoegd. Mislukt het samenvoegen, dan is er niets veranderd.
- [ ] **F5 – Inloggen zoals nu.** Inloggen, verversen, de inlogbrowser die open blijft en een token plakken werken zoals in [spec 003](../003-portflow-verbinden/spec.md), [spec 045](../045-browserkeuze/spec.md) en [spec 074](../074-naar-portflow/spec.md), met Chrome, Edge en Firefox.
  - *Acceptatie:* alle toestanden en overgangen uit spec 003 zijn getest met een nagemaakte browser; de gebruiker controleert het echte inloggen per browser met de hand.
- [ ] **F6 – Token beschermd.** De regels voor het token uit [architectuur.md](../../docs/architectuur.md#privacy) gelden onverkort.
  - *Acceptatie:* tests tonen aan dat een verzoek met token geen doorverwijzing volgt, alleen naar `portfolio.drieam.app` gaat, en dat het token niet in logregels, foutmeldingen of reservekopieën staat.
- [ ] **F7 – Schrijven naar Portflow blijft begrensd.** De Rust-app schrijft alleen wat de Python-app ook mag schrijven, met dezelfde bevestigingen ([architectuur.md](../../docs/architectuur.md#portflow-api)).
  - *Acceptatie:* `remote-repository` heeft geen algemene functie om te schrijven, alleen een aparte functie per toegestane actie.
- [ ] **F8 – Spec voor spec over.** Een spec is over als de bestaande tests ervan zijn vertaald, de Rust-versie eraan voldoet en de gebruiker hem heeft bekeken. De stand staat in de tabel *Volgorde*.
  - *Acceptatie:* bij elke overgezette spec staat welke Python-tests zijn vertaald en welke bewust niet, met de reden.
- [ ] **F9 – Startpunt studenteneditie.** De studenteneditie is een eigen programma dat start, een leeg beginscherm toont en `common`, `local-repository` en `remote-repository` gebruikt.
  - *Acceptatie:* het programma bouwt zonder code uit `dashboard-teacher`.
- [ ] **F10 – De Python-app blijft werken.** De ombouw verandert niets aan de Python-app, zijn tests en zijn releases.
  - *Acceptatie:* `python -m unittest` slaagt na elke stap, en de installatiescripts installeren nog steeds de Python-app.

### Buiten scope

- De functies van de studenteneditie. De gebruiker werkt de lijst nog uit; richting: eigen voortgang bekijken, evaluaties voorbereiden, schrijven naar Portflow. Die krijgen eigen specs.
- De Python-app verwijderen: aparte stap, na akkoord van de gebruiker.
- MySQL of een gedeelde server.
- Nieuwe functies voor coaches en gildemeesters.

## Volgorde

Elke fase levert een bruikbaar programma op. Binnen een fase geldt de volgorde in de tabel.

| Fase | Specs | Daarna kan de gebruiker |
|---|---|---|
| 0. Basis | F1–F3 van deze spec | een leeg venster openen op NixOS |
| 1. Verbinden en Overzicht | 002, 003, 045, 005, 041, 047, 019, 001, 063 | inloggen, ophalen en de voortgang zien |
| 2. Beheer | 009, 018, 008, 012, 006, 007, 021, 016, 010, 022, 011, 083, 017, 004, 015, 024, 025, 026, 049, 072, 027 | studenten en lijsten beheren |
| 3. Beoordelen | 030, 046, 052, 039, 037, 059, 032, 034, 035, 043, 036, 038, 055, 078, 073, 074, 080 | evaluaties lezen, invullen en versturen |
| 4. AI | 040, 067, 064, 075, 042, 050, 070 | een AI-overzicht maken |
| 5. Weergave | 029, 056, 057, 051, 084, 023, 028, 065, 066, 068, 082, 044, 048, 062, 033, 060, 061, 069, 053 | alles tonen en indelen zoals nu |
| 6. Overig | 058, 071, 054, 031, 014, 077, 020 | overstappen van de Python-app |
| Later | 076, 079, 081 (sets van vaardigheden); 013 en 024 (E1), de Excel-import | – |
| Vervalt | 086 (PWA) | – |

Beide apps werken op dezelfde database (F4), dus een wijziging in de ene app staat ook in de andere.

Zo wordt de oude kopie samengevoegd (`rust/local-repository/src/merge.sql`):

- studenten horen bij elkaar op hun Portflow-nummer, of anders op naam; gildes op code, projecten op nummer, personen op naam;
- staat iets in beide, dan telt de Rust-versie, tenzij dat veld daar leeg is. Concepten, AI-overzichten, thema's en opgehaalde gegevens: de nieuwste telt;
- wat alleen in één van beide is verwijderd of hernoemd, kan daarna weer of dubbel in de lijst staan;
- resultaten van thema's en vectoren van de zoekindex uit de Python-app tellen mee zolang de tekst hetzelfde is. De inhoud van bewijsstukken haalt Rust één keer opnieuw uit Portflow.

### Vertaalde tests

| Spec | Python-tests | Vertaald naar | Nog niet, en waarom |
|---|---|---|---|
| 003 | `tests/test_portflow.py` | `rust/common/login`; de opslag van het token in `rust/local-repository` | `TestRoutes` met de schermen; `test_missing_playwright_…` vervalt, want Playwright verdwijnt; de twee tests over de profielfoto staan hieronder, bij 060 |
| 045 | `tests/test_browsers.py`, het kiezen en besturen van de inlogbrowser | `rust/common/login` | De tests over de dashboardbrowser vervallen (open vraag 1) |
| 074 (F9–F12) | `tests/test_naar_portflow.py`: `LoginWindowTest` en `ConnectionTest` | `rust/common/login` | Openen en indienen (F1–F9) staan hieronder bij 073, 074 |
| 001 (F6, F7, F10–F12, F18, F22), 083 (F3), 059 (F1), 046 (F1, F11) | `tests/test_progress.py` en de delen over de regels in `test_own_period.py`, `test_self_assessment.py` en `test_submitted_to.py` | `rust/common/domain` | De weergave met peilmomenten (044) staat hieronder; de berekening van *semester behaald* (054) in fase 6 |
| 005, 041, 046 (F10, F11), 047 | `tests/test_fetch.py`, `test_faster_refresh.py`, `test_waiting_skills.py`, `TestFetchStatus` en `TestFetchReviewers` in `test_submitted_to.py`, `TestVisibleFetch` in `test_simple_start.py` | Antwoorden van Portflow lezen: `rust/remote-repository`; opslaan: `rust/local-repository`; de ronde zelf: `rust/common/sync` | Alles over de pagina's volgt met de schermen |
| 015 (F1, F2, F4), 019 (F1–F3, F11, F14) | `tests/test_portflow_link.py`: `TestAutoLink` en het koppelen bij verversen; `test_simple_start.py`: `TestFirstStart`, `TestNewShares` | `rust/local-repository`, `rust/common/sync` en `rust/dashboard-teacher` | Zelf koppelen staat hieronder, bij 004 en 015 |
| 063 (F7–F11) | `tests/test_events.py`: `TestAutoRefreshDue` | `rust/common/sync`; de keuze van de studenten en de instelling in `rust/dashboard-teacher` | Berichten naar de browser (F1–F6) vervallen, want het venster tekent zichzelf opnieuw |
| 001 (F1–F7, F9–F11, F13–F20, F22, F23), 019 (F4–F6, F8, F9), 023, 028 | `tests/test_overview_pages.py`: `TestStudentTable`; `test_simple_start.py`: `TestHiding`, `TestEmptyColumns`, `test_no_grouping_…`; uit `test_filters_remembered.py`, `test_filters_fold.py` en `test_own_guilds.py` wat over Overzicht gaat | Regels: `rust/common/domain`; query's: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Zie *Overzicht: wat nog niet over is* |
| 002, 048, 049 | `tests/test_database_upgrade.py` | `rust/local-repository` | `test_pages_open` volgt met de schermen; van `test_fetch_round_works` is het opslaan vertaald, de ronde zelf staat bij 047 |
| 009, 012, 018 (F1–F5), 006 (F12–F17), 027 (Semesters, Gildes, Projecten), 048 (F1, F4) | `tests/test_overview_pages.py`: `TestSemesters`, `TestProjects`, `TestGuilds` (zonder F18, F19); `test_management_bar.py` en `test_guild_colors.py` voor deze drie pagina's | Controle, tellingen en Open-ICT-lijsten: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | – |
| 006 (F1–F11, F18, F20, F22), 007, 019 (F12, F13), 016 (F7), 027 (Coaches, Gildemeesters), 048 (F3) | `tests/test_overview_pages.py`: `TestStaff`, `TestGuilds` (F18); `test_simple_start.py`: `TestAssessors`; uit `test_student_guilds.py` en `test_management_bar.py` wat over deze pagina's gaat | Regels: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Splitsen van bestaande namen stond al bij het opwaarderen |
| 010, 011, 016 (F1–F6), 017, 021, 022, 025 (F1–F4), 027 (Studenten), 083 (F1, F2), 004 (F1, F2) | `tests/test_overview_pages.py`: `TestStudentList`, `TestStudentEdit`; `test_list_inline.py`, `test_make_me.py`; uit `test_student_guilds.py`, `test_track_from_semester.py` en `test_own_period.py` wat over deze lijst en dit formulier gaat | Regels: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Zie *Studenten: wat nog niet over is* |
| 004 (F3–F12), 015 (F5), 011 (Notities), 017 (F4) | `tests/test_student_intake.py`; `test_portflow_link.py`: `TestManualLink` | Regels: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher`; het tekstvak met meer regels: `rust/common/ui` | `test_after_excel_import`: de Excel-import is uitgesteld |
| 024 (zonder E1), 026, 049 (F1), 072 (zonder de pagina's Evaluaties en Aanwezigheid), 001 (F8), 022 (F2), 027 (Kolommen, Keuzelijsten) | `tests/test_columns_choices.py`, `test_custom_in_edit.py`, `test_tribe.py` | Regels: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | `TestExcelImport`: de Excel-import is uitgesteld; `test_migration_of_text_values`: dat is van vóór versie 0.9.0; `test_reset_refills_standard`: volgt met Alles verwijderen (014, fase 6) |
| 030, 052, 032, 059 (F2–F5), 041 (F10), 083 (F3, F5) | `tests/test_to_review.py`, `test_colleague_requests.py`, `test_student_page.py`, `test_self_assessment.py` | Regels: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Zie *Evaluaties: wat nog niet over is* |
| 037 (zonder F5, F9, F10) | `tests/test_evaluation_panel.py`; `test_general_texts.py`: `TestParsing`, `TestFetchRound`, `TestPanel` | Veilige opmaak en het gesprek per verzoek: `rust/common/domain`; het ophalen: `rust/common/sync` en `rust/remote-repository`; opslag: `rust/local-repository`; het venster: `rust/common/ui` en `rust/dashboard-teacher` | `test_evidence_dot_…` volgt met de bewijsstukken (034); `TestAdvice` staat bij het AI-overzicht (040), namen verbergen bij 033 |
| 034, 035, 036, 038, 043 | `tests/test_evidence.py`, `test_feedback.py`, `test_evidence_detail.py`, `test_evidence_files.py`; `test_evaluation_panel.py`: `test_evidence_dot_…` | Regels en teksten: `rust/common/domain`; ophalen: `rust/common/sync` en `rust/remote-repository`; opslag en bestanden: `rust/local-repository`; pdf en afbeelding: `rust/common/ui`; het venster: `rust/dashboard-teacher` | `Range` en andere vragen van de browser vervallen; namen verbergen staat bij 033, de AI bij 040 |
| 055 (zonder het AI-overzicht), 078, 039 (F1, F5, F6), 073 (F0), 037 (F9) | `tests/test_evaluation_page.py`, `test_evaluation_split.py`; `test_general_texts.py`: `TestEvaluationPage` | LEF-teksten, vermeldingen en het concept: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Het AI-overzicht staat hieronder, bij 040 |
| 073, 074 | `tests/test_portflow_send.py`; `test_naar_portflow.py`: `SummaryTest` en wat van `LoginWindowTest` en `ConnectionTest` over het openen gaat | Wat er verstuurd wordt en de samenvatting: `rust/common/domain`; versturen: `rust/common/sync` en `rust/remote-repository`; openen in de inlogbrowser: `rust/common/login`; het venster: `rust/dashboard-teacher` | Experiment E1 (074), een testlink voor één gebruiker, vervalt |
| 080 | `tests/test_feedback_requests.py` | Regels, lijst en pagina: `rust/common/domain`; ophalen, versturen en afronden: `rust/common/sync` en `rust/remote-repository`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Namen verbergen (F10) staat bij 033; een pagina zonder JavaScript (F11) vervalt |
| 040 (zonder Claude: F13–F17, F22), 042, 050, 064, 067, 070, 075, 037 (F10), 055 (F2) | `tests/test_ai_advice.py` (zonder `TestClaude` en `TestClaudeVisibility`), `test_ai_log.py`, `test_settings_ai_section.py`; `test_general_texts.py`: `TestAdvice` | De vraag, de opdracht, de vervangen namen, de voortgang en de instellingen: `rust/common/domain`; het gesprek met Ollama, teksten uit bestanden en het werk op de achtergrond: `rust/dashboard-teacher/ollama-agent`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Claude wacht op open vraag 4; `test_reset_…` volgt met Alles verwijderen (014, fase 6) |
| 029, 044, 046 (F9), 051, 053, 056, 057, 065, 066, 068, 082 | `tests/test_timeline.py`, `test_colour_scheme.py`, `test_settings_sections.py`, `test_workload.py`, `test_table_columns.py`, `test_evaluations_layout.py`, `test_parts_order.py` | Grafieken, werkvoorraad, indeling en kleuren: `rust/common/domain`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | Tests over formulieren, adressen en de pagina zonder JavaScript vervallen; de groep Onderhoud in Instellingen (053) volgt in fase 6 |
| 084 | `tests/test_my_assessments.py` | Regels en het stroomdiagram: `rust/common/domain`; het ophalen van weigeringen: `rust/common/sync` en `rust/remote-repository`; opslag: `rust/local-repository`; het venster: `rust/dashboard-teacher` | – |
| 033, 080 (F10) | `tests/test_hide_names.py` | Namen vervangen: `rust/common/domain`; verbergen in alles wat het venster leest: `rust/local-repository`; het venster: `rust/dashboard-teacher` | De tests over HTML vervallen |
| 060, 061, 069 | `tests/test_sidebar_collapse.py`, `test_settings_place.py`; `test_portflow.py`: de tests over de profielfoto | De foto: `rust/common/login` en `rust/remote-repository`; de keuzes: `rust/common/domain`; het venster: `rust/dashboard-teacher` | Uitklappen met Tab (061, F4): de menu-items zijn niet met het toetsenbord te kiezen. `test_reset_brings_back_the_default` volgt met Alles verwijderen (014, fase 6) |

#### Studenten: wat nog niet over is

| Onderdeel | Fase |
|---|---|
| De Excel-import (013; 024, E1): de gebruiker heeft hem zelf nooit gebruikt | Later |
| "Ingevuld uit Portflow op …" (079) | 6 |

#### Evaluaties: wat nog niet over is

| Onderdeel | Fase |
|---|---|
| Notities (058) en exporteren (054) op de studentpagina | 6 |

#### Overzicht: wat nog niet over is

| Onderdeel | Fase |
|---|---|
| Potlood voor notities (058) | 6 |

De zijbalk toont alleen pagina's die er al zijn.

De Rust-app opent databases vanaf versie 0.9.0, de eerste release. Een eigen kolom Tribe wordt één keer overgenomen (072, F5). Ook de omzettingen van de AI-opdracht (067, 075) en van de kolommen naar één lijst (082) zijn er.

Nieuw, want niet gevonden in de Python-tests: het token volgt geen doorverwijzing en is niet zichtbaar in foutmeldingen (F6, `rust/remote-repository` en `rust/common/domain`).

## Schermen

De bestaande ontwerpen en [design-system.md](../../docs/design-system.md) blijven gelden; er is geen nieuw ontwerp. Wat in een eigen venster anders moet dan in een browser, komt in de spec van die functie, vóór de bouw.

## Data

- **Bron:** dezelfde als nu: de Portflow API en de lokale database ([gegevensmodel.md](../../docs/gegevensmodel.md)).
- **Verversen:** ongewijzigd ([architectuur.md](../../docs/architectuur.md#verversen)).
- **Privacy:** ongewijzigd. Het gezamenlijke bestand (F4) houdt rechten `600`; de twee reservekopieën bevatten geen token en geen sleutel van Claude.

## Technische eisen

### Modules

De Rust-code staat in deze repository in een eigen map `rust/`, met daarin een eigen `Cargo.toml`, zodat de hoofdmap overzichtelijk blijft zolang beide versies bestaan.

| Map | Inhoud | Mag gebruiken |
|---|---|---|
| `common/domain` | Begrippen, vaardigheden, voortgangsregels; geen venster, SQL of HTTP | – |
| `common/login` | Browsers vinden en besturen, token opvangen, toestanden van de verbinding | `domain` |
| `common/sync` | Ophaalronde: wat ophalen, overslaan en opnieuw proberen | `domain` |
| `common/ui` | Kleuren, lettertype en gedeelde onderdelen in GPUI | `domain` |
| `local-repository` | SQLite: tabellen, bijwerken van oude versies, alle queries | `domain` |
| `remote-repository` | Portflow API met reqwest | `domain` |
| `dashboard-teacher` | Programma voor coach en gildemeester | alles hierboven, `ollama-agent` |
| `dashboard-teacher/ollama-agent` | AI-overzicht via Ollama; geen venster | `domain` |
| `dashboard-student` | Programma voor de student | alles hierboven, behalve `dashboard-teacher` en `ollama-agent` |

- `domain` beschrijft in traits wat de opslag en Portflow moeten kunnen; `local-repository` en `remote-repository` vullen die in. Zo zijn `login` en `sync` te testen zonder database of internet, en kan er later een andere database achter.
- De voortgangsregels staan op één plek, in `domain`.
- Netwerk en database draaien buiten de tekendraad, zodat het venster blijft reageren.

### Dependencies

| Crate | Waarvoor |
|---|---|
| `gpui`, `gpui_platform` | Venster en tekenen |
| `reqwest` | HTTP naar Portflow en Ollama |
| `rusqlite` (met meegeleverde SQLite) | Database |
| `tungstenite` | Browsers besturen: Chrome en Edge via het Chrome DevTools Protocol (vervangt Playwright), Firefox via WebDriver BiDi zoals nu |
| `serde_json` | JSON |
| `jiff` | Tijdzones en datums; de standaardbibliotheek van Rust kent alleen de klok |
| `base64` | De vervaltijd uit het token lezen, en de profielfoto bewaren |
| `unicode-normalization` | Namen van doelen en personen vergelijken zonder accenten; de standaardbibliotheek kan dat niet |
| `unicode-segmentation` | In een tekstveld per zichtbaar teken bewegen en wissen, ook bij accenten en emoji; GPUI gebruikt hem zelf ook |
| `async-channel` | Het venster laten weten dat de verbinding veranderd is; GPUI gebruikt hem zelf ook |
| `rustix` (niet op Windows) | Zien of er nog een Firefox openstaat met ons profiel |
| `hayro` | Pdf-pagina's als afbeelding tekenen, in het venster, en de tekst eruit lezen voor het AI-overzicht; zuiver Rust. `gpui-pdf` past niet: die bouwt op `gpui-pre`, een andere versie van GPUI |
| `flate2` | Word-, PowerPoint- en Excel-bestanden uitpakken voor het AI-overzicht; het lezen van de zip zelf is eigen code |
| `roxmltree` | De XML in die bestanden lezen |
| `tokio` | De antwoorden van Ollama lezen terwijl ze binnenkomen, met *Stoppen* en een wachttijd; `reqwest` heeft het al nodig |
| `image` (zonder formaten) | Een getekende pdf-pagina doorgeven aan GPUI, dat afbeeldingen in dit type wil; GPUI gebruikt hem zelf ook |

Elke volgende dependency komt met reden in [architectuur.md](../../docs/architectuur.md#techstack). Die tabel wordt pas aangepast als deze spec is goedgekeurd.

### Bouwproef (2026-12-31)

Op Ubuntu 26.04 met Rust 1.101 bouwen gpui 0.3.0, reqwest 0.13.6, rusqlite 0.44.0 en tungstenite 0.30.0 samen. Een GPUI-test en een HTTP-test slaagden zonder scherm. Zonder `libfontconfig-dev` lukte dat alleen met `RUST_FONTCONFIG_DLOPEN=1`. **Nog niet bewezen:** een venster openen, bouwen op NixOS, macOS en Windows, en een browser besturen vanuit Rust.

### Grootste risico's

- **Inloggen zonder Playwright.** Portflow draait in een frame binnen Canvas; het token moet uit de verzoeken van dat frame komen. Daarom komt dit meteen in fase 1.
- **HTML uit Portflow.** Teksten van evaluaties en bewijsstukken zijn HTML; GPUI toont geen HTML. Er is een eigen weergave nodig voor de eenvoudige opmaak die het dashboard nu al overhoudt na het opschonen.
- **Verspreide SQL.** De queries staan nu in vrijwel alle Python-modules en verhuizen naar één module.

## Open vragen

Te beantwoorden vóór de fase waarin ze spelen:

- [x] **1. Dashboardbrowser (fase 1, spec 045).** De keuze in welke browser het dashboard opent, vervalt. Er blijft één instelling: in welke browser het inloggen gebeurt (besluit gebruiker, 2026-12-31).
- [x] **2. Lettertype (fase 1, spec 002).** DM Sans staat hier als `woff2`, een formaat voor browsers. Voor GPUI is hetzelfde lettertype als `ttf` gemaakt, één bestand per dikte (400, 600 en 800), in `rust/common/ui/assets/fonts/`. De licentie staat dat toe. Akkoord van de gebruiker op 2026-12-31.
- [x] **3. Video (fase 3, spec 038).** Eerst openen in het standaardprogramma van de computer (akkoord 2026-12-31). `gpui-mpv` past bij deze GPUI-versie, maar is heel nieuw (0.1.1) en heeft mpv nodig op elke computer.
- [x] **4. Claude (fase 4, spec 040).** Vervalt: het blijft alleen Ollama, omdat het om studentgegevens gaat en er geen overeenkomst met Anthropic is (besluit gebruiker, 2027-01-02).
- [ ] **5. Installeren en bijwerken (fase 6, spec 020).** Hoe krijgen gebruikers op macOS en Windows het programma, en hoe voorkomen we de waarschuwing voor niet-ondertekende programma's?
- [x] **6. Aantal vermogens bij afstuderen.** Vijf (LU1–LU5), zoals in [leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md#overzicht).
- [ ] **7. Controleren op NixOS (F2).** `clippy` en `rustfmt` 1.100.0 staan niet kant-en-klaar in de cache van NixOS. Zelf compileren vraagt bijna 4 GB geheugen en mislukte op de laptop van de gebruiker (7,6 GB). Daarom zitten ze niet meer in de standaard `nix-shell`, en werken `make check` en `make format` daar niet. Zo laten en F2 aanpassen, of een kant-en-klare toolchain gebruiken via een extra externe bron, zoals `rust-overlay`?

Beantwoord op 2026-12-31: vaste tien vaardigheden, eerst samenvoegen met upstream, fasen en modules (Beheer naar fase 2), pdf in het venster.

## Logboek

- 2026-12-31 – spec aangemaakt op verzoek van de gebruiker; bouwproef toegevoegd
- 2026-12-31 – plek van de code vastgelegd; open vragen 1 en 2 ingevuld na vergelijking met upstream
- 2026-12-31 – vragen beantwoord door de gebruiker; Beheer naar fase 2, PWA vervalt, pdf in het venster met een crate
- 2026-12-31 – upstream main samengevoegd (spec 002 F19–F24 en spec 083); in bouw, fase 0
- 2026-12-31 – fase 0 gebouwd: `rust/`, `Makefile`, `shell.nix`. F1 en F3 gecontroleerd op Ubuntu (`make check`, met `RUST_FONTCONFIG_DLOPEN=1`). F2 nog open: `nix-shell` en het echte venster zijn niet geprobeerd; op de bouwcomputer ontbreken `libxcb`, `libxkbcommon` en `libxkbcommon-x11` om te linken
- 2026-12-31 – fase 0 akkoord; vragen 3 en 6 beantwoord
- 2026-12-31 – fase 1 begonnen: de toestanden van de verbinding, het kiezen van de inlogbrowser en de controle van het token bij Portflow, met tests. Nog niet verbonden met een echte browser, database of scherm. De inlogbrowser die open blijft (spec 074) zit er nog niet in
- 2026-12-31 – vraag 1 beantwoord: alleen de keuze van de inlogbrowser blijft
- 2026-12-31 – database: openen, oude versies bijwerken en een kopie zonder token maken, met tests (F4). De app maakt die kopie nog niet zelf
- 2026-12-31 – inloggen aangesloten: Chrome, Edge en Firefox besturen, de kopie van de database in `data/rust/`, en een eerste scherm met status, verbinden, annuleren, verbreken en de keuze van de browser. Gecontroleerd met een echte Chromium 161 en Firefox 150 zonder zichtbaar venster, op een nagemaakte pagina met een frame van een andere site; het dashboardvenster zelf op een virtueel scherm. **Nog niet gecontroleerd:** inloggen bij de echte Portflow, Edge, `nix-shell`. **Nog niet gebouwd:** token plakken, de inlogbrowser die open blijft (spec 074), het inlogvenster naar voren halen (spec 003, F18) en de instellingenpagina
- 2026-12-31 – tijdens het inloggen staat er op de eigen computer een poort open waarmee Chrome of Edge te besturen is. Bij Firefox was dat al zo; Playwright gebruikte voor Chrome en Edge een directe verbinding zonder poort
- 2026-12-31 – token plakken toegevoegd (spec 003, F5), met een eigen tekstveld in `common/ui`, gebaseerd op het voorbeeld van GPUI. Het veld is één regel in plaats van drie; na gebruik wordt het leeggemaakt
- 2026-12-31 – de inlogbrowser blijft open, met het vinkje om dat uit te zetten (spec 074, F9–F12). Gecontroleerd met een echte Chromium en Firefox op de nagemaakte pagina; minimaliseren is nog niet gezien, want het virtuele scherm heeft geen vensterbeheer. Twee verschillen met de Python-app: mislukt of stopt een eerste poging, dan sluit de browser in plaats van open te blijven, en is inloggen nodig tijdens het verversen, dan komt het tabblad met de inlogpagina naar voren in plaats van het eerste tabblad
- 2026-12-31 – voortgangsregels in `common/domain`, met de lijst van vaardigheden als invoer. Naast de vertaalde tests vergeleken met de Python-versie op 8000 willekeurige, verzonnen studenten: geen verschillen
- 2026-12-31 – `nix-shell` zonder `clippy` en `rustfmt`, want het compileren daarvan liep vast op de laptop van de gebruiker (open vraag 7). Op NixOS gecontroleerd: `nix-shell` start en `make help` werkt; het bouwen en het venster nog niet
- 2026-12-31 – de gebruiker heeft op NixOS gebouwd en meldt dat het inloggen bij de echte Portflow werkt. Met welke browsers is nog niet genoteerd; Edge en de open inlogbrowser over langere tijd blijven te controleren (F5)
- 2026-12-31 – de ophaalronde gebouwd (specs 005, 015, 019, 041, 047 en 063), met de knop *Verversen* voorlopig op het verbindingsscherm. Getest met een nagemaakte Portflow, **nog niet met de echte**. Automatisch verversen haalt tot het Overzicht er is alle zichtbare studenten op
- 2026-12-31 – de ophaalronde slaat nog niet op: feedbackverzoeken (080) en algemene teksten (037), fase 3; afwijzingen (084), fase 5; de volledige ronde na een nieuwe versie (077), fase 6; aanvullen uit Portflow (079), later. Bij die functies moet de eerste ronde ook ongewijzigde studenten meenemen als dat nodig is
- 2026-12-31 – twee verschillen met de Python-app: de vingerafdruk van een portfolio (047) wordt anders berekend, dus de eerste ronde op een gekopieerde database haalt iedereen één keer volledig op; en stopt een ronde door een onverwachte fout, dan staat dat er tot de volgende ronde bij, waar de Python-app niets toont
- 2026-12-31 – de gebruiker meldt dat ook het ophalen bij de echte Portflow werkt
- 2026-12-31 – het Overzicht gebouwd: zijbalk, bovenbalk met de status van Portflow (met paneel) en *Verversen*, de tabel met filters, zoeken, sorteren, groeperen, kolommen, legenda en verbergen, en een pagina Instellingen (inlogbrowser, automatisch verversen, semesterperiode). Verversen haalt op het Overzicht alleen de studenten in de tabel op (041), automatisch verversen volgt de filters (063, F8). De tabel is vergeleken met de Python-versie op de demodata, met alle combinaties van wie, groepering en drie filters: geen verschillen. Bekeken op een virtueel scherm met verzonnen gegevens; **nog niet door de gebruiker**
- 2026-12-31 – verschillen met de Python-app op het Overzicht: ~~de kop van de tabel blijft staan bij het scrollen~~ (vervallen op 2027-01-02); het aantal studenten staat naast de groepsnaam, omdat het rechts buiten beeld kan vallen; een student in twee gildegroepen telt onderaan één keer; studenten zonder waarde staan bij oplopend sorteren achteraan; de lege toestand verwijst naar Portflow, omdat *Studenten toevoegen* er nog niet is; datums typ je als `01-09-2026`
- 2026-12-31 – het inlogvenster naar voren halen (003, F18) is niet gebouwd: dat geldt voor macOS en Windows en is op de bouwcomputer niet te testen
- 2026-12-31 – begonnen met fase 2: de pagina's Semesters, Gildes en Projecten onder *Beheer*, met de beheerbalk, toevoegen (ook de Open-ICT-lijsten), bewerken en verwijderen met bevestiging. Bekeken op een virtueel scherm met verzonnen gegevens; **nog niet door de gebruiker**
- 2026-12-31 – verschillen met de Python-app bij Beheer: de kleur van een gilde typ je (`#909DB9`) of kies je uit de LEF-kleuren, omdat GPUI geen kleurkiezer heeft, en een ongeldige kleur geeft een melding; de vraag bij verwijderen staat altijd in beeld, met de knop *Definitief verwijderen*; bij één student staat er "zit" in plaats van "zitten"; de knop op de keuzepagina van Projecten heet *Project aanmaken*
- 2026-12-31 – de gebruiker is akkoord met de `ttf`-bestanden van DM Sans (open vraag 2)
- 2026-12-31 – Coaches en Gildemeesters gebouwd: kaarten, toevoegen (uit Portflow, namen, de Open-ICT-gildemeesters), bewerken met gildes en uitsluiten, en de rol verwijderen. De aantallen studenten en meetellende evaluaties zijn op de demodata gelijk aan die van de Python-app. Bekeken op een virtueel scherm; **nog niet door de gebruiker**
- 2026-12-31 – verschillen met de Python-app: bij *Namen typen of plakken* komen de namen één voor één in een lijst (Enter, of *Plakken* voor een gekopieerde lijst), omdat er nog geen tekstvak met meer regels is; de waarschuwing bij een onbekende naam staat daar direct bij, zonder extra vinkje; de uitleg zonder coaches of gildemeesters zegt dat beoordelaars vanzelf bijkomen (019, F11); verwijder je jezelf, dan zegt de vraag dat je eigen evaluaties blijven meetellen
- 2026-12-31 – Beheer › Studenten gebouwd: de lijst met keuzelijsten die meteen bewaren, het formulier voor bewerken en toevoegen, en verbergen. In het Overzicht staan de knop "+ Student toevoegen" en het icoontje om jezelf coach of gildemeester te maken. Bekeken op een virtueel scherm; **nog niet door de gebruiker**
- 2026-12-31 – verschillen met de Python-app: "+ Student toevoegen" opent meteen het formulier, omdat dat nu de enige manier is; een nieuwe student wordt pas bij Verversen aan Portflow gekoppeld, niet direct bij opslaan; een coach zonder die rol en een semester dat niet in de lijst staat, blijven in het formulier staan en verdwijnen dus niet bij opslaan; datums typ je als 01-09-2026
- 2026-12-31 – de gebruiker stelt de Excel-import (013; 024, E1) uit: hij gaat van fase 2 naar *Later*
- 2026-12-31 – Beheer › Kolommen en Keuzelijsten gebouwd, eigen kolommen invullen in beide tabellen en in het studentformulier, filteren en groeperen op eigen keuzelijsten, en Tribe als kolom, filter, groepering en keuze bij "wie". Een eigen keuzelijstkolom "Tribe" wordt bij de eerste start één keer overgenomen. Bekeken op een virtueel scherm; **nog niet door de gebruiker**
- 2026-12-31 – verschillen met de Python-app: een percentage of tekst in de tabel wordt een invulveld na een klik; Enter of ergens anders klikken bewaart, Escape niet, en een ongeldige waarde blijft staan met de reden erboven; de vraag bij verwijderen staat direct onder de regel
- 2026-12-31 – een tekstvak met meer regels gebouwd, en daarmee Notities in het studentformulier; zelf koppelen aan Portflow in het formulier (015, F5); de keuzepagina bij "+ Student toevoegen" met *Uit Portflow kiezen* en *Handmatig invoeren* (004, F3–F12). Een nieuwe student wordt nu ook meteen bij opslaan gekoppeld (017, F4). Bekeken op een virtueel scherm; **nog niet door de gebruiker en niet met de echte Portflow**
- 2026-12-31 – verschillen met de Python-app: na *Uit Portflow kiezen* kom je in Beheer › Studenten met de melding, niet in het Overzicht; delen twee studenten met dezelfde naam een portfolio, dan staat in de keuzelijst voor koppelen het portfolionummer erbij; bij een andere koppeling waarschuwt het formulier dat de opgehaalde evaluaties vervallen; is er al een andere niet-gekoppelde student met dezelfde naam, dan wordt een nieuwe student niet vanzelf gekoppeld
- 2026-12-31 – fase 2 is gebouwd
- 2026-12-31 – begonnen met fase 3, het leesdeel: de pagina *Evaluaties* met *Te beoordelen door mij* en *door collega* en het aantal in de zijbalk (030, 052), en de studentpagina (032) met de regel *Assessment* (059). Bekeken op een virtueel scherm met verzonnen gegevens; **nog niet met de echte gegevens van de gebruiker**
- 2026-12-31 – verschillen met de Python-app: de keuze "wie" staat bij *Te beoordelen door collega*, het enige onderdeel dat haar nu gebruikt; op de studentpagina staan semester, project, rol, gilde en coach in één regel boven de tabel in plaats van in kolommen; zijn de verzoeken aan de gebruiker nog nooit opgehaald, dan heeft elke openstaande evaluatie op de studentpagina het label "aan jou", net als de blauwe cellen in de tabel
- 2026-12-31 – het zijpaneel (037): een klik op een cel, een blokje of een verzoek toont de teksten van de student en de beoordelaars, met de algemene toelichting. De ophaalronde bewaart die algemene teksten nu ook, ook van studenten bij wie niets veranderde. Bekeken op een virtueel scherm met verzonnen gegevens; **nog niet met de echte Portflow**
- 2026-12-31 – verschillen met de Python-app: tekst in het paneel is niet te selecteren of te kopiëren, want GPUI heeft daar geen onderdeel voor; cursieve tekst staat er gewoon recht, omdat de cursieve DM Sans niet is meegeleverd
- 2026-12-31 – bewijsstukken en feedback (034, 035, 036, 038, 043): de tijdlijn onder de weken, en het zijpaneel met de tekst, de bestanden en het gesprek. Een pdf staat er per pagina, met ‹ en ›; een video opent in het programma van de computer, pas als je op *Afspelen* klikt. *Downloaden* opent het origineel in de browser. Bestanden staan in `data/rust/bestanden`, met dezelfde grenzen als in de Python-app. Bekeken op een virtueel scherm met verzonnen gegevens en een verzonnen pdf; **nog niet met de echte Portflow**
- 2026-12-31 – hersteld: het muiswiel schoof brede tabellen opzij in plaats van de lijst omlaag
- 2026-12-31 – de evaluatiepagina (055, 078): links de toelichting en een tabblad per genoemd bewijsstuk, rechts de eigen beoordeling, die als concept op deze computer blijft. Een regel op *Evaluaties* en op de studentpagina opent deze pagina. Bekeken op een virtueel scherm met verzonnen gegevens; **nog niet met de echte Portflow**
- 2026-12-31 – versturen naar Portflow (073, 074): *Bewerken in Portflow*, *als concept* en *definitief indienen*, elk na een samenvatting en een bevestiging; wat al in Portflow staat, blijft staan tenzij de gebruiker *Overschrijven* aanvinkt. De inlogbrowser toont de evaluatie en gaat na indienen in Portflow uit beeld. Een verzoek dat iets wijzigt, wordt nooit vanzelf herhaald. Getest met een nep-Portflow en een nep-browser; **nog niet met de echte Portflow en een echte browser**
- 2026-12-31 – net als in de Python-app start het ophalen van de samenvatting de beoordeling in Portflow (status *bezig*), vóór de bevestiging; ingevuld wordt er dan nog niets
- 2026-12-31 – hersteld: een lange tooltip was te laag voor zijn tekst
- 2026-12-31 – feedbackverzoeken aan de gebruiker (080): menu-item met aantal, lijst, pagina met eigen antwoord als concept, versturen en afronden na een bevestiging, en de instelling. Verschillen met de Python-app: datums als 24-12-2026; de uitleg staat onder in de kaart; opmerkingen die Portflow als verborgen aanmerkt, blijven weg (zoals bij 035); staan feedbackverzoeken uit, dan is er geen pagina die dat meldt, want het menu-item is er dan niet. Fase 3 is hiermee klaar, op het AI-overzicht na (fase 4). **Versturen en afronden zijn nog niet met de echte Portflow geprobeerd**
- 2026-12-31 – het AI-overzicht met Ollama (040, 042, 050, 064, 067, 070, 075): het tabblad op de evaluatiepagina met modelkeuze, voortgang, stoppen en vervolgvragen; de sectie in Instellingen; de pagina *AI-overzicht instellen* met de vier stappen, de opdracht en het logboek. Bekeken op een virtueel scherm met een nagemaakte Ollama; **nog niet met een echt model**. Het werkgeheugen uitlezen is alleen op Linux gecontroleerd
- 2026-12-31 – verschillen met de Python-app bij het AI-overzicht: Claude is er niet (open vraag 4); een overzicht dat Claude eerder maakte, blijft leesbaar, maar je kunt er geen vraag over stellen. Past het materiaal niet, dan vallen eerst de afbeeldingen weg en pas daarna de inhoud van bewijsstukken. Stopt Ollama midden in een antwoord, dan is dat een fout en geen half overzicht. In het logboek heet het onderwerp *Overzicht* in plaats van *Advies*. De keuzes bij *De laptop ontlasten* bewaren meteen, met vaste keuzes voor de wachttijd (5 tot 60 minuten)
- 2026-12-31 – fase 4 is gebouwd, op Claude na
- 2026-12-31 – fase 5: de onderdelen van Overzicht en Evaluaties met hun grafieken, de kleurschema's, kolommen en volgorde, en Instellingen in secties die open- en dichtklappen (029, 044, 046 F9, 051, 053, 056, 057, 065, 066, 068, 082). Bekeken op een virtueel scherm met verzonnen gegevens; **nog niet door de gebruiker**
- 2026-12-31 – verschillen met de Python-app bij die onderdelen: keuzes in Instellingen bewaren meteen, zonder knop Opslaan en "✓ Opgeslagen"; eigen kleuren kies je uit een palet, omdat GPUI geen kleurkiezer heeft; *Inloggen bij Portflow*, *Automatisch verversen* en *Feedbackverzoeken* zijn eigen secties
- 2026-12-31 – *Mijn beoordelingen* (084), met het stroomdiagram en de statistieken. De eerste ronde na deze versie zoekt per geweigerd verzoek op wie het weigerde. **Dat is nog niet met de echte Portflow geprobeerd**
- 2026-12-31 – namen verbergen (033): alles wat het venster uit de database leest, gaat langs één plek die de namen vervangt; de ophaalronde, het versturen en de AI werken met de echte namen. Wat je typt terwijl de namen verborgen zijn, wordt met de echte naam bewaard en verstuurd ("Student 3" wordt weer de naam). Verschillen met de Python-app: ook een beoordelaar die niet in de lijst met coaches en gildemeesters staat, krijgt een nummer; wie al een nummer heeft, houdt het zolang de namen verborgen zijn. Net als daar blijven namen zichtbaar in bestanden (pdf, afbeelding), losse voornamen en namen van studenten bij *Uit Portflow kiezen* die nog niet in het dashboard staan
- 2026-12-31 – het gebruikersmenu met de profielfoto (060), de zijbalk die inklapt (061) en de plek van *Instellingen* (069). *Instellingen* staat nu standaard in het menu achter de avatar. De profielfoto is **nog niet met de echte Portflow geprobeerd**
- 2026-12-31 – hersteld: ingeklapte filters verbergen nu ook de knop "+ Student toevoegen", en bij Studenten de beheerbalk, "wie" en de pennetjes (028, F1, F2 en F7)
- 2026-12-31 – fase 5 is gebouwd
- 2027-01-02 – na feedback van de gebruiker: de tabellen op Overzicht, Evaluaties en Studenten zijn zo hoog als het aantal studenten; de pagina scrolt, niet de tabel. De kop van de tabel schuift daardoor mee uit beeld, zoals in de Python-app
- 2027-01-02 – na feedback van de gebruiker: de zijbalk klapt weer vloeiend in en uit (0,15 seconde, 061), ook bij een klik op Inklappen en Uitklappen
- 2027-01-02 – na feedback van de gebruiker: door een pdf scrol je; alle pagina's staan onder elkaar (038). Alleen de pagina's rond wat in beeld is, worden getekend, omdat een afbeelding veel geheugen kost. *Groot bekijken* begint bij de pagina die je las
- 2027-01-02 – Claude vervalt in de Rust-versie (open vraag 4); een overzicht dat Claude eerder maakte, blijft leesbaar. Fase 4 is hiermee klaar
- 2027-01-02 – eerste ronde van de UX-review gebouwd; de Rust-versie wijkt daarmee bewust af van de Python-app ([spec 087](../087-ux-review/spec.md), R1–R6)
- 2027-01-02 – het venster heeft het logo van het dashboard: op Linux met X11 vanzelf, op Wayland na `make shortcut` (zet het dashboard met logo in het menu van de gebruiker). Op Windows en macOS komt het logo met de installatie (020, fase 6). De pijl bij Verversen draait weer tijdens een ronde (047, F7)
- 2027-01-02 – één database voor beide apps (F4, besluit gebruiker). Getest met verzonnen gegevens; daarna openden beide Python-versies (`main` en `feature/agentic`) het samengevoegde bestand zonder fouten
