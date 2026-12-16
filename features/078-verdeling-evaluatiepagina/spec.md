# 078 – Verplaatsbare scheiding op de evaluatiepagina

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-16

## Doel

Als **coach** of **gildemeester** wil ik op de evaluatiepagina de scheiding tussen het linkerdeel (uitleg, AI-overzicht, bewijsstukken) en het rechterdeel (niveaus en toelichting) zelf verschuiven, zodat ik een document breder kan bekijken of juist meer ruimte heb om mijn toelichting te schrijven.

Aanpassing van [spec 055](../055-evaluatie-invullen/spec.md), F1: daar is de verdeling vast (ongeveer 70% / 30%).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil; werkt ook als het rechterdeel alleen leest (spec 055, F11).

## Betrokken begrippen

- Evaluatiepagina: [spec 055](../055-evaluatie-invullen/spec.md)

## Functionele eisen

- [x] **F1 – Scheiding om te slepen.** Tussen het linker- en het rechterdeel staat een smalle verticale scheiding over de hele hoogte, met in het midden een greepje. Bij hover wordt de muisaanwijzer een pijl naar links en rechts (`col-resize`) en kleurt de scheiding op. Slepen verschuift de verdeling direct mee; beide delen blijven apart scrollen (spec 055, F1).
  - *Acceptatie:* ik sleep de scheiding 300 px naar links → het linkerdeel wordt 300 px smaller en het rechterdeel 300 px breder; een geopende pdf schaalt mee.
- [x] **F2 – Grenzen.** Het linkerdeel wordt niet smaller dan 400 px en het rechterdeel niet smaller dan 320 px. Verder slepen dan de grens doet niets.
  - *Acceptatie:* ik sleep de scheiding helemaal naar rechts → het rechterdeel blijft 320 px breed.
- [x] **F3 – Onthouden.** De gekozen verdeling (als percentage van de breedte) blijft bewaard: bij een volgende evaluatie en na opnieuw opstarten staat de scheiding op dezelfde plek, zonder zichtbaar verspringen bij het laden. Het dashboard bewaart hem (zoals de zijbalk, spec 061 F6) en "Alles verwijderen" laat hem staan.
  - *Acceptatie:* ik zet de verdeling op 50% / 50% en open een andere evaluatie → ook die staat op 50% / 50%, direct bij het laden.
- [x] **F4 – Venster verandert.** Wordt het venster smaller of breder, dan blijft de verhouding gelijk, binnen de grenzen van F2. Onder 1100 px staan de delen onder elkaar (spec 055, F1) en is er geen scheiding.
  - *Acceptatie:* op een venster van 1000 px breed staat het rechterdeel onder het linkerdeel en is er geen scheiding te zien.
- [x] **F5 – Zonder JavaScript.** Zonder JavaScript is de scheiding niet te verslepen; de pagina gebruikt dan de bewaarde (of standaard) verdeling.

### Buiten scope

- Een deel helemaal inklappen.
- Dubbelklikken om terug te gaan naar 70% / 30%, en verschuiven met het toetsenbord (niet gekozen 2026-12-16; kan later). Terug naar de standaard kan door terug te slepen.
- Een verplaatsbare scheiding op andere pagina's.

## Schermen

Geen eigen ontwerp; aanpassing van de schets in spec 055:

```
┌──────────────────────────────────────────────────────┬─┬────────────────────────────┐
│ [Uitleg] [AI-overzicht] │ [Onderzoek.docx]           │ │ Jouw beoordeling           │
│ ──────────────────────────────────────────────────── │ │                            │
│ Toelichting van de student                           │⋮│ PL Plannen · vraagt 2      │
│  …                                                   │ │  ○ 0 · Startniveau         │
│                                                      │ │  …                         │
└──────────────────────────────────────────────────────┴─┴────────────────────────────┘
                                                  ◀─ sleep ─▶
```

## Data

- Lokale instelling in de tabel `settings` (percentage van het linkerdeel). Geen Portflow.
- **Privacy:** geen studentgegevens.

## Technische eisen

- Opslaan na het loslaten (niet tijdens het slepen), zonder de pagina te herladen.
- Tijdens het slepen vangt een laag over de pdf-viewer (iframe) de muis op, zodat het slepen niet hapert boven een document.
- Tests: standaard, opslaan, ongeldige waarde wordt de standaard.

## Open vragen

- [x] Onthouden? Ja, voor elke evaluatie en na opnieuw opstarten (F3; gekozen 2026-12-16).
- [x] Grenzen? Links 400 px, rechts 320 px (F2; gekozen 2026-12-16).
- [x] Dubbelklik en toetsenbord? Niet gekozen (buiten scope, 2026-12-16).

## Logboek

- 2026-12-16 – spec aangemaakt op verzoek van de gebruiker; keuzes gemaakt (onthouden, grenzen 400/320 px, geen dubbelklik of toetsenbord). Status uitgewerkt
- 2026-12-16 – gebouwd en in de browser gecontroleerd (slepen, grenzen 400/320 px, onthouden over evaluaties, slepen boven een pdf, geen scheiding onder 1100 px). Status in bouw, tot de gebruiker het heeft bekeken
- 2026-12-16 – door de gebruiker bekeken en op klaar gezet. Status klaar
