# 063 – Live bijwerken zonder polling (SSE)

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-07

## Doel

Als **coach** wil ik dat open tabbladen van het dashboard meteen bijwerken als er iets verandert (Portflow-status, ophaalronde, AI-advies, export, embeddings), zonder dat elk tabblad steeds zelf de server vraagt of er iets nieuws is.

Nu vraagt `app.js` op zes plekken de server periodiek om de status (elke 1–60 s per tabblad). Dat is verspilling als er niets gebeurt, en traag (tot 60 s) als er wél iets gebeurt. Met Server-Sent Events (SSE) meldt de server zelf wanneer iets verandert.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil: het gaat om de techniek achter het bijwerken.

## Betrokken begrippen

- Geen vaardigheden of niveaus. Verversen en ophaalronde: zie `docs/architectuur.md` › Verversen en spec 041 (F7).

## Huidige polling (inventarisatie 2026-12-07)

| Waar | Endpoint | Interval | Spec |
|---|---|---|---|
| Portflow-status + ophaalronde (elke pagina) | `GET /portflow/status` | 60 s; 2 s bij inloggen; 1,5 s tijdens ophalen | 003, 041 |
| Bijwerken van de app | versie-check | 2 s | 020 (U3) |
| AI-advies per kaart | `data-advice` | 3 s na fout | 040/061 |
| Model downloaden (AI-instellingen) | `ai.pull_status` | 1 s | 050 |
| Embeddings voorbereiden | `embeddings/status` | 1,5 s | 060 |
| Student exporteren | `/exporteren/status` | 1 s | 054 |

## Functionele eisen

- [x] **F1** – Eén SSE-verbinding per browser, niet per tabblad.
  - *Acceptatie:* gegeven 8 open tabbladen, dan staat er hooguit één `EventSource` open naar `/events` en laden pagina's in elk tabblad gewoon (browsers staan maar 6 verbindingen per server toe; een SSE-verbinding per tabblad zou het dashboard bij veel tabbladen laten vastlopen).
- [x] **F2** – De server stuurt een gebeurtenis zodra iets verandert: Portflow-status, een student in de ophaalronde is klaar, ronde klaar, AI-advies klaar, voortgang van download/embeddings/export.
  - *Acceptatie:* gegeven een lopende ophaalronde, wanneer een student op het scherm is opgehaald, dan werkt dat tabblad binnen 1 s bij, zonder periodiek verzoek.
- [x] **F3** – **Statusgebeurtenissen bevatten de gegevens zelf** (keuze gebruiker 2026-12-07). De server stuurt de nieuwe stand mee; het tabblad vraagt niets na. Per soort:
  - `portflow`: wat `/portflow/status` nu teruggeeft (toestand, ophaalronde, opgehaalde studenten) plus de door de server gemaakte HTML van statusknop, Verversen-knop, banner, gebruiker in de zijbalk en avatar. Het veld `next` in die formulieren vult app.js zelf met het pad van het tabblad, zodat de HTML voor elk tabblad dezelfde is;
  - `update`, `advice`, `pull`, `embeddings`, `export`: wat hun statusendpoints nu teruggeven (voortgang, klaar, foutmelding; bij advies de HTML van de kaart).
  - **Inhoud van de pagina** (vaardigheidscellen, weekgrafiek, Te beoordelen, `data-live` uit spec 041 F7) hangt af van de pagina en de filters van dat tabblad. Die stuurt de server niet mee: het bericht `portflow` noemt welke studenten in de lopende ronde zijn opgehaald (`fetch_students`), en een tabblad waarop die student staat haalt zijn `data-live`-onderdelen op zoals nu. Zo kent de server geen tabbladen of paden en blijft alle HTML op één plek gemaakt.
  - *Acceptatie:* tijdens een ophaalronde doet een tabblad geen verzoek naar `/portflow/status`; de voortgang op de knop loopt toch mee.
- [ ] **F4** – Valt de verbinding weg (app herstart, laptop uit slaap), dan herstelt hij vanzelf en haalt elk tabblad één keer de actuele stand op.
  - *Acceptatie:* na het herstarten van de app is de status binnen 5 s weer actueel, zonder herladen.
