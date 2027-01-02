# 082 – Volgorde van de onderdelen kiezen, en één rijtje kolommen

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-17

## Doel

Als **coach** of **gildemeester** wil ik in Instellingen › Overzicht en › Evaluaties zelf de volgorde van de onderdelen op die pagina kiezen, net zoals ik al de volgorde van de kolommen kies. En ik wil de kolommen van de voortgangstabellen op één plek instellen in plaats van twee: meestal staat er toch maar één tabel tegelijk op de pagina.

Vervolg op [spec 065](../065-evaluaties-indelen/spec.md) (Evaluaties indelen), [spec 066](../066-overzicht-indelen/spec.md) (Overzicht indelen) en [spec 068](../068-voortgangstabellen-kiezen/spec.md) (compacte en gedetailleerde tabel, eigen kolommen). Deze spec vervangt "De volgorde zelf kiezen" uit *Buiten scope* van 065 en 066, en de eis "één instelling per tabelsoort" van 068 (F7, F8, F10, F11).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil; de keuzes gelden voor de gebruiker van deze laptop.

## Betrokken begrippen

- De onderdelen van Overzicht en Evaluaties: spec 065 F2, spec 066 F2, spec 068 F1–F2.
- De twee voortgangstabellen (compact en gedetailleerd) en hun kolommen: spec 068.

## Functionele eisen

### Volgorde van de onderdelen

- [x] **F1 – Overzicht.** In Instellingen › Overzicht staan de vier onderdelen (Voortgang compact, Voortgang gedetailleerd, Evaluaties per dag, Evaluaties per week) in een lijst met per onderdeel een vinkje (aan/uit) en knoppen ↑ ↓, zoals bij de kolommen (spec 068, F8). Opslaan bewaart vinkjes en volgorde; een pijltje bewaart ook de vinkjes. Werkt zonder JavaScript.
- [x] **F2 – Evaluaties.** In Instellingen › Evaluaties staan de zes onderdelen (Voortgang compact, Voortgang gedetailleerd, Evaluaties per week, Werkvoorraad, Te beoordelen door mij, Te beoordelen door collega) op dezelfde manier in een lijst met vinkjes en ↑ ↓.
  - De keuze "Beeswarm onder de tabel" (spec 066, F6) blijft in deze sectie een los vinkje onder "Op Overzicht", buiten de lijst: zijn plek kies je in Instellingen › Overzicht. *(goedgekeurd 2026-12-17)*
- [x] **F3 – Standaardvolgorde.** Wie niets verplaatst, houdt de volgorde van nu (spec 066 F3, spec 065 F3, spec 068 F1–F2). De vinkjes van nu blijven zoals ze zijn.
- [x] **F4 – Op de pagina.** Overzicht en Evaluaties tonen de onderdelen die aan staan in de gekozen volgorde. Een onderdeel dat uit staat, laat geen lege plek of kop achter (zoals nu).
  - *Acceptatie:* Evaluaties per week boven Werkvoorraad gezet → op Evaluaties staat de staafgrafiek boven de werkvoorraad.
- [x] **F5 – Keuzelijst "wie" op Evaluaties.** Blijft altijd bovenaan de pagina, boven alle onderdelen, onder dezelfde voorwaarde als nu (spec 065, F4).
- [x] **F6 – Filterbalk op Overzicht.** Staat de gedetailleerde tabel aan, de compacte uit, én staat de gedetailleerde tabel als eerste van de onderdelen die aan staan, dan blijft de filterbalk in de tabel, zoals nu. In alle andere gevallen staat de filterbalk (zonder zoeken) los boven alle onderdelen en houdt de gedetailleerde tabel alleen zoeken, kolommen en legenda (zoals spec 068, F5). *(gekozen 2026-12-17)*
  - *Acceptatie:* gedetailleerde tabel aan en onder Evaluaties per week gezet → de filterbalk staat bovenaan, boven de grafiek; de grafiek volgt de filters.
- [x] **F7 – Samenvatting.** De dichte kop van beide secties noemt de onderdelen die aan staan in de gekozen volgorde (spec 065 F1, spec 066 F1).

