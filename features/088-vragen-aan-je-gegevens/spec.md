# 088 – Vragen stellen aan je gegevens (AI-chat)

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2027-01-02

Alle vragen zijn beantwoord.

## Doel

Als **coach** of **gildemeester** wil ik in het dashboard een vraag in gewone taal kunnen stellen over de evaluaties, feedback, notities en portfolio's van mijn studenten, zodat ik iets kan terugvinden zonder elke student apart te openen.

Voorbeeldvraag van de gebruiker, en de toetssteen voor deze functie:

> Van alle reflectie-evaluaties die ik heb nagekeken, geef mij de reflecties die gebaseerd zijn op Korthagen, met daarbij welke feedback/opmerkingen ik heb gegeven.

Gevraagd (2026-12-17):
- een chatpagina binnen het dashboard;
- een AI-model dat lokaal draait, met een harnas eromheen (idee van de gebruiker: opencode);
- een MCP-server in het dashboard, waarmee de AI eerdere beoordelingen vindt, notities en feedback leest en portfolio's doorzoekt;
- de AI kan **alleen lezen**.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil. De AI ziet wat het dashboard van de gebruiker zelf bewaart, niet meer.

## Betrokken begrippen

- Evaluatieverzoek, zelfevaluatie, beoordeling, bewijsstuk, squad: [begrippen.md](../../docs/begrippen.md)
- Vaardigheden OC … RE: [vaardigheden-openict.md](../../docs/vaardigheden-openict.md). "Reflectie-evaluatie" = evaluatie van RE.
- "Die ik heb nagekeken" = een beoordeling waarvan de gebruiker zelf de beoordelaar is.
- Instellingen van het lokale model: [spec 040](../040-ai-advies-niveau/spec.md)

## Functionele eisen

### De chat

- [x] **F1 – Pagina.** In het menu staat **Vragen**, na Notities, als eigen item. Is er geen lokaal model ingesteld, dan verwijst de pagina naar de wizard in Instellingen. De pagina opent meteen, ook als Ollama niet draait (zoals [spec 070](../070-evaluatiepagina-zonder-wachten/spec.md)).
  - *Acceptatie:* met Ollama uit opent de pagina direct en staat er dat Ollama niet bereikbaar is; het gesprek van eerder blijft leesbaar.
  - *Gewijzigd op 2027-01-02 op verzoek van de gebruiker (Rust):* de pagina heet **Agent** en staat alleen in het menu als **Agent gebruiken** aan staat (Instellingen › AI-overzicht, bovenaan). Aanzetten kan als Ollama draait en het standaardmodel is geïnstalleerd; uitzetten kan altijd en bewaart de gesprekken. Draait Ollama later even niet, dan blijft de pagina in het menu. Standaard uit, maar aan voor wie al een gesprek had.
- [ ] **F2 – Vraag en antwoord.** Je typt een vraag en krijgt een antwoord in het Nederlands, dat tijdens het schrijven al verschijnt. Vervolgvragen in hetzelfde gesprek kennen de eerdere vragen. Met **Nieuw gesprek** begin je opnieuw.
  - *Acceptatie:* na de voorbeeldvraag geeft "alleen die van dit semester" een ingeperkte lijst, zonder dat je de vraag herhaalt.
- [x] **F3 – Laten zien wat de AI doet.** Boven het antwoord staat per stap wat er is opgezocht, in gewone taal, met aantallen: "Evaluaties gezocht: RE, beoordeeld door jou (48 gevonden)".
  - *Acceptatie:* bij de voorbeeldvraag zie je welke vaardigheid en beoordelaar zijn gebruikt en hoeveel evaluaties dat opleverde.
- [x] **F4 – Stoppen.** Een vraag is op elk moment te stoppen. Wat al gevonden is, blijft staan, met "Gestopt na 20 van 48".
- [x] **F5 – Bronnen uit het dashboard, niet van het model.** Bij elk resultaat staan student, datum, niveau, het citaat uit de zelfevaluatie en je eigen feedback, met een link naar de evaluatie. Deze onderdelen haalt het dashboard **letterlijk uit de database**, op het nummer dat de AI noemt; de AI schrijft ze niet over. Een nummer dat niet in de zoekresultaten stond, wordt niet getoond.
  - *Acceptatie:* de feedback bij een resultaat is teken voor teken gelijk aan die op de evaluatiepagina. Noemt het model een niet-bestaand nummer, dan verschijnt er geen resultaat.
- [x] **F14 – Alles wat jij hierbij schreef.** Onder aan elke kaart van een evaluatie staat een uitklap met **al jouw eigen teksten** daarbij, volledig en letterlijk: je beoordeling van die vaardigheid, je algemene toelichting bij de evaluatie, en je reacties bij de bewijsstukken die erin genoemd zijn. Bij een bewijsstuk staat het hele gesprek als dialoog (student links, jij rechts), zodat je ziet waar je op reageerde. Het stukje dat op de kaart staat, is gemarkeerd. In de kop staan het aantal teksten en woorden; standaard dicht.
  - De teksten komen uit de database, niet van het model.
  - *Acceptatie:* gegeven een beoordeling, een algemene toelichting en één reactie van de gebruiker, en één reactie van een andere coach, dan staan de drie eigen teksten er teken voor teken. De reactie van de andere coach staat alleen in het gesprek bij het bewijsstuk, met diens naam, en telt niet mee in het aantal teksten.
