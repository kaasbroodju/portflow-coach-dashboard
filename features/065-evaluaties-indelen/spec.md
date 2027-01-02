# 065 – Zelf kiezen wat er op Evaluaties staat

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-08

## Doel

Als **coach** of **gildemeester** wil ik in Instellingen kiezen welke onderdelen ik op de pagina Evaluaties (en de beeswarm op Overzicht) zie, zodat de pagina laat zien wat ík nodig heb: de een wil vooral zijn werkvoorraad en wat er te beoordelen is, de ander ook de voortgang van zijn groep.

Aanvulling van de gebruiker bij het overnemen van pull request #15 van Morris. Morris haalde de voortgangstabel, de staafgrafiek en Te beoordelen door collega weg van Evaluaties (zijn spec 057, F6); hier worden dat keuzes.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil; de keuze geldt voor de gebruiker van deze laptop.

## Betrokken begrippen

- Evaluaties, Te beoordelen: [begrippen.md](../../docs/begrippen.md)
- De onderdelen: voortgangstabel en Evaluaties per week ([spec 029](../029-tijdlijn-evaluaties/spec.md), [spec 051](../051-weekgrafiek-vinkjes/spec.md)), werkvoorraad ([spec 057](../057-werkvoorraad/spec.md)), beeswarm ([spec 056](../056-beeswarm-evaluaties/spec.md)), Te beoordelen door mij ([spec 030](../030-te-beoordelen/spec.md)), Te beoordelen door collega ([spec 052](../052-te-beoordelen-door-collega/spec.md))

## Functionele eisen

- [x] **F1 – Sectie Evaluaties.** In Instellingen komt een sectie **Evaluaties**, in de groep **Weergave** ([spec 053](../053-instellingen-ordenen/spec.md), F5), na Semesterperiode. Ze klapt in en uit zoals de andere secties; de dichte kop toont als samenvatting de onderdelen die aan staan (bijvoorbeeld "Evaluaties per week, werkvoorraad, te beoordelen door mij"; met "· beeswarm op Overzicht" als die aan staat).
- [x] **F2 – Keuzes.** De sectie bevat een vinkje per onderdeel, met een knop Opslaan:

  | Onderdeel | Waar | Standaard |
  |---|---|---|
  | **Voortgang** (de compacte tabel, spec 029 F7–F11) | Evaluaties | uit |
  | **Evaluaties per week** (de staafgrafiek, spec 029 F1–F5, met de vinkjes van spec 051) | Evaluaties | aan |
  | **Werkvoorraad** (spec 057) | Evaluaties | aan |
  | **Beeswarm** (spec 056) | Overzicht, onder de tabel | uit *(gewijzigd 2026-12-08 door [spec 066](../066-overzicht-indelen/spec.md), F6; dezelfde keuze staat ook in de sectie Overzicht)* |
  | **Te beoordelen door mij** (spec 030) | Evaluaties | aan |
  | **Te beoordelen door collega** (spec 052) | Evaluaties | uit |

  - *Acceptatie:* bij een nieuwe installatie toont Evaluaties: Evaluaties per week, Mijn werkvoorraad en Te beoordelen door mij; Overzicht toont geen beeswarm (spec 066).
- [x] **F3 – Volgorde.** Op Evaluaties staan de onderdelen die aan staan altijd in de volgorde van F2: Voortgang, Evaluaties per week, Werkvoorraad, Te beoordelen door mij, Te beoordelen door collega. Een onderdeel dat uit staat, laat geen lege plek of kop achter.
- [x] **F4 – Keuzelijst "wie".** De keuzelijst "wie" (spec 029 F2) staat bovenaan de pagina zolang minstens één onderdeel aan staat dat hem gebruikt: Voortgang, Evaluaties per week of Te beoordelen door collega. Staan die drie uit, dan staat er geen keuzelijst. Werkvoorraad en Te beoordelen door mij gaan altijd over de verzoeken aan de gebruiker.
  - *Acceptatie:* alleen Werkvoorraad en Te beoordelen door mij aan → geen keuzelijst "wie" op Evaluaties.
