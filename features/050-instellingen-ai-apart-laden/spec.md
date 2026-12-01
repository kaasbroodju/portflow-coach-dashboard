# 050 – Instellingen opent meteen, ook als Ollama niet draait

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-01

## Doel

Als **coach** of **gildemeester** wil ik dat Instellingen meteen opent, ook als Ollama niet draait, zodat ik zonder wachten iets anders kan instellen.

Nu vraagt het dashboard bij het openen van Instellingen eerst aan Ollama hoe het ervoor staat, voor de sectie AI-advies ([spec 040](../040-ai-advies-niveau/spec.md), F11, F27–F33). Draait Ollama niet, dan wacht de hele pagina tot die vraag opgeeft: volgens de meting van Morris ongeveer 2 seconden.

Gebaseerd op het voorstel van Morris in [pull request #2](https://github.com/petersnoek-hu/portflow-coach-dashboard/pull/2) (daar alleen in het logboek van spec 040, F11). Gemeten door hem: Instellingen in 25 ms in plaats van 2 s.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- AI-advies, Ollama, model ([spec 040](../040-ai-advies-niveau/spec.md)); logboek van het AI-advies ([spec 042](../042-ai-logboek/spec.md))

## Functionele eisen

- [x] **F1 – Instellingen meteen.** Instellingen opent zonder op Ollama te wachten. De sectie **AI-advies** staat op haar plek met de kop, en daaronder eerst **"Ollama controleren…"**. Zodra de status er is, verschijnt de inhoud van de sectie op die plek, zoals hij nu is (status, standaardmodel, downloaden, de laptopinstellingen, de knop "AI-advies instellen" en het logboek van spec 042).
  - *Acceptatie:* Ollama is gestopt → Instellingen staat er meteen; "Ollama controleren…" maakt na ongeveer 2 s plaats voor "Ollama is niet gevonden op deze laptop."
  - *Acceptatie:* Ollama draait → de sectie toont dezelfde inhoud als voorheen.
- [x] **F2 – Alles in de sectie werkt zoals voorheen.** Ook nadat de sectie later is geladen, werken de voortgangsbalk van het downloaden (F28), de schuifregelaar van de processorkernen (F29), het opslaan van het standaardmodel en de laptopinstellingen (met "✓ Opgeslagen"), en de knop "Kopiëren" van het logboek (spec 042). Na het opslaan komt de gebruiker terug bij de sectie, zoals nu.
  - *Acceptatie:* standaardmodel opslaan → terug op Instellingen bij AI-advies, met "✓ Opgeslagen" bij het model; laptopinstellingen opslaan → idem bij de laptopinstellingen.
- [x] **F3 – Als het niet lukt.** Kan de sectie niet worden geladen (bijvoorbeeld omdat het dashboard net opnieuw start), dan staat er **"De status kon niet worden opgehaald."** De rest van Instellingen werkt gewoon.
  - *Acceptatie:* de route voor de sectie geeft een fout → die zin staat in de sectie, de andere secties werken.
- [x] **F4 – Logboek.** De controle van Ollama komt in het logboek van spec 042 zoals nu: één keer per keer dat Instellingen wordt geopend.
  - *Acceptatie:* Instellingen openen met een gestopte Ollama → in het logboek één regel (of één regel met een hoger aantal keer) "Ollama", zoals nu.

### Buiten scope

- De pagina van een evaluatie en de wizard "AI-advies instellen": die wachten nog steeds op Ollama, omdat ze zonder de status niet verder kunnen.
- Een kortere wachttijd voor Ollama zelf.

## Schermen

Geen nieuw ontwerp. De sectie AI-advies in Instellingen ziet er na het laden uit zoals nu; tijdens het laden staat alleen de kop met "Ollama controleren…" (in de stijl van de andere grijze uitleg, `muted`).

## Data

- **Bron:** Ollama op de eigen laptop (zoals nu); geen Portflow.
- **Privacy:** geen verandering.

## Technische eisen

- Een nieuwe route `GET /instellingen/ollama` geeft alleen de inhoud van de sectie (een eigen template), met dezelfde gegevens als nu. De parameters `?model=ok` en `?laptop=ok` gaan mee, zodat "✓ Opgeslagen" blijft werken.
- `app.js` laadt de sectie na de pagina en koppelt daarna het downloaden, de schuifregelaar en de knop Kopiëren; een link naar een anker in de sectie (`#ai-laptop`) komt daarna nog op de goede plek.
- Morris' code uit pull request #2 (`_ai_status.html`, `data-load-fragment` in `app.js`) is het uitgangspunt, aangevuld met het logboek van spec 042 en de wachttijd van spec 040, F33, die er sinds zijn pull request bij zijn gekomen.
- Tests: Instellingen wacht niet op Ollama (geen aanroep naar Ollama bij `GET /instellingen`), en de sectie geeft dezelfde inhoud als voorheen.

## Open vragen

- [x] Akkoord met deze spec, met de teksten van Morris (gebruiker, 2026-12-01).

## Logboek

- 2026-12-01 – spec aangemaakt op basis van het voorstel van Morris in pull request #2 (apart laden van de Ollama-status in Instellingen). Nummer 050, omdat 049 inmiddels bezet is (Duaal als invulling)
- 2026-12-01 – akkoord van de gebruiker; gebouwd op branch `feature/050-instellingen-ai-apart`: de inhoud van de sectie in `_ai_status.html`, route `ai.settings_status` (`GET /instellingen/ollama`, met het logboek van spec 042 en de wachttijd van spec 040, F33), de route van Instellingen vraagt Ollama niets meer; `app.js` laadt `[data-load-fragment]` na de pagina en koppelt daarna het downloaden, de schuifregelaar en Kopiëren (`initAi`). Tests in `tests/test_settings_ai_section.py`; de tests van spec 040 en 042 die de sectie lazen, lezen nu `/instellingen/ollama`. Hele suite groen (788 tests)
- 2026-12-01 – in de ontwikkelversie nagekeken: Instellingen in 6 ms, de sectie apart in 25 ms (Ollama draait) of 7 ms (Ollama niet bereikbaar, verbinding meteen geweigerd; de 2 s van Morris ontstaan als de verbinding blijft hangen). Na `?laptop=ok#ai-laptop`: sectie geladen, "✓ Opgeslagen" bij de laptopinstellingen, de pagina springt naar de laptopinstellingen, de schuifregelaar werkt. Met een adres dat niet bestaat: "De status kon niet worden opgehaald." Door de gebruiker nog niet bekeken
- 2026-12-01 – door de gebruiker bekeken: werkt. Status klaar
