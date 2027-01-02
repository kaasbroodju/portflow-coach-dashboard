# 055 – Evaluatie invullen op de evaluatiepagina

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-08

## Doel

Als **coach** of **gildemeester** wil ik een evaluatieverzoek op de evaluatiepagina niet alleen voorbereiden, maar ook **invullen**: links lees ik de uitleg van de student en bekijk ik zijn bestanden, rechts ken ik per vaardigheid een niveau toe en schrijf ik mijn toelichting. Zo hoef ik niet heen en weer tussen het dashboard en Portflow.

Herindeling van de evaluatiepagina uit [spec 039](../039-evaluatie-voorbereiden/spec.md). Overgenomen uit pull request #15 van Morris (daar spec 055). De pagina Evaluaties zelf (de lijst) valt onder [spec 065](../065-evaluaties-indelen/spec.md).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Invullen kan alleen bij een open verzoek **aan de gebruiker** ([spec 046](../046-ingediend-bij-collega/spec.md)). Bij een verzoek aan een collega of een al beoordeeld verzoek toont het rechterdeel alleen de gegeven niveaus en toelichtingen (F11).

## Betrokken begrippen

- Evaluatieverzoek, zelfevaluatie, beoordeling: [begrippen.md](../../docs/begrippen.md)
- Vaardigheden OC … RE, wie beoordeelt: [vaardigheden-openict.md](../../docs/vaardigheden-openict.md)
- Niveaus `0` … `4`: [voortgangsregels.md](../../docs/voortgangsregels.md)
- Bestanden bekijken: [spec 038](../038-bestanden-bekijken/spec.md)

## Functionele eisen

- [x] **F1 – Twee kolommen over de hele breedte.** Direct onder de bovenbalk is de pagina verdeeld in een **linkerdeel van ongeveer 70%** en een **rechterdeel van ongeveer 30%**. De pagina gebruikt de hele breedte van het venster (geen maximale breedte) en de twee delen vullen de hoogte tot onderaan het venster; elk deel **scrolt apart**. Op een smal scherm (onder 1100 px) staat het rechterdeel onder het linkerdeel en scrolt de pagina gewoon. Er staat **geen kaart met het verzoek** boven: het kruimelpad noemt de student (met link) en de titel. Verversen haalt deze student nog steeds als eerste op (spec 039 F14, spec 041 F3).
  - *Acceptatie:* op een scherm van 2560 px breed loopt de pagina tot de rechterrand; scrollen in het linkerdeel laat het rechterdeel staan, en andersom.
  - *Sinds 2026-12-16* is 70% / 30% de standaard: de scheiding is te verslepen, zie [spec 078](../078-verdeling-evaluatiepagina/spec.md).
- [x] **F2 – Links: tabbladen.** Bovenaan het linkerdeel staat een rij knoppen: **Uitleg**, **AI-overzicht** ([spec 067](../067-ai-overzicht/spec.md)), een scheidingslijn, en daarna één knop per bewijsstuk dat de student noemt (vermelding "@naam" in de toelichting, de algemene toelichting of een zelfevaluatie), in de volgorde waarin ze voor het eerst genoemd worden. Eén knop is actief; standaard is dat Uitleg.
  - *Acceptatie:* een verzoek met "@Onderzoek.docx" en "@Poster.png" in de zelfevaluatie toont de knoppen "Uitleg", "AI-overzicht" | "Onderzoek.docx", "Poster.png".
- [x] **F3 – Uitleg.** Onder de knop Uitleg staan de toelichting bij het verzoek en de algemene toelichting (spec 039 F5, spec 037 F9), en per gevraagde vaardigheid de zelfevaluatie met het gevraagde niveau. Een klik op een vermelding in de tekst opent het tabblad van dat bewijsstuk.
  - *Acceptatie:* een klik op de link "@Onderzoek.docx" in de zelfevaluatie maakt het tabblad "Onderzoek.docx" actief; er gaat geen zijpaneel open.
- [x] **F4 – Bewijsstuk bekijken.** Het tabblad van een bewijsstuk toont in het linkerdeel hetzelfde als het zijpaneel nu ([spec 036](../036-bewijsstuk-lezen/spec.md), [spec 038](../038-bestanden-bekijken/spec.md)): de tekst of het bestand (pdf, afbeelding, video) met **Groot bekijken** en **Downloaden**, en de feedbackvragen erop. Het wordt pas opgehaald als je het tabblad voor het eerst opent.
  - *Acceptatie:* tabblad "Onderzoek.docx" toont het document als pdf; terug naar Uitleg en weer terug haalt het niet opnieuw op.
