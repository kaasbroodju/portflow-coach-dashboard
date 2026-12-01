# 048 – Gildekleuren van LEF en gildebadges

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-01

## Doel

Als **coach** of **gildemeester** wil ik de gildes van Open-ICT in hun eigen kleur zien, dezelfde als op LEF, zodat ik in één oogopslag zie bij welk gilde een student hoort.

Nu krijgen alle Open-ICT-gildes bij "Open-ICT-gildes toevoegen" dezelfde standaardkleur `#909DB9` ([spec 006](../006-gildemeesters/spec.md), F14), en staat het gilde van een student als platte tekst in de tabellen ("FE, UX").

Gebaseerd op het voorstel van Morris in [pull request #2](https://github.com/petersnoek-hu/portflow-coach-dashboard/pull/2) (daar als wijziging van spec 006, F14 en spec 018). Het cachen uit dezelfde pull request staat in [spec 047](../047-sneller-verversen/spec.md).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Gilde, gildemeester, beroepsrol ([begrippen.md](../../docs/begrippen.md), [gildes-openict.md](../../docs/gildes-openict.md))
- Niveaulabel ([design-system.md](../../docs/design-system.md#componenten))

## Voorstel van Morris

1. **LEF-kleuren.** De kleuren van lef.hu.nl/beroepsproducten (CSS-variabelen `--guild-…-color`, overgenomen op 2026-11-23) als vierde kolom in `docs/gildes-openict.md`:

   | Code | Kleur |
   |---|---|
   | UX | `#880E4F` |
   | BIT | `#9A7300` |
   | CS | `#085308` |
   | CI | `#59C759` |
   | FE | `#D35400` |
   | BE | `#B71C1C` |
   | AI | `#4B0082` |
   | GD | `#8950C7` |
   | TI | `#001F3F` |

2. **Toevoegen.** "Open-ICT-gildes toevoegen" gebruikt deze kleuren in plaats van `#909DB9`.
3. **Bestaande gildes.** Bij de eerste start na de update krijgen Open-ICT-gildes die nog `#909DB9` hebben eenmalig hun LEF-kleur; een zelf gekozen kleur blijft staan.
4. **Gildebadge.** De gildecode als gekleurd label in de vorm van een niveaulabel, met de naam van het gilde bij aanwijzen. Op Overzicht, in de compacte tabel (Evaluaties, studentpagina), in de Studentenlijst bij een student met meer gildes en op de pagina Gildemeesters.
5. **Leesbaarheid.** Witte tekst; donkere tekst als het contrast met wit onder 2,5:1 ligt (alleen CI). Ook voor de code op de kaarten van de pagina Gildes.

## Gekozen aanpak

Gekozen door de gebruiker (2026-12-01), na het bekijken van de voorbeelden in `design/`:
- de LEF-kleuren uit Morris' voorstel, ook eenmalig voor bestaande gildes in de standaardkleur;
- het gilde van een student of gildemeester als **bolletje in de gildekleur met de code in gewone tekst** (`design/overzicht-3-bolletje.png`), niet in de vorm van een niveaulabel zoals Morris voorstelde. Zo is het niet te verwarren met een niveaulabel of met de paarse `?` van [spec 046](../046-ingediend-bij-collega/spec.md);
- op een vol gekleurd vlak (de kaarten op Gildes) de **best leesbare tekstkleur**: wit of donker, wat het meeste contrast geeft.

## Functionele eisen

- [x] **F1 – LEF-kleuren.** `docs/gildes-openict.md` krijgt een vierde kolom **Kleur** met de kleur van elk Open-ICT-gilde op [LEF](https://lef.hu.nl/beroepsproducten) (zie *Voorstel van Morris*). "Open-ICT-gildes toevoegen" ([spec 006](../006-gildemeesters/spec.md), F14) geeft elk gilde die kleur in plaats van `#909DB9`. "Zelf een gilde aanmaken" blijft vooringevuld met `#909DB9`.
  - *Acceptatie:* een lege lijst + "Open-ICT-gildes toevoegen" → BE is `#B71C1C`, CI `#59C759`, FE `#D35400`.
- [x] **F2 – Bestaande gildes eenmalig.** Bij de eerste start na de update krijgt elk Open-ICT-gilde dat nog de standaardkleur `#909DB9` heeft zijn LEF-kleur. Een andere kleur (zelf gekozen) blijft staan, en een gilde met een andere code dan de negen ook. Dit gebeurt één keer: kiest de gebruiker daarna zelf `#909DB9`, dan blijft dat zo.
  - *Acceptatie:* BE in `#909DB9`, FE in `#123456` en een eigen gilde XY in `#909DB9` → na het starten BE `#B71C1C`, FE `#123456`, XY `#909DB9`. BE daarna weer op `#909DB9` gezet en opnieuw gestart → blijft `#909DB9`.
- [x] **F3 – Bolletje met code.** Het gilde van een student staat als een rondje in de kleur van het gilde met de code erachter in gewone tekst; meer gildes naast elkaar, met wat ruimte ertussen. Bij aanwijzen de naam van het gilde (zoals nu). Op:
  - **Overzicht** ([spec 001](../001-studentenoverzicht/spec.md)), kolom Gilde;
  - de compacte tabel op **Evaluaties** en op de **studentpagina** ([spec 029](../029-tijdlijn-evaluaties/spec.md), [spec 032](../032-studentpagina/spec.md));
  - de **Studentenlijst** ([spec 010](../010-studentenlijst/spec.md)) bij een student met meer gildes; bij één gilde blijft de keuzelijst;
  - **Gildemeesters** ([spec 006](../006-gildemeesters/spec.md)): de gildes van een gildemeester, in plaats van het grijze label met een gekleurd streepje.
  - Zonder gilde blijft "–" (Gildemeesters: "Nog geen gilde"). Zoeken, sorteren en groeperen op gilde werken zoals nu.
  - *Acceptatie:* een student met CI en CS → op Overzicht een lichtgroen en een donkergroen rondje met "CI" en "CS"; bij aanwijzen "Cloud & Infra gilde" en "Cybersecurity gilde". Een student met één gilde in de Studentenlijst → de keuzelijst, geen bolletje.
- [x] **F4 – Leesbare code op de kaarten van Gildes.** Op de pagina Gildes staat de code in het gekleurde vlak in wit of donker, wat het meeste contrast geeft met de kleur van het gilde. Dat geldt voor elke kleur, ook een zelf gekozen kleur.
  - *Acceptatie:* CI (`#59C759`) en de standaardkleur (`#909DB9`) → donkere tekst; BE, FE, BIT en de andere LEF-kleuren → witte tekst.

### Buiten scope

- Het cachen van evaluaties uit pull request #2 ([spec 047](../047-sneller-verversen/spec.md)).
- Het apart laden van de Ollama-status en de Windows-uitleg in de README uit pull request #2.
- Kleuren voor andere opleidingen dan Open-ICT.
- De kleuren van de demogildes ([spec 002](../002-app-schil/spec.md), F18): die blijven zoals ze zijn.

## Schermen

De kleuren komen van [LEF](https://lef.hu.nl/beroepsproducten). Voorbeelden van de varianten, gemaakt met de demodata (verzonnen namen) en de LEF-kleuren; één verzoek staat bij een collega (paarse `?`) om de kleuren naast elkaar te zien:

| Scherm | Bestand | Opmerking |
|---|---|---|
| Overzicht, nu | `design/overzicht-1-nu.png` | platte tekst |
| Overzicht, voorstel Morris | `design/overzicht-2-morris-label.png` | vorm van een niveaulabel |
| Overzicht, bolletje | `design/overzicht-3-bolletje.png` | rondje in de gildekleur + code |
| Overzicht, pil | `design/overzicht-4-pil.png` | pil met rand in de gildekleur |
| Gildemeesters, nu / Morris / bolletje | `design/gildemeesters-1-nu.png`, `-2-morris-label.png`, `-3-bolletje.png` | |
| Gildes, nu / Morris | `design/gildes-1-nu.png`, `design/gildes-2-morris.png` | met LEF-kleuren; Morris: donkere tekst op CI |
| Alle kleuren in elke variant | `design/kleurenkaart.png` | met het contrast, naast niveaulabels en de blauwe en paarse `?` |

## Data

- **Bron:** geen Portflow; de kleuren staan in `docs/gildes-openict.md`.
- **Opslag:** de bestaande kolom `guilds.color`.
- **Privacy:** geen studentgegevens.

## Technische eisen

- De kleuren staan op één plek: `docs/gildes-openict.md` (zoals de codes en namen, spec 018, F4).
- De keuze tussen witte en donkere tekst staat op één plek in de code en heeft tests (F4).
- Het bolletje is één herbruikbaar onderdeel (een Jinja-macro), voor alle plekken van F3; het komt als component in [design-system.md](../../docs/design-system.md#componenten).
- F2 draait bij het starten, op dezelfde plek als de andere aanpassingen van de database (`db._migrate`), met een vlag in `settings` zodat het één keer gebeurt.
- Morris' code uit pull request #2 (`guilds.preset_colors`, `apply_preset_colors`, `text_color`, `tests/test_guild_colors.py`) is het uitgangspunt; zijn badge (`_guild_badge.html`, `.guild-badge`) wordt het bolletje van F3.

## Open vragen

- [x] **Omvang:** LEF-kleuren en het bolletje op Overzicht, Evaluaties, studentpagina, Studentenlijst en Gildemeesters (gekozen 2026-12-01, na de voorbeelden).
- [x] **Bestaande gildes:** eenmalig automatisch, alleen in de standaardkleur (gekozen 2026-12-01).
- [x] **Vorm:** bolletje + code, niet de vorm van een niveaulabel (gekozen 2026-12-01).
- [x] **Contrast:** de best leesbare tekstkleur per kleur (gekozen 2026-12-01). Bij de LEF-kleuren haalt wit voor FE (4,2:1) en BIT (4,4:1) net niet de norm van 4,5:1; dat is geaccepteerd, de kleuren blijven die van LEF.
- [x] **Demodata:** de demo houdt zijn eigen, gedempte gildekleuren ([spec 002](../002-app-schil/spec.md), F18); de demogildes krijgen geen LEF-kleuren (gekozen 2026-12-01).

## Logboek

- 2026-12-01 – spec aangemaakt op basis van het voorstel van Morris in pull request #2 (gildekleuren en gildebadges); status idee
- 2026-12-01 – op verzoek van de gebruiker voorbeelden gemaakt van de varianten (in `design/`), voordat de open vragen worden beantwoord
- 2026-12-01 – keuzes van de gebruiker vastgelegd (bolletje + code op alle plekken uit Morris' voorstel, eenmalig omzetten, best leesbare tekstkleur); eisen F1–F4 uitgewerkt; status uitgewerkt
- 2026-12-01 – gebouwd op branch `feature/048-gildekleuren-lef`: kolom Kleur in `docs/gildes-openict.md`; `guilds.preset_colors`, `apply_preset_colors` en `text_color` (best leesbare tekstkleur), gebaseerd op Morris' code; eenmalige omzetting in `db._migrate` met de vlag `guild_colors_lef`; macro `_guild_badge.html` (bolletje + code) op Overzicht, compacte tabel (Evaluaties, studentpagina), Studentenlijst en Gildemeesters; filter `text_on` voor de kaarten van Gildes. Tests in `tests/test_guild_colors.py`; drie bestaande tests aangepast aan het bolletje. Hele suite groen (775 tests)
- 2026-12-01 – nagekeken met de demodata (verzonnen namen): gildes in de standaardkleur kregen bij het starten hun LEF-kleur; bolletjes op Overzicht, Evaluaties, Studentenlijst en Gildemeesters. De demo zelf geeft zijn gildes zijn eigen kleuren. Door de gebruiker nog niet bekeken
- 2026-12-01 – gekozen door de gebruiker: de demogildes houden hun eigen kleuren (open vraag Demodata gesloten)
- 2026-12-01 – door de gebruiker bekeken: werkt. Status klaar
