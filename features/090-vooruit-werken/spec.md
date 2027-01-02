# 090 – Vooruit werken

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2027-01-02

## Doel

Als **coach** of **gildemeester** wil ik met één knop de AI alvast al het zware werk laten doen, bijvoorbeeld terwijl ik slaap, zodat alles klaarstaat als ik ga beoordelen.

Het indexeren en het laden van het taalmodel kosten veel rekenkracht. Daarom begint dit nooit vanzelf (keuze van de gebruiker, 2026-12-17).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Evaluatieverzoek: [begrippen.md](../../docs/begrippen.md)
- AI-overzicht: [spec 067](../067-ai-overzicht/spec.md); zoekindex: [spec 088](../088-vragen-aan-je-gegevens/spec.md), F16

## Functionele eisen

- [x] **F1 – Eén knop.** In Instellingen, bij AI, staat **Vooruit werken**, met wat er te doen is en een schatting van de duur: "120 nieuwe teksten indexeren en 8 AI-overzichten maken".
- [x] **F2 – Volgorde.** Eerst de zoekindex bijwerken (alleen nieuw en gewijzigd), dan één voor één de AI-overzichten, dan het toetsen aan thema's ([spec 089](../089-themas-met-criterium/spec.md)).
- [x] **F3 – Alleen lokaal.** Vooruit werken gebruikt altijd het lokale model, nooit Claude.
- [x] **F4 – Wat klaar is, blijft.** Stoppen kan altijd. Opnieuw starten slaat over wat al gedaan is.
  - *Acceptatie:* gegeven 3 verzoeken waarvan 1 met een overzicht, dan worden er 2 gemaakt; na stoppen halverwege maakt de volgende keer alleen de rest.
- [x] **F5 – Een fout houdt de rest niet tegen.** Lukt een overzicht niet, dan gaat het door met het volgende. Na afloop staat er wat gelukt is en wat niet, met de reden.
- [ ] **F6 – Laptop wakker houden.** Zolang het loopt, gaat de laptop niet vanzelf in slaapstand; daarna weer wel. Het scherm mag uitgaan. De klep dichtdoen of het dashboard sluiten stopt het werk wel; dat staat erbij.

### Buiten scope

- Vanzelf starten op een vast tijdstip.
- Iets indienen of naar Portflow schrijven.

## Schermen

Instellingen › **Vooruit werken** (bij de groep AI): uitleg, "Te doen" met een schatting, de knop Vooruit werken, tijdens het werk de voortgang met Stoppen, na afloop wat gelukt is en wat niet.

## Data

- **Bron:** de openstaande verzoeken in `received_requests`, de tabel `ai_advice` en de zoekindex ([spec 088](../088-vragen-aan-je-gegevens/spec.md)). Bewijsstukken worden live uit Portflow gelezen; het token kan 's nachts verlopen.
- **Privacy:** alles blijft op de laptop.

## Technische eisen

- Wakker houden zonder nieuwe dependency: `SetThreadExecutionState` op Windows, `caffeinate` op macOS, `systemd-inhibit` op Linux.
- Eén model tegelijk in het geheugen: het embeddingmodel is klaar voordat het taalmodel laadt.

## Open vragen

- [x] **1. Welke evaluaties krijgen een overzicht?** *Beslist 2026-12-17: verzoeken die op de gebruiker wachten en nog geen overzicht hebben. Een bestaand overzicht wordt niet opnieuw gemaakt; verversen doet de gebruiker zelf.*

## Logboek

- 2026-12-17 – spec aangemaakt op verzoek van de gebruiker
- 2026-12-17 – vraag 1 beslist; gebouwd in `dashboard/ahead.py` met knop en voortgang in de AI-instellingen; toetsen aan thema's meegenomen. F1–F3 nagelopen met een nepmodel; F4–F6 nog na te gaan bij een echte nachtelijke ronde
- 2027-01-02 – spec overgenomen van de branch `feature/agentic` (daar nummer 085) om de functie mee te nemen naar de Rust-versie ([spec 085](../085-rust-gpui/spec.md)). De gebruiker heeft met de Python-versie een echte nachtelijke ronde gedraaid: gelukt
- 2027-01-02 – gebouwd in Rust, in dezelfde volgorde en met één knop Stoppen voor alles. Getest met een nepmodel en verzonnen gegevens, ook het voorbeeld van F4 (stoppen halverwege). Verschillen met de Python-versie: ook op Linux blijft de laptop wakker, en "Te doen" noemt het bijwerken van de zoekindex zonder aantal teksten. F6 is nagegaan op Linux (de blokkade is er tijdens het werk en is weg als het dashboard sluit); op Windows en macOS nog niet geprobeerd, en de Windows-code is nog niet gecompileerd
