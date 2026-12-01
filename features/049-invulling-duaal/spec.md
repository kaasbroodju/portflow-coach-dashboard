# 049 – Duaal als invulling

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-01

## Doel

Als **coach** wil ik bij een student de invulling **Duaal** kunnen kiezen zonder die keuze eerst zelf aan te maken, omdat Duaal-studenten vanaf semester 2 meer samen met Open-ICT optrekken.

Aanleiding: [issue 8](https://github.com/petersnoek-hu/portflow-coach-dashboard/issues/8) (verzoek van een coach, 1 december 2026). Duaal is al een onderwijsvorm in [begrippen](../../docs/begrippen.md); in de keuzelijst Invulling stond het nog niet.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil: de keuzelijst is voor iedereen hetzelfde.

## Betrokken begrippen

Invulling is een keuzelijst ([spec 024](../024-keuzelijsten/spec.md)); de Open-ICT-standaard staat in [gegevensmodel.md](../../docs/gegevensmodel.md#student).

## Functionele eisen

- [x] **F1 – Duaal in de Open-ICT-standaard.** De standaardlijst Invulling krijgt achteraan, na Afstuderen, de keuze met code **Duaal** en omschrijving **Duaal**. Dat geldt voor een nieuw dashboard, na Alles verwijderen en voor de knop Open-ICT-standaard (spec 024, L5).
  - *Acceptatie:* een nieuw dashboard toont in de keuzelijst Invulling: Open projecten, Open innovatieproject, Stage, Minor, Afstuderen, Duaal. Verwijder Duaal en klik op Open-ICT-standaard → Duaal staat weer achteraan.
- [x] **F2 – Bestaande dashboards krijgen Duaal één keer.** Bij de eerste start na de update voegt de app Duaal achteraan toe aan de lijst Invulling, als er nog geen keuze met die code is (hoofdletters tellen niet mee). Dat gebeurt één keer: verwijdert de gebruiker Duaal daarna, dan komt die bij een volgende start niet terug.
  - *Acceptatie:* een database van een eerdere versie heeft na de start Duaal als laatste keuze; bestaat er al een keuze "duaal", dan komt er geen tweede bij; Duaal verwijderen en opnieuw starten → Duaal blijft weg.

### Buiten scope

- Invulling Duaal afleiden uit het semester (spec 025, F1): Duaal hangt niet aan een semester.
- Duaal herkennen in de coachkolom van de Excel-import (spec 013, F7). Een kolom Invulling met "Duaal" wordt al op code gevonden (spec 024, E1).

## Schermen

Geen nieuw scherm. De keuze verschijnt overal waar de keuzelijst Invulling staat: Overzicht, Studentenlijst, Student bewerken, Student toevoegen, filters en groeperen, en de pagina Keuzelijsten.

## Data

- **Bron:** eigen opslag (`choice_items`).
- **Verversen:** n.v.t.
- **Privacy:** geen nieuwe gegevens.

## Technische eisen

- De standaardwaarde staat op één plek in de code (`choices.STANDARD`), overgenomen uit [gegevensmodel.md](../../docs/gegevensmodel.md#student).
- F2 onthoudt in `settings` dat Duaal is toegevoegd, zoals spec 048, F2 dat doet voor de gildekleuren.

## Open vragen

- [x] Omschrijving: "Duaal" (zonder semester). *Besloten 2026-12-01.*
- [x] Plaats: achteraan, na Afstuderen. *Besloten 2026-12-01.*
- [x] Bestaande dashboards: één keer automatisch toevoegen. *Besloten 2026-12-01.*

## Logboek

- 2026-12-01 – spec aangemaakt naar aanleiding van issue 8; omschrijving, plaats en bestaande dashboards met de gebruiker besloten. Status uitgewerkt
- 2026-12-01 – gebouwd: Duaal achteraan in `choices.STANDARD` (F1); `choices.add_duaal_once` bij elke start, onthouden met de instelling `track_duaal_added` (F2). 4 nieuwe tests, waaronder de databases van eerdere releases; alle 784 tests slagen. In de browser bekeken met de database van 0.18.0 (demodata): Duaal staat achteraan op Keuzelijsten. Status klaar