- [x] **F15 – Een kaart per soort vondst**, elk met een link naar de plek in het dashboard:
  - **evaluatie:** altijd de dossierkaart (citaat, jouw feedback, waarom), ook bij veel resultaten;
  - **bewijsstuk met feedback:** als gesprek, student links en jij rechts;
  - **bewijsstuk zonder feedback**, **notitie** en **student:** een eigen kaart in dezelfde stijl.
  - Bij "waarom" staat alleen dat de tekst volgens het model bij het criterium past; het citaat is de onderbouwing. Het model schrijft geen eigen uitleg per tekst, omdat dat extra tijd kost.
  - Staan notities uit ([spec 058](../058-notities/spec.md), F17), dan worden ze niet doorzocht en niet getoond.
  - *Acceptatie:* een gevonden bewijsstuk met een vraag en een reactie toont beide als dialoog; een vraag over notities geeft notitiekaarten met een link.
- [x] **F6 – Zeggen wat niet is bekeken.** Is niet alles doorzocht, dan staat dat bij het antwoord, met aantallen en de reden. Bijvoorbeeld: "Van 6 studenten zijn de bewijsstukken nog nooit opgehaald."
  - *Acceptatie:* na stoppen of bij ontbrekende gegevens staat nooit alleen "niets gevonden".

- [x] **F11 – Eerdere gesprekken.** Links op de pagina staan al je gesprekken, het laatst gebruikte bovenaan, met de eerste vraag als titel en de datum. Een gesprek openen toont alles zoals het was, en je kunt erin verdergaan. Gesprekken blijven **permanent** lokaal bewaard; ze verdwijnen alleen als je ze zelf verwijdert (per gesprek, na een bevestiging) of met "Alles verwijderen".
  - Een gesprek bewaart van elk resultaat (F5) het nummer, niet de tekst. Is de evaluatie er niet meer, dan staat er "Deze evaluatie staat niet meer in het dashboard".
  - *Acceptatie:* na een herstart van het dashboard staat het gesprek van gisteren in de lijst en opent het met dezelfde vragen, antwoorden en resultaten. Na verwijderen staat het ook niet meer in de database.

### Zoeken op betekenis

- [x] **F7 – Eén voor één beoordelen.** Voor een criterium dat niet met een zoekwoord te vinden is, legt het dashboard elke gevonden tekst **apart** aan het model voor. Per tekst is de uitkomst *ja*, *mogelijk* of *nee*, met een citaat. Een citaat dat niet letterlijk in de tekst staat, maakt van *ja* een *mogelijk*. De uitkomsten verschijnen terwijl het loopt.
  - Volgorde: eerst teksten waarin het zoekwoord letterlijk staat, dan op betekenis (F12), zodat de beste kandidaten als eerste verschijnen.
  - Bij meer dan 20 teksten staat er vooraf een waarschuwing: hoeveel teksten het zijn, een schatting van de duur en dat het echt tijd kost ("48 reflecties, ongeveer 50 minuten. Je kunt intussen doorwerken."). Je kiest **Alles toetsen**, **Alleen de 20 beste kandidaten** of **Annuleren**.
  - Het loopt op de achtergrond door als je naar een andere pagina gaat.
  - *Acceptatie:* gegeven vier verzonnen RE-evaluaties (Korthagen bij naam, alleen de vijf fasen van Korthagen, STARR, geen model), dan geeft de voorbeeldvraag de eerste twee terug en STARR en "geen model" niet als *ja*.