- [x] **F5 – Alles uit.** Staan alle onderdelen van Evaluaties uit, dan staat er op Evaluaties: "Je hebt alle onderdelen uitgezet. Kies in Instellingen › Evaluaties wat je hier wilt zien.", met een link naar die sectie (spec 053 F9: de sectie staat dan open).
- [x] **F6 – Verversen.** Verversen op Evaluaties volgt [spec 041](../041-verversen-contextueel/spec.md): staat de keuzelijst "wie" op de pagina, dan de studenten van die keuze (F2); anders alle studenten die niet verborgen zijn, zoals op een pagina zonder studenten (F4).
- [x] **F7 – Wat niet verandert.** De teller bij Evaluaties in de zijbalk (aantal verzoeken dat op jou wacht) staat er altijd, ook als Te beoordelen door mij uit staat. De live-updates van [spec 063](../063-live-bijwerken/spec.md) werken voor de onderdelen die aan staan.
- [x] **F8 – Alles verwijderen.** Alles verwijderen ([spec 014](../014-alles-verwijderen/spec.md)) zet deze keuzes terug op de standaard van F2, net als de andere weergave-instellingen (zoals de keuze "wie" en de vinkjes van spec 051).

### Buiten scope

- De volgorde zelf kiezen (gekozen 2026-12-08: vaste volgorde). *Vervangen 2026-12-17 door [spec 082](../082-onderdelen-volgorde-en-een-kolomrij/spec.md): de volgorde is nu wel te kiezen.*
- Onderdelen op andere pagina's dan Evaluaties en de beeswarm op Overzicht.

## Schermen

Geen eigen ontwerp; schets van de sectie (opengeklapt):

```
WEERGAVE
┌────────────────────────────────────────────────────────────┐
│ ▣ Evaluaties                                             ⌄ │
│   Kies wat je ziet op de pagina Evaluaties.                │
│   ☐ Voortgang (tabel met de voortgang per student)         │
│   ☑ Evaluaties per week                                    │
│   ☑ Werkvoorraad                                           │
│   ☑ Te beoordelen door mij                                 │
│   ☐ Te beoordelen door collega                             │
│   Op Overzicht                                             │
│   ☑ Beeswarm onder de tabel                                │
│   [Opslaan]                                                │
└────────────────────────────────────────────────────────────┘
```

## Data

- Lokale instellingen in de tabel `settings` (één sleutel per onderdeel, of één sleutel met de lijst van onderdelen die aan staan). Geen Portflow.
- **Privacy:** geen studentgegevens.

## Technische eisen

- Eén plek in de code die de onderdelen, hun standaard en hun volgorde kent; de template van Evaluaties, de sectie in Instellingen en de samenvatting gebruiken die.
- Een onderdeel dat uit staat, wordt ook niet uitgerekend (geen onnodige databasewerk).
- Tests met verzonnen namen: standaard, opslaan, volgorde, keuzelijst "wie" (F4), alles uit (F5).

## Open vragen

- [x] Welke onderdelen en standaard? Zie F2 (gekozen 2026-12-08).
- [x] Beeswarm: waar en hoe aan/uit? Op Overzicht, eigen keuze in deze sectie, standaard aan (gekozen 2026-12-08).
- [x] Volgorde? Vast, zoals de lijst van de gebruiker (F3; gekozen 2026-12-08).

## Logboek

- 2026-12-08 – spec aangemaakt op verzoek van de gebruiker, als aanvulling bij het overnemen van Morris' specs 055–057 en 059. Status uitgewerkt
- 2026-12-08 – gebouwd (nog niet in de spec afgevinkt); daarna op verzoek van de gebruiker [spec 066](../066-overzicht-indelen/spec.md) toegevoegd: de beeswarm staat standaard uit en zijn keuze staat ook in de sectie Overzicht (F2)
- 2026-12-08 – gebouwd; door de gebruiker bekeken en op klaar gezet. Status klaar
- 2027-01-02 – aangepast door [spec 087](../087-ux-review/spec.md), R3 (Rust-versie): "Te beoordelen door mij" staat standaard vooraan (F3); de periode en de keuzelijst "wie" staan boven het eerste onderdeel waarvoor ze gelden (F4)
