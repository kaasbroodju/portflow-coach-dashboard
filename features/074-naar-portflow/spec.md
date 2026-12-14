# 074 – Naar Portflow: controleren, als concept versturen en de evaluatie openen

**Status:** idee <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-14

## Doel

Als **coach** of **gildemeester** wil ik met één knop **Naar Portflow** mijn beoordeling nog even nalopen, als concept in Portflow zetten en de evaluatie in Portflow open krijgen. Daar kies ik alleen nog mijn rol en klik ik op **Evaluatie indienen**.

Nu zet [spec 073](../073-concept-naar-portflow/spec.md) de beoordeling als concept in Portflow. Daarna moet ik de evaluatie in Portflow zelf zoeken: een link vanuit het dashboard kan alleen Portflow in Canvas openen, op mijn eigen portfolio (spec 073, F9). Ook zie ik pas in Portflow of ik een niveau of toelichting ben vergeten.

Deze functie lost beide op:
- **Een controle met samenvatting** vóór het versturen.
- **Een inlogbrowser die open blijft.** Het dashboard sluit de inlogbrowser niet meer na het inloggen, maar houdt hem verborgen. Bij **Naar Portflow** komt dat venster naar voren en opent het de evaluatie. Dat dit werkt, is op 2026-12-14 twee keer getest met Chrome ([API §4.16](../../docs/portflow-API-reverse-engineer.md#416-schrijvende-aanroepen-voor-een-beoordeling-gevonden-en-getest-2026-12-14)). Een open evaluatie opende in evaluatiemodus, met de knop Evaluatie indienen.

Bijvangst: zolang de inlogbrowser openblijft, blijft ook de Canvas-sessie bestaan. Dan hoeft de gebruiker bij het verversen niet steeds opnieuw een account te kiezen bij SURFconext ([spec 003](../003-portflow-verbinden/spec.md), bevinding 2026-11-09).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Alleen bij een open verzoek **aan de gebruiker**, net als het invullen ([spec 055](../055-evaluatie-invullen/spec.md), F11) en het versturen (spec 073, F1).

## Betrokken begrippen

- Evaluatieverzoek, beoordeling: [begrippen.md](../../docs/begrippen.md)
- Vaardigheden OC … RE (in deze volgorde) en niveaus `0` … `4`: [vaardigheden-openict.md](../../docs/vaardigheden-openict.md), [voortgangsregels.md](../../docs/voortgangsregels.md)
- Het door de student gevraagde niveau per vaardigheid ("student vraagt 2"): spec 055
- Inlogbrowser en profiel: [spec 003](../003-portflow-verbinden/spec.md), [spec 045](../045-browserkeuze/spec.md)

## Functionele eisen

### Knop en controle

- [ ] **F1 – Knop "Naar Portflow".** Onderaan de zijbalk van de evaluatie (spec 073, F1) staat een **extra** knop **Naar Portflow**, naast **Naar Portflow als concept**. De knop staat er alleen als het verzoek open is en aan de gebruiker gericht is. Zonder geldige Portflow-verbinding kun je er niet op klikken, en er staat bij waarom.
  - *Acceptatie:* een open verzoek aan mij toont beide knoppen; een verzoek aan een collega of een beoordeeld verzoek toont ze niet.
- [ ] **F2 – Samenvatting vóór het versturen.** Een klik op **Naar Portflow** verstuurt nog niets. Eerst opent een samenvatting met een regel per vaardigheid van het verzoek, in de vaste volgorde (OC … RE):

  | Vaardigheid | Student vraagt | Jouw niveau | Toelichting | In Portflow nu |
  |---|---|---|---|---|

  - **Student vraagt:** het niveau uit het verzoek (spec 055).
  - **Jouw niveau:** het niveau uit het concept, of "niet ingevuld".
  - **Toelichting:** "ingevuld" of "leeg".
  - **In Portflow nu:** wat er al in de beoordeling in Portflow staat (niveau, en of er tekst is), of "leeg".

  Boven de vaardigheden staat een regel voor de **algemene toelichting** (spec 073, F0).
  - *Acceptatie:* verzoek met KPM (vraagt 2) en JKO (vraagt 1), concept KPM niveau 2 met tekst en JKO zonder niveau → de samenvatting toont twee regels, eerst JKO en dan KPM, met deze gegevens.
- [ ] **F3 – Waarschuwen bij ontbrekende onderdelen.** Ontbreekt bij een vaardigheid het **niveau** of de **toelichting**, dan staat bij die regel een waarschuwing, bijvoorbeeld "Geen niveau gekozen" of "Geen toelichting". Bovenaan staat een korte samenvatting, bijvoorbeeld "Bij 1 vaardigheid ontbreekt een niveau." Versturen mag toch: de waarschuwing is een controle, geen verbod. Is alles ingevuld, dan staat er "Alles is ingevuld."
  - *Acceptatie:* concept met JKO zonder niveau → waarschuwing bij JKO, en **Versturen en openen** blijft aanklikbaar.
- [ ] **F4 – Overschrijven in dezelfde stap.** Staat er in Portflow al iets bij een veld, dan vraagt de samenvatting per veld of dat overschreven mag worden, zoals in spec 073, F6. Standaard is dat niet aangevinkt. Er komt dus geen tweede vraagvenster.
  - *Acceptatie:* in Portflow staat al tekst bij OC → bij OC staat een niet-aangevinkt vakje "Overschrijven"; laat je het uit, dan blijft OC in Portflow ongewijzigd.
- [ ] **F5 – Versturen en openen.** Onder de samenvatting staan **Versturen en openen** en **Terug**.
  - **Terug** sluit de samenvatting zonder iets te versturen.
  - **Versturen en openen** zet de beoordeling als concept in Portflow (spec 073, F2–F4, F7 en F8). Lukt dat, dan opent het dashboard de evaluatie in Portflow (F7).
  - Lukt het versturen niet, dan opent er niets en staat er een melding (spec 073, F8).
  - *Acceptatie:* na Versturen en openen staat de beoordeling als concept in Portflow, staat "Verstuurd naar Portflow op: …" onder het concept, en komt het Portflow-venster naar voren met de evaluatie.
- [ ] **F6 – Nooit indienen.** Ook deze knop dient nooit in (spec 073, F5).
  - *Acceptatie:* na Naar Portflow is de status van het verzoek in Portflow "in uitvoering", niet "ingediend".

### De inlogbrowser blijft open

- [ ] **F7 – De evaluatie openen in de inlogbrowser.** Het dashboard haalt het venster van de inlogbrowser naar voren ([spec 003](../003-portflow-verbinden/spec.md), F18). Daarin opent het Portflow in Canvas, als dat nog niet open is, en schakelt het binnen Portflow door naar de evaluatie. Portflow staat daarna in evaluatiemodus, met **Evaluatie indienen**. Het tabblad met het dashboard blijft op de evaluatiepagina staan.
  - *Acceptatie:* na Versturen en openen staat het Portflow-venster vóór de andere vensters, met "Je evalueert het portfolio van …" en het evaluatievenster van dit verzoek.
- [ ] **F8 – Inlogbrowser blijft verborgen open.** Na het inloggen of verversen (spec 003, F1, F6 en F7) sluit het dashboard de inlogbrowser niet meer. Het venster gaat naar de achtergrond (geminimaliseerd). Bij het naar voren halen (F7) mag het venster zichtbaar blijven; de gebruiker kan het zelf minimaliseren.
  - *Acceptatie:* na Verbinden met Portflow verdwijnt het venster uit beeld, maar staat het nog in het Dock of de taakbalk.
- [ ] **F9 – Verversen in het open venster.** Is de inlogbrowser open, dan ververst het dashboard het token daarin: het laadt Portflow in Canvas opnieuw en vangt het nieuwe token op. Er opent geen tweede venster. Moet de gebruiker toch inloggen, dan komt het venster naar voren (spec 003, F18), en daarna gaat het weer naar de achtergrond.
  - *Acceptatie:* bij een open inlogbrowser wordt het token ververst zonder dat er een venster in beeld komt, zolang de Canvas-sessie geldig is.
- [ ] **F10 – Venster gesloten.** Sluit de gebruiker het venster zelf, of is het dashboard opnieuw gestart, dan start de volgende actie (verversen, Verbinden, Naar Portflow) de inlogbrowser opnieuw, zoals nu. Is dan opnieuw inloggen nodig, dan komt het venster naar voren.
  - *Acceptatie:* venster dichtklikken en daarna Naar Portflow → de inlogbrowser start opnieuw en opent de evaluatie (na inloggen als dat nodig is).
- [ ] **F11 – Terugvallen.** Lukt het openen van de evaluatie niet (Portflow laadt niet binnen de time-out, of de route van Portflow is veranderd), dan meldt het dashboard dat in gewone taal en toont het de link **Openen in Portflow (via Canvas)** (spec 073, F9). Het concept is dan wel al verstuurd.
  - *Acceptatie:* als het doorschakelen faalt, staat er "Staat als concept in Portflow, maar de evaluatie kon niet worden geopend." met de link naar Canvas.

### Buiten scope

- Indienen in Portflow en een rol kiezen: dat blijft bij de gebruiker.
- De gewone browser van de gebruiker besturen: dat kan niet met het eigen profiel (zie Technische eisen).
- Andere controles dan ontbrekend niveau of ontbrekende toelichting (zie Open vragen).

## Schermen

Schets (nog geen ontwerp in `design/`):

```
┌ Naar Portflow ───────────────────────────────────────────────┐
│ ⚠ Bij 1 vaardigheid ontbreekt een niveau.                    │
│                                                               │
│ Algemene toelichting   ingevuld        Portflow: leeg        │
│                                                               │
│ Vaardigheid   Student vraagt  Jouw niveau     Toelichting  In Portflow nu │
│ JKO           1               ⚠ niet ingevuld ingevuld     leeg           │
│ KPM           2               2               ⚠ leeg       niveau 1, tekst │
│                                                [ ] Overschrijven          │
│                                                               │
│ Je dient zelf in, in Portflow.                                │
│ [Versturen en openen]  [Terug]                                │
└───────────────────────────────────────────────────────────────┘
```

Gedrag:
- **Laden:** de samenvatting leest eerst de beoordeling in Portflow (voor "In Portflow nu"), met "Bezig met ophalen uit Portflow…".
- **Fout bij het lezen:** dezelfde meldingen als spec 073, F8; de samenvatting toont dan "In Portflow nu" niet en versturen kan niet.
- **Na het versturen:** de melding van spec 073, F5, plus "Portflow is geopend in het {browser}-venster."

## Data

- **Bron:** Portflow API: `start-review` en `PUT …/reviews/{id}` (spec 073, [API §4.16](../../docs/portflow-API-reverse-engineer.md#416-schrijvende-aanroepen-voor-een-beoordeling-gevonden-en-getest-2026-12-14)). De webapp-route van de beoordeling: `/portfolio/progress-review/start-review/{invitation_id}/portfolio/{portfolio_id}`.
- **Benodigde velden:** het concept (niveaus, toelichtingen, algemene toelichting), het gevraagde niveau per vaardigheid, `invitation_id` en `portfolio_id` van het verzoek.
- **Verversen:** de beoordeling in Portflow wordt gelezen bij het openen van de samenvatting.
- **Privacy:** niets nieuws. Het venster van de inlogbrowser toont Portflow zoals Portflow dat aan de gebruiker toont.

## Technische eisen

- **Eén inlogbrowser tegelijk.** Een profiel kan maar door één browser tegelijk gebruikt worden. Het verversen (F9) en het openen (F7) gebruiken daarom dezelfde open browser. Eén vaste achtergronddraad beheert die browser, want Playwright-objecten horen bij de draad die ze maakte; andere delen van de app geven die draad opdrachten.
- **Doorschakelen binnen Portflow:** in het Portflow-kader van Canvas `history.pushState` naar de route, gevolgd door een `popstate`-event, zoals getest (API §4.16). Een nieuwe pagina laden werkt niet: dan is de sessie weg.
- **Je gewone browser kan niet:** Chrome weigert sinds versie 136 besturing op het standaardprofiel, en een browser die al draait neemt geen nieuwe startopties over. Daarom gaat het via de inlogbrowser met een eigen profiel.
- Het token komt niet in de browser van het dashboard, in templates of in logs ([architectuur.md](../../docs/architectuur.md)).
- Een nieuwe route voor de samenvatting (lezen) en een voor versturen en openen; de logica van spec 073 (`portflow_send`) wordt hergebruikt.
- Na de bouw `docs/architectuur.md` bijwerken: de inlogbrowser blijft open.

## Open vragen

- [ ] Blijft **Naar Portflow als concept** (spec 073) bestaan naast **Naar Portflow**, of vervangt de nieuwe knop hem? *(Voorstel: beide houden, de nieuwe knop als hoofdknop.)*
- [ ] Moet **Openen in Portflow (via Canvas)** (spec 073, F9) voortaan ook de evaluatie openen in de inlogbrowser, zonder te versturen? *(Voorstel: ja, met Canvas als terugval.)*
- [ ] **Firefox:** het openhouden en terughalen is alleen getest met Chrome. Nu meteen ook Edge en Firefox, of eerst Chrome en Edge, met voor Firefox het gedrag van nu (link naar Canvas)?
- [ ] Een tweede browsericoon in het Dock of de taakbalk, en zo'n 300 à 500 MB geheugen zolang het dashboard draait: is dat goed? Moet er een instelling komen om het openhouden uit te zetten?
- [ ] Moet de samenvatting ook waarschuwen als de **algemene toelichting** leeg is?
- [ ] Toont de samenvatting bij de toelichting alleen "ingevuld/leeg", of ook de eerste woorden van de tekst?
- [ ] Ook waarschuwen als jouw niveau afwijkt van het gevraagde niveau? (Niet gevraagd; staat hier alleen ter overweging.)
- [ ] Moet het venster na het indienen in Portflow vanzelf weer naar de achtergrond, of laat je het zelf staan?

## Logboek

- 2026-12-14 – spec aangemaakt op verzoek van de gebruiker, na twee geslaagde proeven met een verborgen Chrome-inlogbrowser (een al ingediende en een open evaluatie)