### Eén rijtje kolommen

- [x] **F8 – Eén instelling.** De compacte en de gedetailleerde tabel gebruiken voortaan dezelfde kolommen in dezelfde volgorde, op elke pagina waar ze staan (Overzicht, Evaluaties en, voor compact, de studentpagina). Dit vervangt spec 068 F7.
- [x] **F9 – Eén lijst in Instellingen.** In Instellingen › Overzicht en › Evaluaties staat nog één lijst, **Kolommen van de voortgangstabellen**, in plaats van twee. Het is in beide secties dezelfde instelling. De lijst werkt verder zoals spec 068 F8 (vinkje, ↑ ↓, Opslaan, zonder JavaScript); Student staat altijd vooraan en Behaalde niveaus is altijd aan (spec 068, F9).
- [x] **F10 – Kolommen.** Behaalde niveaus, de eigen kolommen, Gilde, Project, Semester, Rol, Coach, Coach (volledig), Gildemeester, Gildemeester (volledig), Invulling, Tribe. In de compacte tabel zijn eigen kolommen alleen lezen (zoals nu); in de gedetailleerde tabel kun je ze invullen (zoals nu).
- [x] **F11 – Project, Semester en Rol ook in de gedetailleerde tabel.** Ze worden gewone kolommen in de gedetailleerde tabel als ze aan staan, met dezelfde inhoud als in de compacte tabel (Project: de projectcode of "(Stage)"; Semester: het nummer; Rol: de rol in het project, met de omschrijving als tooltip). Je kunt erop sorteren. Groeperen en de ondertitel "Sem …" onder de naam blijven. *(gekozen 2026-12-17)*
- [x] **F12 – Overgang.** Startpunt is de kolomkeuze van de gedetailleerde tabel (aan/uit en volgorde). Project, Semester en Rol nemen hun aan/uit over van de compacte tabel en komen direct achter Gilde. De oude instelling van de compacte tabel vervalt daarna. *(gekozen 2026-12-17)*
  - *Acceptatie:* compact had Project aan en Coach aan, gedetailleerd had Coach uit → na de overgang staat Project aan en Coach uit, in beide tabellen.
- [x] **F13 – Standaard bij een nieuwe installatie.** Zoals de gedetailleerde tabel nu (spec 001 F3, spec 019 F9: eigen kolommen aan; Gilde en Gildemeester aan als ze ergens zijn ingevuld), en Project, Semester en Rol aan als ze ergens zijn ingevuld. Volgorde: Behaalde niveaus, eigen kolommen, Gilde, Project, Semester, Rol, Coach, Coach (volledig), Gildemeester, Gildemeester (volledig), Invulling, Tribe. *(goedgekeurd 2026-12-17)*
- [x] **F14 – Knop Kolommen.** De knop "Kolommen" boven de gedetailleerde tabel (spec 068, F12) schrijft dezelfde ene instelling en toont dus ook Project, Semester en Rol. De link "Volgorde aanpassen" blijft.
- [x] **F15 – Nieuwe eigen kolom.** Komt achteraan en staat aan (in beide tabellen; dit vervangt spec 068 F13, waar hij in de compacte tabel uit stond).
- [x] **F16 – Alles verwijderen.** Zet volgorde en kolommen terug op de standaard, zoals de andere weergave-instellingen (spec 014).

### Buiten scope

- Slepen om te verplaatsen.
- De volgorde van de beeswarm kiezen in de sectie Evaluaties (dat gebeurt in de sectie Overzicht).
- Per pagina een eigen volgorde van de kolommen.

## Schermen

Geen eigen ontwerp; schets van de sectie Overzicht (opengeklapt). De sectie Evaluaties ziet er hetzelfde uit, met haar zes onderdelen, daaronder "Op Overzicht ☐ Beeswarm onder de tabel" en dezelfde kolomlijst.

