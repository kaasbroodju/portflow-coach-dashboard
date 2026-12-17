# 066 – Zelf kiezen wat er op Overzicht staat

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-08

## Doel

Als **coach** of **gildemeester** wil ik in Instellingen kiezen welke blokken ik op de pagina Overzicht zie: de tabel met behaalde niveaus, de evaluaties per dag (beeswarm) en de evaluaties per week (staafgrafiek). Zo bepaal ik zelf of Overzicht vooral een tabel is, een grafiek, of allebei.

Hoort bij [spec 065](../065-evaluaties-indelen/spec.md) (hetzelfde voor de pagina Evaluaties).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil; de keuze geldt voor de gebruiker van deze laptop.

## Betrokken begrippen

- De tabel met filters: [spec 001](../001-studentenoverzicht/spec.md), filters onthouden: [spec 023](../023-filters-onthouden/spec.md)
- Evaluaties per dag (beeswarm): [spec 056](../056-beeswarm-evaluaties/spec.md)
- Evaluaties per week (staafgrafiek, met de vinkjes): [spec 029](../029-tijdlijn-evaluaties/spec.md) F1–F5, [spec 051](../051-weekgrafiek-vinkjes/spec.md)

## Functionele eisen

- [x] **F1 – Sectie Overzicht.** In Instellingen komt een sectie **Overzicht**, in de groep **Weergave** ([spec 053](../053-instellingen-ordenen/spec.md), F5), direct vóór de sectie Evaluaties. Ze klapt in en uit zoals de andere secties; de dichte kop toont als samenvatting de blokken die aan staan (bijvoorbeeld "Tabel, evaluaties per week").
- [x] **F2 – Keuzes.** De sectie bevat een vinkje per blok, met een knop Opslaan:

  | Blok | Standaard |
  |---|---|
  | **Tabel met behaalde niveaus** (spec 001) | aan |
  | **Evaluaties per dag** (beeswarm, spec 056) | uit |
  | **Evaluaties per week** (staafgrafiek, spec 029 F1–F5, met de vinkjes van spec 051) | aan |

  - *Acceptatie:* bij een nieuwe installatie toont Overzicht de tabel en daaronder Evaluaties per week; geen beeswarm.
- [x] **F3 – Volgorde.** De blokken die aan staan, staan altijd in de volgorde van F2: tabel, evaluaties per dag, evaluaties per week. Een blok dat uit staat, laat geen lege plek of kop achter.
- [x] **F4 – Filters blijven.** De filterbalk van Overzicht (wie, semester, project, gilde, eigen keuzelijsten, en hun onthouden keuze uit spec 023) staat er zolang minstens één blok aan staat, ook als de tabel uit staat. Beide grafieken gaan over de studenten na die filters; een student in twee groepen telt één keer. Zoeken hoort bij de tabel en verandert de grafieken niet (zoals spec 056 F1).
  - *Acceptatie:* tabel uit, Evaluaties per week aan, filter "Mijn coachstudenten" → de grafiek toont alleen de evaluaties van mijn coachstudenten.
- [x] **F5 – Evaluaties per week op Overzicht.** Dezelfde staafgrafiek als op Evaluaties (telling, hover, lege toestand en vinkjes van spec 029 en 051), maar voor de studenten van F4 in plaats van de keuze "wie" van Evaluaties. De vinkjes zijn dezelfde instelling als op Evaluaties en de studentpagina.
- [x] **F6 – Beeswarm op twee plekken.** De keuze voor de beeswarm staat zowel in de sectie Overzicht als in de sectie Evaluaties ([spec 065](../065-evaluaties-indelen/spec.md)); het is **één** instelling: aanzetten in de ene sectie zet hem ook aan in de andere. De standaard is **uit** (gekozen 2026-12-08; dit vervangt "standaard aan" uit spec 056 F7 en spec 065 F2).
- [x] **F7 – Alles uit.** Staan alle blokken uit, dan staat er op Overzicht (zonder filterbalk): "Je hebt alle blokken uitgezet. Kies in Instellingen › Overzicht wat je hier wilt zien.", met een link naar die sectie. Zonder studenten blijft de lege staat van spec 004 zoals hij is.
- [x] **F8 – Verversen.** Verversen op Overzicht haalt de studenten na de filters op ([spec 041](../041-verversen-contextueel/spec.md), F1), ook als de tabel uit staat. Staat alles uit, dan alle studenten die niet verborgen zijn (spec 041, F4).
- [x] **F9 – Alles verwijderen.** Zet deze keuzes terug op de standaard van F2, net als de andere weergave-instellingen (zoals spec 065 F8).

### Buiten scope

- De volgorde zelf kiezen. *Vervangen 2026-12-17 door [spec 082](../082-onderdelen-volgorde-en-een-kolomrij/spec.md).*
- De blokjesgrafiek van de studentpagina op Overzicht (gekozen 2026-12-08: de staafgrafiek).
- De kolommen van de tabel (die staan in Beheer › Kolommen).

## Schermen

Geen eigen ontwerp; schets van de sectie (opengeklapt):

```
WEERGAVE
┌────────────────────────────────────────────────────────────┐
│ ▣ Overzicht                                              ⌄ │
│   Kies wat je ziet op de pagina Overzicht.                 │
│   ☑ Tabel met behaalde niveaus                             │
│   ☐ Evaluaties per dag (beeswarm)                          │
│   ☑ Evaluaties per week                                    │
│   [Opslaan]                                                │
└────────────────────────────────────────────────────────────┘
```

## Data

- Lokale instellingen in de tabel `settings`. De beeswarm is één instelling voor beide secties (F6). Geen Portflow.
- **Privacy:** geen studentgegevens.

## Technische eisen

- Dezelfde plek in de code als spec 065 (`evaluations_layout.py`, eventueel hernoemd), die de blokken van beide pagina's, hun standaard en volgorde kent.
- Een blok dat uit staat, wordt niet uitgerekend.
- De staafgrafiek wordt een gedeeld template-onderdeel voor Evaluaties en Overzicht.
- Tests met verzonnen namen: standaard, opslaan, volgorde, filters zonder tabel (F4), beeswarm in beide secties (F6), alles uit (F7), Verversen zonder tabel (F8).

## Open vragen

- [x] Welke weekgrafiek? De staafgrafiek van Evaluaties (gekozen 2026-12-08).
- [x] Standaard? Tabel en evaluaties per week aan, beeswarm uit (gekozen 2026-12-08).
- [x] Zonder tabel? De filters blijven staan (gekozen 2026-12-08).
- [x] Beeswarm-keuze? Op beide plekken, één instelling (gekozen 2026-12-08).
- [x] Volgorde? Vast, zoals de lijst van de gebruiker (tabel, per dag, per week).

## Logboek

- 2026-12-08 – spec aangemaakt op verzoek van de gebruiker, als vervolg op spec 065. Status uitgewerkt
- 2026-12-08 – gebouwd: `evaluations_layout.py` kent nu ook de blokken van Overzicht (`overview_parts`); de beeswarm staat daar en de sectie Evaluaties schrijft dezelfde keuze (F6). Overzicht toont de blokken in vaste volgorde; zonder tabel een kaart met alleen de filters (zonder zoeken) en `data-refresh-students` voor Verversen; de staafgrafiek is een gedeeld onderdeel (`_week_bars.html`) van Evaluaties en Overzicht. Tests in `tests/test_evaluations_layout.py` (`TestOverview`); de volledige suite slaagt (1120). Status in bouw tot de gebruiker het heeft bekeken
- 2026-12-08 – door de gebruiker bekeken en op klaar gezet. Status klaar
