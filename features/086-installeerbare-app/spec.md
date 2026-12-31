# 086 – Installeerbare app (PWA)

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-22

## Doel

Als **coach** of **gildemeester** wil ik het dashboard als app kunnen installeren vanuit mijn browser, zodat het een eigen venster en een eigen icoon heeft en niet tussen mijn tabbladen verdwijnt.

Het dashboard blijft een lokale app: de server draait op je eigen computer en moet gestart zijn ([spec 020](../020-installatie/spec.md)). De PWA is alleen een andere manier om het te tonen.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

Geen vaardigheden, niveaus of beroepsrollen.

## Functionele eisen

- [ ] **F1 – Installeren.** Het dashboard is als app te installeren in Chrome en Edge ("App installeren") en in Safari op macOS ("Zet in Dock").
  - *Acceptatie:* gegeven een draaiend dashboard in Chrome, wanneer ik op het installatie-icoon in de adresbalk klik, dan opent het dashboard in een eigen venster zonder adresbalk.
- [ ] **F2 – Naam en icoon.** De app heet "Portflow coach dashboard" en heeft het icoon van het favicon.
  - *Acceptatie:* na installeren staan die naam en dat icoon in het programmamenu of Dock.
- [x] **F3 – Melding als het dashboard niet draait.** Open je de app terwijl de server uit staat, dan zie je in de stijl van het dashboard dat het niet draait en dat je het met de snelkoppeling start, met een knop **Opnieuw proberen**.
  - *Acceptatie:* gegeven een geïnstalleerde app en een gestopte server, wanneer ik de app open, dan zie ik deze melding in plaats van de foutpagina van de browser; na het starten van het dashboard brengt de knop mij naar het overzicht.
- [x] **F4 – Geen studentgegevens in de browsercache.** Voor F3 bewaart de browser alleen de meldingspagina en wat die nodig heeft om er goed uit te zien.
  - *Acceptatie:* na gebruik van het dashboard staan in de Cache Storage van de browser geen pagina's met studentgegevens.

### Buiten scope

- Gebruik op een telefoon of andere computer: de app luistert alleen op `127.0.0.1` ([architectuur](../../docs/architectuur.md)).
- Offline gegevens bekijken.
- De server starten vanuit de geïnstalleerde app (een browser kan dat niet).
- Firefox: dat kan een website niet op elk besturingssysteem als app installeren.
- Pushmeldingen.

## Schermen

| Scherm | Bestand | Opmerking |
|---|---|---|
| Dashboard draait niet (F3) | — | Zelfde opmaak als de pagina "Het dashboard is gestopt" (`dashboard/templates/stopped.html`) |

## Data

- **Bron:** geen; er komt niets uit Portflow.
- **Privacy:** zie F4.

## Technische eisen

- Webmanifest met `display: standalone`, `start_url` en `scope` op `/`, en PNG-iconen van 192 en 512 px (plus een `apple-touch-icon`), als vaste bestanden in `dashboard/static/`; geen nieuwe dependency en geen build-stap.
- Een kleine service worker, geserveerd vanaf `/` (zijn bereik is de map waar hij staat), die alleen bij een mislukte paginanavigatie de meldingspagina toont en alle andere verzoeken ongemoeid laat.
- De installatie hoort bij het adres inclusief poort: op een andere poort dan 5050 is het voor de browser een andere app.

## Open vragen

Geen.

## Logboek

- 2026-12-22 – spec aangemaakt
- 2026-12-22 – omvang akkoord (F1–F4); gebruik op een telefoon is niet gevraagd. In bouw
- 2026-12-22 – gebouwd (`dashboard/pwa.py`, `tests/test_pwa.py`). F3 en F4 gecontroleerd in headless Chrome, die ook geen installatiefouten meldt. F1 en F2 nog met de hand controleren: echt installeren in Chrome of Edge en in Safari
- 2026-12-31 – hernummerd van 083 naar 086: upstream gebruikt 083 voor "Eigen periode per student"
- 2026-12-31 – de gebruiker laat de PWA vervallen: het eigen venster van de Rust-app komt ervoor in de plaats ([spec 085](../085-rust-gpui/spec.md)). De code blijft in de Python-app tot die in zijn geheel weggaat