- [x] **F5** – De bestaande pollers verdwijnen; er blijft geen `setTimeout`-lus over die de server om status vraagt.
- [x] **F6** – **Een gemiste melding herstelt zichzelf.** Elke statusgebeurtenis bevat de volledige actuele stand van die soort, geen verschil met de vorige; de volgende gebeurtenis van dezelfde soort maakt een gemiste dus goed. Bij elke (her)verbinding stuurt de server eerst een **momentopname**: de actuele stand van elke soort. Een tabblad dat later bijkomt, krijgt van de master de laatst ontvangen stand. Bij het terugkeren naar een tabblad (`visibilitychange`) vraagt het de master om die stand. Ook de opgehaalde studenten (F3) staan als volledige lijst in elk bericht `portflow`; een tabblad vergelijkt die met wat het al bijwerkte, dus ook daar gaat niets verloren.
  - *Acceptatie:* gegeven een AI-advies dat klaar komt terwijl de verbinding even weg is (app bevroren door Ollama), wanneer de verbinding terugkomt, dan toont het tabblad het advies zonder herladen.
  - *Acceptatie:* een gebeurtenis die nooit aankomt, leidt hooguit tot vertraging tot het volgende seintje of het herverbinden, nooit tot een blijvend verkeerd scherm.
- [ ] **F7** – **Automatisch verversen, elk uur, standaard aan.** Wijzigt [spec 005](../005-gegevens-ophalen/spec.md) F5. Zolang de app draait, start de server elk uur een gewone ronde (met de vingerafdruk van [spec 047](../047-sneller-verversen/spec.md)) voor de studenten die passen bij de **bewaarde filters van Overzicht** (`filters_overview`, [spec 023](../023-filters-onthouden/spec.md); zonder zoekterm), plus de lijsten die elke ronde volledig worden opgehaald ([spec 041](../041-verversen-contextueel/spec.md)). Voorwaarden:
  - alleen met een geldig token; opent nooit een inlogvenster, ook niet voor het verversen van het token; bij `401` stopt de ronde stil en wacht hij op de gebruiker;
  - start niet als er al een ronde loopt; het uur telt vanaf de laatste ronde (handmatig of automatisch), zodat er niet vlak na een klik op Verversen nog een ronde komt;
  - niet bij het starten van de app (spec 005 F5 blijft daarvoor gelden);
  - de knop toont na afloop hetzelfde als na een handmatige ronde ("Bijgewerkt om … · N nieuw"); open tabbladen werken bij via F2.
  - *Acceptatie:* filters op Overzicht "Mijn coachstudenten", token geldig, laatste ronde 60 min geleden → er start een ronde voor precies die studenten, zonder venster.
  - *Acceptatie:* token verlopen → geen ronde en geen venster; de status toont wat hij nu ook toont.

### Buiten scope

- WebSockets: niet nodig, verkeer van browser naar server gaat al via gewone POST-verzoeken.
- Meerdere gebruikers of verbinding via het netwerk: de app draait alleen op `127.0.0.1`.

## Data

- **Bron:** geen nieuwe Portflow-endpoints. Gebeurtenissen komen uit de bestaande achtergrondtaken (`fetcher`, `portflow_connection`, `ai_advice`, `embeddings`, export).
- **Privacy:** gebeurtenissen bevatten alleen interne id's, geen namen; ze verlaten de laptop niet.

## Technische eisen

- SSE met een gewone Flask-streamingresponse (`text/event-stream`); **geen nieuwe dependency**.
- Een kleine gebeurtenissenbus in één module (thread-safe, één queue per verbinding); achtergrondtaken roepen `publish(kind, data)` aan.
- **Eén master-tabblad, de rest volgt** (keuze gebruiker 2026-12-07). Via `BroadcastChannel` (een gewone browser-API, **geen service worker**; tabbladen van dezelfde origin kunnen ermee berichten uitwisselen):
  - elk tabblad kiest bij het laden een willekeurig id (alleen in de browser, de server kent het niet);
  - de master opent de `EventSource` en stuurt elke gebeurtenis door op het kanaal; daarnaast elke 2 s een hartslag;
  - hoort een volger 6 s geen hartslag (master gesloten, bevroren of door de browser gepauzeerd), dan wacht hij een willekeurige 0–1 s en meldt zich als master, tenzij intussen een ander dat deed;
  - zien twee masters elkaar, dan blijft het zichtbare tabblad master; zijn beide zichtbaar of beide verborgen, dan het tabblad met het laagste id. De ander sluit zijn `EventSource` en wordt volger;
  - een sluitend tabblad meldt `bye` (`pagehide`), zodat een volger meteen overneemt.
  - Achtergrondtabbladen krijgen van de browser vertraagde timers, dus de hartslag van een verborgen master kan wegvallen en een zichtbaar tabblad neemt over. Even twee masters is onschadelijk: elke gebeurtenis bevat de volledige stand (F6), dus dubbel ontvangen geeft hetzelfde scherm.
  - Is `BroadcastChannel` er niet, dan opent elk tabblad zijn eigen `EventSource` (de 6-verbindingengrens geldt dan).