- [x] **F4a – AI-overzicht.** Het tabblad AI-overzicht bevat het blok van [spec 040](../040-ai-advies-niveau/spec.md) zoals [spec 067](../067-ai-overzicht/spec.md) het maakt: zonder "Jouw oordeel" en zonder niveau-advies. Het staat los van het rechterdeel. Komt de pagina terug na een actie van het overzicht (adres eindigt op `#ai-advies`), dan is dat tabblad actief.
  - *Acceptatie:* na "Overzicht vragen" staat het tabblad AI-overzicht open met de voortgang.
- [x] **F5 – Rechts: niveau per vaardigheid.** Per gevraagde vaardigheid (OC … RE) staan de code en de naam, het niveau dat de student vraagt en de niveaus `0` … `4` **verticaal onder elkaar**. Elk niveau toont "**N · titel**" (de titel van dat niveau in LEF; bij `0` "Startniveau"). Het gekozen niveau toont daaronder ook de **omschrijving**: de LEF-tekst van dat niveau, letterlijk uit [vaardigheden-niveaus-LEF.md](../../docs/vaardigheden-niveaus-LEF.md).
  - *Acceptatie:* bij KO staan vijf regels onder elkaar, "0 · Startniveau" tot "4 · …"; je klikt op 2 → onder "2 · <titel>" staat de LEF-tekst van KO niveau 2; je klikt op 3 → die van niveau 3, en die van 2 is weg.
- [x] **F6 – Rechts: toelichting.** Per vaardigheid een tekstvak voor je toelichting. Sinds [spec 073](../073-concept-naar-portflow/spec.md) (F0) staat daarboven ook een tekstvak voor de algemene toelichting.
  - *Acceptatie:* bij een verzoek met OC en KO staan twee tekstvakken: OC en KO.
- [x] **F7 – Wie beoordeelt.** Bij elke vaardigheid staat wie hem beoordeelt (coach of gildemeester, [vaardigheden-openict.md](../../docs/vaardigheden-openict.md)). Alle gevraagde vaardigheden zijn in te vullen.
  - *Acceptatie:* bij PL staat "gildemeester beoordeelt" en PL is in te vullen.
- [x] **F8 – Concept bewaren.** Wat je invult, wordt lokaal bewaard terwijl je typt ("Concept bewaard"). Kom je terug op de pagina (bijvoorbeeld via Te beoordelen), dan staat het er nog. **Alles verwijderen** ([spec 014](../014-alles-verwijderen/spec.md)) wist de concepten.
  - *Acceptatie:* je kiest niveau 2 en typt een zin, gaat naar Evaluaties en weer terug → niveau 2 en de zin staan er nog.
- [x] **F9 – Kopiëren.** Bij elke toelichting staat een knop **Kopiëren**, zodat je de tekst in Portflow kunt plakken. Sinds [spec 073](../073-concept-naar-portflow/spec.md) kan het dashboard het concept ook in Portflow zetten (niet indienen).
  - *Acceptatie:* Kopiëren bij OC zet de tekst van OC op het klembord en toont kort "Gekopieerd".
- [x] **F10 – Weg van deze pagina.** Niet meer op de evaluatiepagina (gekozen 2026-12-08): de knoppen **Vorige / Volgende** (spec 039 F13), **Stand van zaken** met de weekgrafiek (spec 039 F2, F3), de tijdlijn **Bewijsstukken per vaardigheid** (F7), en per vaardigheid de lijsten bewijsstukken, eerdere evaluaties en feedbackvragen (F8, F11, F12). De LEF-tekst (F10) staat nu rechts (F5). Stand van zaken en de bewijsstukken staan op de studentpagina ([spec 032](../032-studentpagina/spec.md)), bereikbaar via de naam van de student.
  - *Acceptatie:* de evaluatiepagina bevat geen voortgangstabel, weekgrafiek of bewijsstukkentijdlijn meer.
- [x] **F11 – Alleen lezen bij een ander of na beoordelen.** Is het verzoek niet (meer) open aan de gebruiker (aan een collega, of al beoordeeld), dan is het rechterdeel niet in te vullen. Het toont per vaardigheid het gegeven niveau en de toelichting van de beoordelaar; is er nog niets gegeven, dan staat er "Nog niet beoordeeld".
  - *Acceptatie:* een beoordeeld verzoek toont rechts bij OC "niveau 2" met de tekst van de coach, zonder keuzes of tekstvakken.

### Buiten scope

- Versturen naar Portflow: dat doet [spec 073](../073-concept-naar-portflow/spec.md) (als concept) en [spec 074](../074-naar-portflow/spec.md) (concept, bewerken in Portflow of definitief indienen).
- Het rechterdeel koppelen aan het AI-overzicht (gekozen 2026-12-08: los; "Jouw oordeel" vervalt door spec 067).
- De pagina Evaluaties (lijst): [spec 065](../065-evaluaties-indelen/spec.md).
- Bewijsstukken die de student niet noemt (die staan op de studentpagina).