```
│ ▣ Overzicht                                              ⌄ │
│   Kies wat je ziet op de pagina Overzicht en in welke      │
│   volgorde.                                                │
│   ☐ Voortgang (compacte tabel …)              [↑][↓]       │
│   ☑ Voortgang (gedetailleerde tabel …)        [↑][↓]       │
│   ☐ Evaluaties per dag (beeswarm)             [↑][↓]       │
│   ☑ Evaluaties per week                       [↑][↓]       │
│   [Opslaan]                                                │
│                                                            │
│   Kolommen van de voortgangstabellen                       │
│   Student staat altijd vooraan. …                          │
│   ☑ Behaalde niveaus (OC … RE) (altijd aan)   [↑][↓]       │
│   ☑ Gilde                                     [↑][↓]       │
│   ☑ Project                                   [↑][↓]       │
│   …                                                        │
│   [Opslaan]                                                │
```

## Data

- Lokale instellingen in de tabel `settings`; geen Portflow. De vinkjes van de onderdelen blijven in `overview_parts` en `evaluations_parts`; de volgorde komt erbij. De kolommen: aan/uit in `overview_visible_columns`, volgorde in `detailed_table_order`; `compact_table_columns` wordt bij de overgang (F12) opgenomen en verwijderd.
- **Privacy:** geen studentgegevens.

## Technische eisen

- `evaluations_layout.py` blijft de ene plek voor de onderdelen, hun standaard en nu ook hun volgorde; `table_columns.py` kent nog één kolomlijst.
- De overgang van F12 gebeurt één keer bij het starten (`db._migrate`).
- De ↑ ↓ van onderdelen en kolommen gebruiken dezelfde opbouw (macro) in `settings.html`.
- Tests met verzonnen namen: volgorde standaard en verplaatst (F1–F4), filterbalk (F6), samenvatting (F7), overgang (F12), standaard (F13), Project/Semester/Rol in de gedetailleerde tabel (F11), nieuwe eigen kolom (F15).

## Open vragen

- [x] Project, Semester en Rol in het ene rijtje? Ook in de gedetailleerde tabel (gekozen 2026-12-17; F11).
- [x] Startpunt bij het samenvoegen? De gedetailleerde tabel (gekozen 2026-12-17; F12).
- [x] Filterbalk bij een andere volgorde op Overzicht? In de tabel als die eerst staat, anders los bovenaan (gekozen 2026-12-17; F6).
- [x] Voorstellen F2 (beeswarm los), F13 (standaard) en F15 (nieuwe eigen kolom in beide tabellen aan): goedgekeurd (2026-12-17).

## Logboek

- 2026-12-17 – spec aangemaakt op verzoek van de gebruiker; drie keuzes met de gebruiker gemaakt. Status uitgewerkt, met voorstellen ter bevestiging
- 2026-12-17 – voorstellen goedgekeurd. Status in bouw
- 2026-12-17 – gebouwd op branch `claude/settings-reorder-components-716af3`. `evaluations_layout.py` bewaart de volgorde apart (`overview_parts_order`, `evaluations_parts_order`); `table_columns.py` kent nog één kolomlijst (aan/uit in `overview_visible_columns`, volgorde in `detailed_table_order`); `merge_compact` neemt bij het starten de oude instelling van de compacte tabel op (F12). Project, Semester en Rol zijn extra kolommen van de gedetailleerde tabel (ook in de knop Kolommen). Eén macro `ordered_list` in `settings.html` voor onderdelen en kolommen. Tests in `tests/test_parts_order.py` en `tests/test_table_columns.py`; de volledige suite slaagt (1340). In de browser bekeken met een kopie van de eigen database: overgang, verplaatsen, filterbalk bovenaan en beide tabellen met dezelfde kolommen. Status in bouw tot de gebruiker het heeft bekeken
- 2026-12-17 – door de gebruiker bekeken en naar main gebracht. Status klaar
- 2027-01-02 – aangepast door [spec 087](../087-ux-review/spec.md), R4 (Rust-versie): Semester en Rol staan standaard uit, en Project heeft standaard geen kolom als de tabel op project gegroepeerd is (F13)