- Een SSE-verbinding houdt een thread van de Werkzeug-server bezet; met één verbinding per browser is dat geen probleem. Heartbeat (`: ping`) elke 15–30 s zodat een dode verbinding opvalt.
- Beslissing vastleggen in `docs/architectuur.md` › Beslissingen.

## Open vragen

- [x] **1. Automatisch verversen.** Gaat in tegen de beslissing van 2026-11-09 (spec 005 F5: *"Ophalen duurt even; de app moet direct openen, en de gebruiker bepaalt zelf wanneer er Portflow-verkeer is."*). Antwoord 2026-12-07: elk uur, standaard aan, met de voorwaarden van F7 en rekening houdend met de gekozen filters; met spec 047 is een ronde goedkoop genoeg.
- [x] **4. Welke filters?** Die van Overzicht (antwoord 2026-12-07).
- [x] **5. Uit te zetten?** Nee, geen instelling (antwoord 2026-12-07).
- [x] **6. Gegevens in de gebeurtenis.** De gebruiker wil gegevens sturen, geen seintjes. Uitgewerkt in F3: alle statussen met gegevens; alleen de inhoud van de pagina na het ophalen van een student haalt het tabblad zelf op, omdat die afhangt van pagina en filters van dat tabblad. Akkoord (antwoord 2026-12-07).
- [x] **2. Tabblad-id's.** Niet nodig: de server stuurt elke gebeurtenis naar alle luisteraars (antwoord 2026-12-07).
- [x] **3. In stappen?** Nee, alle pollers in één keer (antwoord 2026-12-07).

## Logboek

- 2026-12-07 – spec aangemaakt (idee), met inventarisatie van de huidige polling
- 2026-12-07 – antwoorden verwerkt: geen tabblad-id's, alles in één keer; F6 (gemiste meldingen, i.v.m. Ollama dat de app laat haperen) toegevoegd; F7 voorstel elk uur, wacht op beslissing
- 2026-12-07 – F7 uitgewerkt (elk uur, standaard aan, bewaarde filters); master/volger-tabbladen met BroadcastChannel en hartslag; open vragen 4–5
- 2026-12-07 – vragen 4–5 beantwoord; F3 en F6 herschreven: statusgebeurtenissen bevatten de gegevens zelf, momentopname bij (her)verbinden; vraag 6
- 2026-12-07 – vraag 6 beantwoord; status uitgewerkt, daarna gebouwd. Server: `dashboard/events.py` (`/events`; een `Bus` die elke stream wekt na elke POST; tijdens een achtergrondtaak kijkt de stream elke seconde, anders elke 15 s met een hartslag; elk bericht is de hele stand van zijn soort, de eerste berichten zijn de momentopname), `portflow_routes.live_status`, `export_routes.panel_html`, `Jobs.ids`; uurlijkse ronde: `Fetcher.hourly_due`, `overview.auto_refresh_students` en `hourly_refresh` in de bestaande timer van 30 s (`__init__.py`). app.js: `live` (leidend tabblad, `BroadcastChannel`, hartslag) en de zes pollers vervangen door `live.on(...)`: bovenbalk, Bijwerken, AI-overzicht, modeldownload, embeddings, export. `/portflow/status` en `/versie` blijven bestaan (snelle blik, tests, app.py). 16 tests in `tests/test_events.py`; de volledige suite geeft alleen de 18 fouten van `test_student_export.TestZip` die er zonder deze wijziging ook zijn (bestandsslot op Windows). In Chrome (Playwright, lege testdatabase) gecontroleerd: 8 tabbladen, één `/events`-verbinding, pagina's laden in 50–200 ms, alle tabbladen krijgen de start en fout van een modeldownload, en na het sluiten van het leidende tabblad neemt een ander het binnen 2,5 s over. Nog niet gecontroleerd: F4 (herstarten van de app, slaapstand), F7 met echte Portflow-gegevens, de pagina Bijwerken tijdens een echte update, export en AI-overzicht in de browser