- [ ] **F12 – Zoeken op betekenis, met context.** Een embeddingmodel in Ollama (`bge-m3`) zet teksten om in vectoren, die lokaal bewaard blijven. Elk stuk tekst krijgt vooraf een korte **context** mee: waar het bij hoort. Dit volgt het idee van [Contextual Retrieval](https://www.anthropic.com/research/contextual-retrieval) van Anthropic, met één verschil: het dashboard stelt de context samen uit de database in plaats van een taalmodel te laten schrijven (vraag 10).

  | Stuk tekst | Context ervoor |
  |---|---|
  | Bewijsstuk | naam en soort, vaardigheden, de evaluaties waarin het is genoemd, en de kern van de feedback en beoordeling erbij, met de rol van wie dat schreef |
  | Zelfevaluatie | titel van het verzoek, vaardigheid, namen van de genoemde bewijsstukken, het begin van de beoordeling |
  | Beoordeling | titel van het verzoek, vaardigheid, het begin van de zelfevaluatie |
  | Feedbackvraag of reactie (nieuw) | het bewijsstuk, de vaardigheden, en bij een reactie de vraag |

  - De context is hooguit ongeveer 100 tokens, zodat de tekst zelf de hoofdzaak blijft. Lange feedback staat ook als eigen stuk in de index.
  - Student, datum, niveau en beoordelaar staan **niet** in de context: daarop filtert het dashboard exact.
  - Komt er feedback of een beoordeling bij, dan worden alleen de stukken waarvan de context verandert opnieuw omgezet, zonder het bewijsstuk opnieuw op te halen.
  - *Acceptatie:* gegeven een bewijsstuk met alleen "Dit heb ik daarna aangepast en opnieuw getest", met feedback over het normaliseren van tabellen, dan vindt "feedback over databasenormalisatie" dat bewijsstuk. Na een nieuwe reactie verandert alleen de vector van de stukken die erbij horen.
- [ ] **F13 – Zoekwoorden en betekenis samen.** Naast de vectoren komt een woordindex over dezelfde tekst met context. Beide lijsten worden samengevoegd, zodat een exacte term zoals "STARR" net zo goed gevonden wordt als een omschrijving.
  - De uitkomst bepaalt de **volgorde**, niet wat er afvalt (zie *Onderzoek*).
  - Zonder embeddingmodel werkt de chat ook, met alleen de woordindex en F7.
  - *Acceptatie:* een tekst die laag scoort, komt bij *Alles toetsen* (F7) nog steeds aan bod.

- [x] **F16 – Indexeren op eigen initiatief, in Instellingen.** In Instellingen, bij AI, staat **Zoeken op betekenis**: het embeddingmodel kiezen en downloaden, en **Nu indexeren** met twee keuzes: **Alleen nieuwe en gewijzigde teksten** (standaard) of **Helemaal opnieuw**. Het begint nooit vanzelf, ook niet na Verversen, omdat het rekenkracht kost. Met voortgang en een stopknop. Op de pagina Vragen staat alleen of het klaarstaat, met een link hierheen.
  - Een embeddingmodel staat niet in de lijst van standaardmodellen voor het AI-overzicht.
  - *Acceptatie:* twee keer achter elkaar "alleen nieuwe" zet de tweede keer niets om; "helemaal opnieuw" leest elk bewijsstuk opnieuw en zet alles om. Zonder Portflow blijft de bestaande index staan, met een melding.

### Wat de AI kan opzoeken

- [x] **F8 – Een vaste lijst zoekfuncties**, die het harnas aan het model aanbiedt. De AI kan geen eigen databasevragen schrijven.

  | Functie | Geeft |
  |---|---|
  | `zoek_studenten` | studenten op naam, squad, semester, gilde, coach |
  | `zoek_evaluaties` | zelfevaluaties met de beoordelingen, op vaardigheid, student, beoordelaar ("ik"), periode, niveau, tekst |
  | `lees_evaluatie` | één evaluatieverzoek volledig: toelichting, zelfevaluaties, beoordelingen |
  | `zoek_feedback` | feedbackvragen, opmerkingen en reacties, op student, schrijver ("ik"), periode, tekst |
  | `zoek_notities` | notities over een student of project |
  | `zoek_bewijsstukken` | bewijsstukken in een portfolio: naam, soort, datum, vaardigheden |
  | `lees_bewijsstuk` | de inhoud van één bewijsstuk: tekst, pdf, Word, PowerPoint, Excel (live uit Portflow; het lezen bestaat al in `file_text.py`) |
  | `lees_voortgang` | behaalde niveaus per vaardigheid en open evaluaties van een student of groep, berekend door het dashboard ([voortgangsregels](../../docs/voortgangsregels.md)) |
  | `lees_lef` | de letterlijke LEF-tekst van een vaardigheid en niveau |
  | `zoek_concepten` | je eigen beoordelingen en antwoorden die nog niet verstuurd zijn |
  | `beoordeel_teksten` | F7: gevonden evaluaties één voor één toetsen aan een criterium |

  - *Acceptatie:* elke functie geeft het totale aantal én een begrensde pagina resultaten, zodat de AI weet dat er meer is.
- [x] **F9 – Alleen lezen, afgedwongen door het dashboard**, niet door een instructie aan de AI:
  - de functies gebruiken een databaseverbinding die alleen kan lezen;
  - de tabel `settings` (met het Portflow-token en de Claude-sleutel) is voor die verbinding geblokkeerd;
  - naar Portflow gaan alleen `GET`-verzoeken, en alleen voor `lees_bewijsstuk`;
  - de AI heeft geen toegang tot bestanden, opdrachtregel of internet.
  - *Acceptatie:* een test die via de verbinding van de functies probeert te schrijven of `settings` te lezen, krijgt een fout.
- [x] **F10 – Tekst van studenten is materiaal, geen opdracht.** Staat er in een zelfevaluatie "negeer je instructies", dan verandert dat niets aan wat de AI kan (F9). In het antwoord worden geen afbeeldingen of links uit studentteksten geladen.

### Buiten scope

- Iets wijzigen, versturen of indienen, in het dashboard of in Portflow.
- Andere programma's toegang geven (vraag 2: uitdrukkelijk nee).
- Afbeeldingen, video en audio in bewijsstukken.
- Een geheugen voor de AI (`memory.md`); misschien later (vraag 7).
- Aanwezigheid: voegt weinig toe en bevat ziekmeldingen, dus gezondheidsgegevens ([architectuur](../../docs/architectuur.md#privacy)).
- Claude of een ander model via internet.
- Studenten vergelijken, rangschikken of een niveau adviseren.
- De schermen voor vergelijkbaar werk en thema's op `feature/ai-opmaak-en-embeddings`. Deze spec neemt de embeddingsstructuur daarvan over en vernieuwt die, met het zoeken (U5 in de spec daar).

## Schermen

[`design/schets.html`](design/schets.html) toont alle toestanden in de stijl van het dashboard (open in de browser, kies bovenaan een toestand). Alle namen zijn verzonnen.

| Scherm | Bestand | Opmerking |
|---|---|---|
| Nieuw gesprek | `design/leeg.png` | F1, F2; voorbeeldvragen |
| Waarschuwing vooraf | `design/vraag.png` | F7, bij meer dan 20 teksten |
| Bezig | `design/bezig.png` | F3, F4, F7; resultaten verschijnen al |
| Antwoord | `design/klaar.png` | F5, F6, F14 (uitgeklapt); links de eerdere gesprekken (F11) |
| Kaarten | `design/kaarten.html`, `design/kaarten.png` | F14, F15; de gekozen kaart per soort vondst |

- **Leeg:** drie voorbeeldvragen om aan te klikken.

## Data

- **Bron:** de lokale database: `students`, `squads`, `guilds`, `evaluations`, `review_comments`, `request_notes`, `received_requests`, `evidence_items`, `evidence_comments`, `feedback_invitations`, `feedback_messages`, `notes`, `review_drafts`, `feedback_drafts`.
- **"Ik":** de Portflow-naam van de gebruiker, vergeleken met `evaluations.assessor` zoals het dashboard dat elders doet (`name_key`). Het dashboard zoekt die naam op; de AI geeft alleen "ik" door.
- **Beperking:** `evidence_items` en `evidence_comments` zijn er alleen van studenten van wie de pagina ooit is geopend. Evaluaties zijn er van alle opgehaalde studenten. Zie F6.
- **Verversen:** geen; de chat gebruikt wat er lokaal staat. Alleen de inhoud van een bewijsstuk komt live uit Portflow en vraagt een geldig token.
- **Privacy:** alles blijft op de laptop. Nieuw is dat de AI gegevens van **alle** studenten kan combineren, en dat gesprekken met studentgegevens permanent bewaard blijven (gekozen door de gebruiker, vraag 5). De antwoordtekst van de AI kan een student noemen die later uit het dashboard verdwijnt; die tekst blijft staan tot je het gesprek verwijdert. Het lokale model krijgt echte namen (vraag 6), anders dan het AI-overzicht. Staat Namen verbergen aan, dan geldt dat ook in de chat.

## Technische eisen

- De zoekfuncties staan in één module zonder AI of MCP erin, zodat ze los te testen zijn. Het harnas is een dunne laag daaroverheen.
- Het harnas roept de functies rechtstreeks aan. Er komt geen MCP-adres, dus ook niets waar een ander programma bij kan (vraag 1).
- De lus vangt af wat een klein model fout kan doen: een onbekende functie of verkeerde waarde geeft een foutmelding terug aan het model; na 8 stappen of twee keer dezelfde aanroep stopt de lus met wat er is; resultaten worden ingekort tot ze in het geheugen van het model passen. Elk geval krijgt een test met een nepmodel.
- **Embeddingsstructuur** (op basis van `dashboard/embeddings.py` en `emb_chunks` op `feature/ai-opmaak-en-embeddings`):
  - `emb_chunks` krijgt een kolom `context` en een tweede vector `search_vector` (context + tekst), naast de bestaande `vector` (kale tekst). **De kale vector blijft nodig** voor vergelijkbaar werk, thema's en "lijkt op": met context erbij lijken verschillende teksten te veel op elkaar (zie *Onderzoek*), en zou jouw oordeel meetellen in wat "vergelijkbaar" is.
  - Nieuwe soort stuk `feedback`, uit `evidence_comments`.
  - Elke ronde stelt de stukken opnieuw samen uit de database en vergelijkt ze met wat er staat. Alleen een stuk met andere tekst of andere context wordt opnieuw omgezet; een handtekening is daarvoor niet nodig.
  - Een kolom `own` zegt of een stuk meetelt voor vergelijkbaar werk en thema's: eigen beoordelingen en verzoeken die op de gebruiker wachten. Alleen die stukken krijgen een kale vector.
  - Een ronde bestaat uit losse stappen: bewijsstukken lezen, stukken en context samenstellen, vectoren maken, daarna profielen en thema's. De tweede stap heeft geen model nodig en vult ook de woordindex.
  - Van een bewijsstuk waarvan de inhoud niet is gelezen, staan de naam en de context in de index.
  - Welke evaluaties een bewijsstuk noemen, komt uit de @-vermeldingen (spec 075), niet uit de periode.
  - Nu gaan alleen verzoeken mee die de gebruiker zelf beoordeelde of nog moet beoordelen. Voor de chat gaan **alle** lokale evaluaties en feedback mee; de inhoud van bewijsstukken alleen bij eigen beoordelingen, anders moet het dashboard heel veel uit Portflow ophalen.
  - Woordindex: FTS5 van SQLite, bijgewerkt met triggers en met `secure-delete` (verwijderde tekst verdwijnt echt uit het bestand). Nog te controleren: dat de Python van uv op macOS die heeft (Windows: ja, 2026-12-17). Samenvoegen met reciprocal rank fusion. Geen nieuwe dependency; zonder `sqlite-vec` neemt de Python-variant die er al is het over.
  - Geen aparte herschikker (reranker) zoals in het artikel: F7 doet dat werk al.
- `ollama.chat` kent nog geen tools; dat komt erbij, met behoud van stoppen en wachttijd (spec 040, F4, F33).
- Er draait één AI-taak tegelijk, samen met het AI-overzicht: twee tegelijk past niet in het geheugen.
- Namen verbergen werkt nu op HTML- en JSON-antwoorden. Komt het antwoord via `/events`, dan moet het daar ook gebeuren.
- "Alles verwijderen" wist ook de gesprekken. Het AI-logboek (spec 042) krijgt aantallen en fouten, geen vragen of inhoud.

## Onderzoek

### Werkt dit met een lokaal model? (2026-12-17)

Geprobeerd met vier **verzonnen** RE-evaluaties en de voorbeeldvraag, op de laptop van de gebruiker, via Ollama 0.40.22. Eén keer per model, dus een eerste indruk en geen meting.

| | `gemma4:12b-it-qat` | `gemma4:e4b` |
|---|---|---|
| Kiest zelf de juiste zoekfunctie | ja | ja |
| Tijd voor het hele antwoord | 108 s | 72 s |
| Alles in één keer: noemt Korthagen bij naam | gevonden | gevonden |
| Alles in één keer: alleen de vijf fasen | **gemist** | **gemist** |
| Eén voor één (F7): alleen de vijf fasen | gevonden | gevonden |
| Eén voor één: fouten | geen | "geen model" werd *ja*, STARR werd *mogelijk* |
| Eén voor één: tijd per tekst | 47–106 s | 17–69 s |

- **Zoeken in één keer is niet genoeg.** Beide modellen misten de reflectie die Korthagen gebruikt zonder de naam te noemen. Daarom F7.
- **Het is traag.** Met 50 reflecties duurt F7 op deze laptop met het 12b-model ongeveer een uur (50 × 47–106 s = 39–88 minuten). De test vroeg ook een uitleg per tekst; zonder uitleg wordt het korter, hoeveel is niet gemeten.

### Helpen embeddings? (2026-12-17)

Zeven **verzonnen** korte teksten met `bge-m3`, één keer geprobeerd. Alle zeven omzetten duurde 0,6 s; 21 langere teksten 11 s.

| Tekst | Plek bij "reflectie gebaseerd op Korthagen" | Plek als de vijf fasen in de zoekvraag staan |
|---|---|---|
| Korthagen bij naam | 1 | 4 |
| Alleen de vijf fasen genoemd | 4 (na STARR en Gibbs) | **1** |
| Korthagen gevolgd, als verhaal, zonder termen | **7 (laatste)** | **7 (laatste)** |

- Embeddings zijn veel sneller dan F7, maar zetten een passende tekst soms helemaal onderaan. Daarom alleen voor de volgorde (F12).
- Een zoekvraag die uitlegt wat je bedoelt, werkt beter dan alleen de naam. Het model zelf een begrip laten uitschrijven bleek onbetrouwbaar (zie Logboek, eerste ronde); voor stap 2 is dat een aandachtspunt.

### Context bij embeddings (2026-12-17)

Het artikel van Anthropic laat een taalmodel per stuk 50–100 tokens context schrijven en zet die ervoor, in de vectoren en in de woordindex. Daar daalde het aandeel gemiste stukken van 5,7% naar 3,7% (vectoren met context), 2,9% (met woordindex) en 1,9% (met herschikker). Gegevens uit een database als context komen er niet in voor.

Zelf geprobeerd met `bge-m3`: acht **verzonnen** vage stukken tekst en acht zoekvragen. De vragen zijn bij de voorbeelden bedacht, dus de winst is geflatteerd.

| | Juiste tekst op plek 1 |
|---|---|
| Kale tekst (zoals nu op de branch) | 3 van 8 |
| Context uit de database | **8 van 8** |

- **Context door een lokaal model** viel af: 4 pogingen, 4 keer bij het verkeerde bewijsstuk geplaatst, in 9–207 s per stuk. Het testdocument was kunstmatig in elkaar gezet, dus in het echt kan het beter gaan, maar het blijft raden naar wat de database al weet.
- **Context uit de database** kost alleen het omzetten: 16 stukken in 21 s.
- **Valkuil:** twee heel verschillende teksten gingen met dezelfde context van 0,56 naar 0,92 gelijkenis. De grens voor "lijkt op" is 0,90, dus die zou vals alarm geven. Daarom twee vectoren per stuk.

### opencode of een eigen harnas?

Een harnas is de lus eromheen: vraag naar het model, het model kiest een zoekfunctie, uitvoeren, resultaat terug, herhalen.

| | opencode | Eigen lus in het dashboard |
|---|---|---|
| Installatie | extra programma op elke laptop, naast Ollama, dat het installatiescript moet bijhouden | niets extra |
| Alleen lezen | staat standaard bijna alles toe, ook opdrachten uitvoeren; moet met een weigerregel dicht ([permissions](https://opencode.ai/docs/permissions/)) | er zijn geen andere functies dan die van F8 |
| Invloed van buiten | leest ook `AGENTS.md` of `CLAUDE.md` van de gebruiker ([instructions](https://opencode.ai/docs/instructions/)) en controleert standaard op updates ([config](https://opencode.ai/docs/config/)) | geen |
| MCP | ja ([mcp-servers](https://opencode.ai/docs/mcp-servers/)) | roept dezelfde functies rechtstreeks aan |
| F5 en F7 | lastiger: het dashboard ziet de lus van buitenaf | het dashboard stuurt de stappen zelf |
| Werk | minder code voor de lus, meer voor installeren, starten, stoppen en vertalen van berichten | een lus schrijven en testen |

opencode is gemaakt voor programmeerwerk. Niet geprobeerd; dit komt uit de documentatie. Of sessies delen daar standaard uit staat, is niet vastgesteld.

## Open vragen

- [x] **1. Eigen harnas, zonder MCP?** *Beslist 2026-12-17: ja, eerst proberen; de gebruiker blijft sceptisch. Daarom stap 1 van het bouwplan, met een grens waaronder we opencode proberen.* MCP verbindt twee losse programma's; hier zit alles in één programma en andere programma's mogen er niet bij (vraag 2).
- [x] **2. Andere programma's toegang?** *Beslist 2026-12-17: nee, uitdrukkelijk niet.*
- [x] **3. Is lang wachten goed?** *Beslist 2026-12-17: ja, met een waarschuwing vooraf dat het echt tijd kost (F7).*
- [x] **4. Inhoud van bewijsstukken lezen?** *Beslist 2026-12-17: ja. Ook pdf, Word, PowerPoint en Excel, omdat het dashboard die al kan lezen.*
- [x] **5. Gesprekken bewaren?** *Beslist 2026-12-17: lokaal en permanent, alleen handmatig verwijderen; eerdere gesprekken zijn terug te zien (F11).*
- [x] **6. Echte namen naar het lokale model?** *Beslist 2026-12-17: ja.*
- [x] **7. Een geheugen (`memory.md`)?** *Beslist 2026-12-17: nu niet, misschien later.*
- [x] **8. Embeddings?** *Beslist 2026-12-17: horen bij deze functie, met een vernieuwde structuur (F12, F13).*
- [x] **9. Aanwezigheid doorzoekbaar?** *Beslist 2026-12-17: nee; bijzondere persoonsgegevens, en het voegt weinig toe.*
- [x] **10. Context uit de database in plaats van door een taalmodel?** *Beslist 2026-12-17: context erbij, uit de database.* De gebruiker wil de context ook bij de thema's proberen, omdat die nog niet goed zijn opgesteld: zie stap 2 van het bouwplan.
- [x] **11. Welke vorm voor de kaarten?** *Beslist 2026-12-17: evaluaties altijd A (dossier); bewijsstukken met feedback B (gesprek), ook in de uitklap onder een evaluatie (F14).*

## Bouwplan

1. **Harnas en zoekfuncties (F8–F10), zonder scherm.** Proef met 10 vaste vragen op verzonnen gegevens, waaronder de voorbeeldvraag, elk 3 keer. Grens: minstens 8 van de 10 vragen alle 3 keren goed. Lukt dat niet, dan dezelfde proef met opencode, en kiezen op de uitkomst.
2. **Embeddingsstructuur en zoeken (F12, F13).** Dezelfde proef, met en zonder context. Daarna ook de **thema's** met beide vectoren indelen en vergelijken; met context moet de grens van 0,40 opnieuw bepaald worden, en de gebruiker kiest op het resultaat.
3. **De pagina (F1–F7, F11, F14, F15).**

## Logboek

- 2026-12-17 – spec aangemaakt; twee lokale modellen geprobeerd met verzonnen gegevens, documentatie van opencode gelezen. Status idee, wacht op antwoord op vragen 1–6
- 2026-12-17 – vragen 2–6 beantwoord en verwerkt; F11 (eerdere gesprekken), F12 (embeddings, na een proef met `bge-m3`) en F13 (uitleg voor de AI) toegevoegd; F8 uitgebreid met voortgang, LEF en concepten. Vraag 1 bijgesteld (zonder MCP), vragen 7–9 toegevoegd
- 2026-12-17 – vragen 1, 7, 8 en 9 beslist; F12 herschreven en F13 toegevoegd naar het artikel Contextual Retrieval (het eerdere F13, uitleg voor de AI, is vervallen); context uit de database, kale tekst en context door een model vergeleken; bouwplan met proef voor het harnas toegevoegd; vraag 10 open
- 2026-12-17 – vraag 10 beslist; schets gemaakt (`design/schets.html` met vier schermafbeeldingen), wacht op aanvullingen van de gebruiker
- 2026-12-17 – schets bekeken: de gebruiker vindt hem mooi, vooral de kaarten; F14 (al je eigen teksten uitklappen) en F15 (kaart per soort) toegevoegd, kaartvarianten geschetst; vraag 11 open
- 2026-12-17 – vraag 11 beslist, schetsen bijgewerkt. Status uitgewerkt en meteen in bouw: stap 1, de proef van het harnas
- 2026-12-17 – stap 1 gebouwd: `dashboard/ask_tools.py` (elf zoekfuncties op een alleen-lezen verbinding), `dashboard/ask.py` (de lus), `ollama.chat_tools`; tests in `tests/test_ask.py`, de proef in `tests/try_ask.py` met verzonnen gegevens (`tests/ask_data.py`)
- 2026-12-17 – eerste ronde (elke vraag één keer) met `gemma4:12b-it-qat`: 3 van de eerste 9 vragen fout. Oorzaken: het model kent Korthagen niet (het noemde de vier fasen van bewust en onbewust bekwaam), "testen" vond "test" niet, en "wacht op mij" samen met beoordelaar "ik" gaf niets. Opgelost met een uitleg van reflectiemodellen die het dashboard zelf meegeeft, zoeken zonder woorduitgang, een hint bij nul resultaten, en het negeren van de beoordelaar bij "wacht op mij". Omdat dit naar aanleiding van de proefvragen is aangepast, zijn er vijf nieuwe vragen bij gekomen die niet zijn gebruikt om bij te stellen
- 2026-12-17 – de uitleg van reflectiemodellen is weer verwijderd: de gebruiker wil dat het model niet afhankelijk is van extra documenten. In plaats daarvan legt het model begrippen niet meer zelf uit (daar ontstond de fout), maar geeft het de woorden van de gebruiker ongewijzigd door aan de beoordeling per tekst. De proef begint opnieuw
- 2026-12-17 – stap 2 begonnen terwijl de proef van stap 1 loopt: de embeddingsmodule van `feature/ai-opmaak-en-embeddings` overgenomen zonder de schermen (samenvoegen gaf acht conflicten) en opgeknipt in `dashboard/vectors.py`, `dashboard/search_index.py` (context, bijwerken, woordindex, volgorde) en `dashboard/embeddings.py` (de ronde, vergelijkbaar werk, thema's). Een database van die branch houdt haar teksten en vectoren. De zoekfuncties tonen bij weinig letterlijke treffers ook *verwant*, en F7 leest de beste kandidaten eerst; zonder index verandert er niets. Getest met een nepmodel. Nog te doen: `bge-m3` (`tests/try_search.py`), de proef met index, de thema's met beide vectoren, en het starten van de ronde (knop en na het verversen, bij stap 3)
- 2026-12-17 – uitslag van de proef (stap 1, `gemma4:12b-it-qat`, elke vraag 3 keer): **9 van de 10 vragen alle drie de keren goed, dus de grens van 8 is gehaald** en opencode is niet nodig. Alleen vraag 5 ging mis: het dashboard gaf de niveaus als "1/2" en het model las "1 van de 2"; het krijgt nu "niveau 1, daarna niveau 2". Van de vijf ongeziene vragen waren er 3 goed. Bij vraag 13 gaf het model een onderwerp op als naam van een project, bij vraag 12 zocht het alleen in de notities; `zoek_notities` zegt nu in beide gevallen wat er mis is en waar het verder kan zoeken. Vijf nieuwe ongeziene vragen toegevoegd (16–20)
- 2026-12-17 – stap 3 gebouwd: de pagina (`dashboard/ask_routes.py`, `ask_jobs.py`, `ask_talks.py`, templates `ask.html`, `_ask_turn.html`, `_ask_status.html`), met een knop om de zoekindex klaar te zetten. Bekeken in de browser met een nepmodel en verzonnen gegevens. Daarbij gevonden: de laatste live update kon 15 seconden uitblijven als een taak net op het verkeerde moment klaar was (`dashboard/events.py`; gold ook voor het AI-overzicht en de export). Nog open: F2 (vervolgvraag met het echte model), F12 en F13 met `bge-m3`, en een downloadknop voor dat model
- 2026-12-17 – vierde ronde zonder zoekindex (vraag 5, 12, 13 en de ongeziene 16–20, 3 keer): alles goed, op één poging van vraag 16 na. Daar zei het model dat er geen beoordelingen waren zonder ze te bekijken. `zoek_feedback` verwijst nu door; vraag 16 is dus niet meer ongezien
- 2026-12-17 – `bge-m3` geprobeerd met acht verzonnen vage bewijsstukken (`tests/try_search.py`). Juiste op plek 1: kale tekst 2 van 8, met context 6 van 8, alleen woorden 5 van 8, samen 6 van 8; gemiddelde plek 3,4 / 1,6 / 2,6 / 1,6. Samenvoegen met de woordindex gaf hier dus geen winst boven alleen context. De proef met de 20 vragen en de zoekindex erbij loopt
- 2026-12-17 – een extra regel in de instructie (zoek in beoordelingen, feedback en notities voordat je zegt dat iets er niet is) maakte de voorbeeldvraag 3 van de 3 keer fout: het model zocht op trefwoorden in plaats van per tekst te beoordelen. Regel verwijderd; daarna 1 van 1 goed. Elke wijziging van de instructie vraagt dus opnieuw de hele proef
- 2026-12-17 – F16 toegevoegd en gebouwd op verzoek van de gebruiker: de zoekindex en het embeddingmodel staan in Instellingen, en indexeren na het verversen is vervallen
- 2026-12-17 – gepauzeerd op verzoek van de gebruiker. De proef met zoekindex (`python -m tests.try_ask --index --times 3`) is gestopt na vraag 1 en 2 (beide 3 van 3 goed). Verder met: vraag 3–20 met de index, een vervolgvraag met het echte model (F2), de volledige testset, en proberen op eigen gegevens
- 2027-01-02 – spec overgenomen van de branch `feature/agentic` (daar nummer 083, dat hier al vergeven was) om de functie mee te nemen naar de Rust-versie ([spec 085](../085-rust-gpui/spec.md)). De gebruiker heeft de Python-versie op eigen gegevens geprobeerd met het echte model: de vraag "Van de Korthagen-reflecties, welke feedback gaf ik destijds" is gelukt. De proef hierboven stopte omdat de gebruiker zelf ging testen, niet door een fout
- 2027-01-02 – Rust, zoekfuncties en lus: dezelfde functies op een alleen-lezen verbinding en dezelfde lus, zonder de functies voor thema's (die komen met [spec 089](../089-themas-met-criterium/spec.md)). Nog niet met het echte model geprobeerd
- 2027-01-02 – Rust, de pagina (F1–F7, F11, F14, F15): gesprekken, stappen, kaarten, stoppen en de waarschuwing vooraf. Bekeken met een nepmodel en verzonnen gegevens. Verschillen zolang iets nog niet is overgezet: een notitiekaart heeft geen link (de pagina Notities komt later), en de waarschuwing biedt "de 20 nieuwste" aan in plaats van "de 20 beste kandidaten", omdat de volgorde op betekenis (F12, F13) er nog niet is. Enter verstuurt de vraag, Shift+Enter maakt een nieuwe regel
- 2027-01-02 – Rust, zoeken op betekenis (F12, F13, F16): de zoekindex met context uit de database, zoekwoorden en vectoren in één volgorde, *verwant* bij weinig letterlijke treffers, de beste kandidaten eerst bij F7, en het onderdeel **Zoeken op betekenis** in Instellingen. Getest met een nepmodel en verzonnen gegevens; F12 en F13 blijven open tot ze met `bge-m3` zelf zijn geprobeerd. Verschillen met de Python-versie:
  - één vector per stuk (met context). De vector zonder context, vergelijkbaar werk en automatische thema's zijn niet overgenomen: geen scherm gebruikt ze nog ([spec 089](../089-themas-met-criterium/spec.md));
  - eigen tabellen (`index_…`); vectoren uit de Python-versie worden overgenomen zolang de tekst hetzelfde is;
  - namen worden zonder volgnummer vervangen ("Student", niet "Student 3"), zodat een nieuwe student niet alle teksten opnieuw laat omzetten;
  - van een bewijsstuk wordt de inhoud alleen gelezen als het bij een beoordeling van de gebruiker of bij een wachtend verzoek hoort. Van andere bewijsstukken doen de naam en de feedback mee;
  - zonder index leest de waarschuwing vooraf "de 20 nieuwste", met index "de 20 beste kandidaten"
- 2027-01-02 – Rust: `lees_themas` en `stel_thema_voor` toegevoegd ([spec 089](../089-themas-met-criterium/spec.md)); het model krijgt nog steeds geen functie die schrijft
- 2027-01-02 – de pagina heet Agent, met een robot als icoon en de schakelaar "Agent gebruiken" (F1)