## Schermen

Schets (nog geen ontwerp in `design/`):

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ Evaluaties › Lotte de Vries › PL & BD 2e evaluatie   (bovenbalk)                     │
├───────────────────────────────────────────────────────────┬──────────────────────────┤
│ [Uitleg] [AI-advies] │ [Onderzoek.docx] [Poster.png]      │ Jouw beoordeling         │
│ ───────────────────────────────────────────────────────── │                          │
│ Toelichting van de student                              ▲ │ PL Plannen · vraagt 2  ▲ │
│  … tekst met @Onderzoek.docx …                          █ │  ○ 0 · Startniveau     █ │
│                                                         █ │  ○ 1 · <titel>         █ │
│ PL · vraagt 2 · zelfevaluatie                           │ │  ● 2 · <titel>         │ │
│  … tekst …                                              │ │    <LEF-omschrijving>  │ │
│ BD · vraagt 1 · zelfevaluatie                           │ │  ○ 3 · <titel>         │ │
│  … tekst …                                              │ │  ○ 4 · <titel>         │ │
│                                                         │ │  ┌──────────────────┐  │ │
│                     (scrolt apart)                      │ │  │ toelichting …    │  │ │
│                                                         ▼ │  └────────[Kopiëren]┘  ▼ │
└───────────────────────────────────────────────────────────┴──────────────────────────┘
```

## Data

- **Concept:** nieuwe lokale tabel `review_drafts` (verzoek, vaardigheid, niveau, tekst, bijgewerkt), los van `ai_judgment` (spec 040). Geen nieuwe Portflow-aanroepen.
- **Bestanden:** zoals spec 038 (`preview-url`), bij het openen van het tabblad.
- **Privacy:** concepten blijven lokaal; "Alles verwijderen" wist ze.

## Technische eisen

- Uitgangspunt is de code van Morris in pull request #15 (`evaluation_page.html`, `evaluation_page.py`, `review_drafts.py`, `tests/test_evaluation_page.py`), zonder wat bij andere specs van die pull request hoort (embeddings, AI-overzicht, thema's).
- Hergebruik de bestandsweergave van spec 038, `lef.py` en `evidence.safe_html`.
- De live-updates van [spec 063](../063-live-bijwerken/spec.md) blijven werken op deze pagina (AI-advies, Verversen).
- Bij het bouwen spec 039 bijwerken (F2, F3, F7, F8, F10–F13 verplaatst of vervallen) en spec 040 (het blok staat in een tabblad).
- Tests met verzonnen namen.

## Open vragen

- [x] Versturen naar Portflow? Nee, alleen lokaal (F9).
- [x] Wat gaat weg? Zoals Morris: Vorige/Volgende, Stand van zaken, bewijsstukkentijdlijn en de lijsten per vaardigheid (F10; gekozen 2026-12-08).
- [x] Bestandenviewer: rij knoppen bovenaan met Uitleg, AI-overzicht en genoemde bestanden (F2–F4).
- [x] Rechterdeel: niveau + toelichting per vaardigheid, LEF-tekst bij het gekozen niveau (F5–F7).
- [x] Verzoek aan een collega of al beoordeeld: alleen de gegeven niveaus en toelichtingen tonen (F11).
- [x] "Jouw oordeel" van het AI-advies en het rechterdeel: los, zoals Morris (F4a; gekozen 2026-12-08).
- [x] Vaardigheden van de andere rol: allemaal invulbaar (F7).

## Logboek

- 2026-12-06 – spec gemaakt en gebouwd door Morris in pull request #15
- 2026-12-08 – overgenomen in deze repository; keuzes opnieuw bevestigd door de gebruiker (weghalen zoals Morris, "Jouw oordeel" los). Status uitgewerkt
- 2026-12-08 – op verzoek van de gebruiker: het tabblad heet AI-overzicht en "Jouw oordeel" vervalt ([spec 067](../067-ai-overzicht/spec.md)); F2 en F4a aangepast
- 2026-12-08 – gebouwd op basis van de code van Morris (pull request #15); door de gebruiker bekeken en op klaar gezet. Status klaar
- 2026-12-14 – F6, F9 en *Buiten scope* bijgewerkt voor [spec 073](../073-concept-naar-portflow/spec.md): algemene toelichting erbij, versturen als concept
- 2027-01-02 – F5 bevestigd door de gebruiker: de LEF-tekst verschijnt pas bij het gekozen niveau ([spec 087](../087-ux-review/spec.md))
- 2027-01-02 – aangepast door [spec 087](../087-ux-review/spec.md), R7 en R8 (Rust-versie): een klik op het gekozen niveau zet het uit (F5); Kopiëren is een link naast de naam van het veld (F9)
