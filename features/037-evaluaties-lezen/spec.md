# 037 – Evaluaties lezen in een zijpaneel

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-05

## Doel

Als **coach** of **gildemeester** wil ik op een evaluatie kunnen klikken en in een zijpaneel lezen wat de student in zijn zelfevaluatie schreef en wat de coach of beoordelaar erop antwoordde, op dezelfde manier als de feedbackvragen en reacties ([spec 035](../035-feedbackvragen/spec.md)). Zo hoef ik voor een coachgesprek niet naar Portflow.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Evaluatie, zelfevaluatie, beoordeling, evaluatieverzoek ([begrippen.md](../../docs/begrippen.md)); openstaande evaluatie `?` ([voortgangsregels.md](../../docs/voortgangsregels.md#openstaand))

## Functionele eisen

- [x] **F1 – Teksten bewaren bij Verversen.** De ophaalronde ([spec 005](../005-gegevens-ophalen/spec.md)) bewaart voortaan per feedback item ook de **tekst** (de toelichting van de student bij een zelfevaluatie, of de beoordeling door de coach of beoordelaar). Die tekst zit al in wat Verversen ophaalt; er komen geen extra verzoeken bij. *Dit wijzigt spec 005, F2, waarin toelichtingsteksten bewust niet werden bewaard (keuze van de gebruiker, 2026-11-18).*
- [x] **F2 – Zijpaneel per evaluatieverzoek.** Een klik op een evaluatie opent rechts een zijpaneel (hetzelfde paneel als bij de feedback) met het **hele evaluatieverzoek**: de titel en datum van indienen, en per vaardigheid in het verzoek (in de volgorde OC … RE) als gesprek:
  - de **zelfevaluatie** van de student (niveau dat hij zichzelf geeft, als dat er is, datum, tekst);
  - de **beoordeling(en)**: wie, rol (coach, gildemeester, overig), niveau, datum, tekst;
  - nog niet beoordeeld: "Nog niet beoordeeld."
  - *Acceptatie:* een klik op "OC 1" van een verzoek met OC en KO toont het verzoek met voor OC en KO de zelfevaluatie en de beoordeling.
- [x] **F3 – Waar je klikt.**
  - de **blokjes** in "Evaluaties per week" op de studentpagina ([spec 032](../032-studentpagina/spec.md));
  - de **cellen** (niveaulabels) in de tabellen op Overzicht, Evaluaties en de studentpagina; een cel met meer evaluaties (bijvoorbeeld `1/2`) toont alle verzoeken van die vaardigheid onder elkaar, het nieuwste bovenaan. De details bij hover blijven bestaan;
  - de **stippen** in "Bewijsstukken per vaardigheid" ([spec 034](../034-bewijsstukken-tijdlijn/spec.md)): het paneel toont alleen het **bewijsstuk** (naam, soort, vaardigheden, bij tekst de tekst zoals in [spec 036](../036-bewijsstuk-lezen/spec.md)) met de feedbackvragen en reacties erop; geen evaluaties. Bij een stip met meer bewijsstukken staan ze onder elkaar. *Gewijzigd 2026-11-18 op verzoek van de gebruiker: eerst stonden hier ook de evaluaties van de gekoppelde vaardigheden, dat was te veel informatie.*
- [x] **F4 – Veilig tonen.** Teksten worden getoond met alleen eenvoudige opmaak, zoals in [spec 036](../036-bewijsstuk-lezen/spec.md), F4.
- [x] **F5 – Namen verbergen.** Met Namen verbergen ([spec 033](../033-namen-verbergen/spec.md)) aan geldt de vervanging ook in dit paneel.
- [x] **F6 – Zonder tekst.** Is een evaluatie opgehaald vóórdat de teksten bewaard werden, of heeft hij geen tekst, dan staat er "(geen tekst)"; na de volgende Verversen staan de teksten erbij.

#### Algemene toelichting (toegevoegd 2026-12-05)

Naast de tekst per vaardigheid kent Portflow twee algemene teksten bij een evaluatieverzoek. Een student schrijft zijn zelfevaluatie soms alleen in de algemene tekst; die bleef tot nu toe onzichtbaar (gemeld door de gebruiker: verzoek "reflecteren", ingediend 25-11-2026, zonder tekst bij RE).

- [x] **F7 – Algemene teksten bewaren bij Verversen.** Verversen bewaart voortaan ook:
  - de **toelichting bij het verzoek**: wat de student schreef bij het versturen (§4.12, `note`), voor elk verzoek van de student, niet alleen voor verzoeken aan de gebruiker;
  - de **algemene toelichting** van elke ingevulde evaluatie: de zelfevaluatie van de student en elke beoordeling (§4.15, `comment`), met wie, rol en datum.

  Beide lijsten haalt Verversen al voor iedereen op ([spec 047](../047-sneller-verversen/spec.md)); er komen geen extra verzoeken bij. De teksten worden bij elke Verversen bijgewerkt, ook bij een student die verder niet veranderd is. Mislukt het ophalen van een portfolio, dan blijven de vorige teksten staan.
- [x] **F8 – Bovenaan in het zijpaneel.** Onder de titel en datum van het verzoek en vóór de vaardigheden staan:
  1. de toelichting bij het verzoek ("toelichting bij het verzoek");
  2. de algemene toelichting van elke ingevulde evaluatie: eerst die bij de zelfevaluatie van de student, dan die van de beoordelaars (oudste eerst), elk met naam, rol (zelfevaluatie, coach, gildemeester, overig, zoals bij F2) en datum.

  Lege teksten worden weggelaten; zijn ze allemaal leeg, dan verandert er niets aan het paneel. F4 (veilig tonen) en F5 (namen verbergen) gelden ook hier.
  - *Acceptatie:* een verzoek met een zelfevaluatie zonder tekst bij RE, maar met een algemene toelichting bij de zelfevaluatie, toont die toelichting boven RE.
- [x] **F9 – Evaluatie voorbereiden.** Op de pagina Evaluatie voorbereiden ([spec 039](../039-evaluatie-voorbereiden/spec.md), F5) staan in het blok "Toelichting van de student" onder de toelichting bij het verzoek ook de algemene toelichtingen van F8 (de zelfevaluatie en eventuele beoordelingen), met vermeldingen als links (spec 039, F6). Bij een verzoek dat niet aan de gebruiker is gericht, staat de toelichting bij het verzoek uit F7 er ook, als Portflow die geeft.
- [x] **F10 – AI-advies.** De algemene toelichtingen van F8 gaan mee in het materiaal voor het AI-advies ([spec 040](../040-ai-advies-niveau/spec.md)), direct na de toelichting van de student, met dezelfde vervanging van namen (spec 040, F3).

### Buiten scope

- Zelf beoordelen of reageren (dat gebeurt in Portflow).
- Evaluaties in het paneel van een bewijsstuk.
- Algemene toelichtingen bij de **eerdere** evaluaties op Evaluatie voorbereiden en in het AI-advies (F9, F10 gaan alleen over het verzoek zelf).

## Schermen

Geen eigen ontwerp: het zijpaneel van [spec 035](../035-feedbackvragen/spec.md).

## Data

- **Bron:** de feedback items die Verversen al ophaalt (`GET /portfolios/{id}/goals/{id}/feedback-items`); de tekst staat in `evaluation.comment` (HTML), live nagekeken bij het bouwen (§4.5 van de API-documentatie).
- **Bewaard:** de tekst per feedback item, in de tabel `evaluations`.
- **Algemene teksten (F7):** de toelichting bij het verzoek uit `GET /portfolios/{id}/progress-review/requests` (`note`, §4.12) en de algemene toelichting per ingevulde evaluatie uit `GET /portfolios/{id}/progress-review/reviews` (`comment`, `role`, `reviewer.name`, `invitation.review_request_id`, `invitation.submitted_at`, §4.15). Bewaard in de tabellen `request_notes` en `review_comments`, per student en portfolio.
- **Privacy:** teksten van studenten en docenten staan alleen in de lokale database; "Alles verwijderen" wist ze; reservekopieën volgen de bestaande regels.

## Technische eisen

- Eén template voor het gesprek per evaluatieverzoek, gebruikt door alle drie de ingangen van F3.
- Tests met een nep-Portflow.
- F7: de teksten worden bewaard op de plek waar Verversen de lijsten al ophaalt (`Fetcher._check`), niet bij het volledig ophalen van een student.

## Open vragen

- [x] Waar klikken: blokjes, tabelcellen en de stippen van de bewijsstukken (F3).
- [x] Teksten: bewaren bij Verversen (F1).
- [x] Inhoud: het hele evaluatieverzoek (F2).
- [x] Een stip van een bewijsstuk: alleen het bewijsstuk met feedbackvragen en reacties (F3; eerst ook de evaluaties van zijn vaardigheden, op 2026-11-18 teruggedraaid).
- [x] Welke algemene tekst: zowel de toelichting bij het verzoek als de algemene toelichting bij elke ingevulde evaluatie (F8, gekozen 2026-12-05).
- [x] Ook die van de beoordelaar: ja (F8).
- [x] Ook op Evaluatie voorbereiden en in het AI-advies: ja (F9, F10).
- [x] Staat de tekst van het gemelde verzoek echt in `comment` van §4.15? Ja: na Verversen toonde het zijpaneel de algemene toelichting van de student (door de gebruiker nagekeken op 2026-12-05).

## Logboek

- 2026-11-18 – spec aangemaakt op verzoek van de gebruiker; vragen beantwoord; status uitgewerkt
- 2026-11-18 – gebouwd. Tekst in `evaluations.text` (`portflow_fetch.parse_feedback_item`, migratie in `db._migrate`); gesprekken per verzoek in `dashboard/evaluation_panel.py`; één template-macro voor het gesprek (`_conversation.html`), gebruikt door `_evaluation_panel.html` (blokjes, cellen) en `_evidence_panel.html` (stippen). Het zijpaneel staat nu in `base.html`, zodat het ook op Overzicht en Evaluaties werkt. Bij de stip staan eerst alle bewijsstukken met hun feedback, daarna één keer de evaluaties van hun vaardigheden (geen herhaling bij meer bewijsstukken). Iemand die coach én gildemeester is, heet bij een productvaardigheid gildemeester en anders coach. Een evaluatie zonder verzoek (zoals in de demo) opent alleen. Getest in `tests/test_evaluation_panel.py` en met echte gegevens na Verversen
- 2026-11-18 – bekende beperking: Namen verbergen vervangt volledige namen; een voornaam in de tekst zelf (zoals "Hoi Joost" aan het begin van een tekst) blijft staan
- 2026-11-18 – F3 aangepast op verzoek van de gebruiker: een stip toont alleen het bewijsstuk met feedbackvragen en reacties, zonder evaluaties; gebouwd
- 2026-12-05 – uitgebreid op verzoek van de gebruiker: algemene toelichting bij een evaluatie (F7–F10). In de database had de zelfevaluatie van het gemelde verzoek geen tekst en de toelichting bij het verzoek was leeg; de tekst staat dus vermoedelijk in de algemene toelichting van de review (§4.15). Status uitgewerkt
- 2026-12-05 – F7–F10 gebouwd. `portflow_fetch.parse_request_notes` en `parse_review_comments`; `Fetcher._check` bewaart de teksten per student en portfolio in de nieuwe tabellen `request_notes` en `review_comments` (`_save_general_texts`). `evaluation_panel.general_texts` levert ze aan het zijpaneel (macro `general_comments` in `_conversation.html`, sectie "Algemene toelichting"), aan Evaluatie voorbereiden (onder "Toelichting van de student"; bij een verzoek aan een ander de toelichting uit `request_notes`) en aan het AI-advies (in de kop, na de toelichting van de student). Valt de toelichting bij het verzoek nog niet in `request_notes`, dan geldt die uit `received_requests`. Iemand die coach én gildemeester is, krijgt bij een algemene toelichting de rol van de vaardigheden van het verzoek ("gildemeester en coach" bij een mengsel). Namen verbergen kent ook de schrijvers van algemene toelichtingen. Tests in `tests/test_general_texts.py`; in de browser bekeken met verzonnen gegevens. Nog niet met echte gegevens nagekeken: het Portflow-token was verlopen
- 2026-12-05 – met echte gegevens nagekeken door de gebruiker: na Verversen staat de algemene toelichting van de zelfevaluatie bij het gemelde verzoek in het zijpaneel. Open vraag afgevinkt
