# 074 – Naar Portflow: controleren en dan als concept versturen, bewerken of indienen

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-14

## Doel

Als **coach** of **gildemeester** wil ik mijn beoordeling nalopen voordat ik hem naar Portflow stuur. Daarna kies ik wat er gebeurt: alleen als concept versturen, versturen en verder bewerken in Portflow, of meteen definitief indienen.

Nu zet [spec 073](../073-concept-naar-portflow/spec.md) de beoordeling als concept in Portflow, maar daarna moet ik de evaluatie in Portflow zelf zoeken. Een link vanuit het dashboard kan alleen Portflow in Canvas openen, en dan op mijn eigen portfolio (spec 073, F9). Ook zie ik pas in Portflow of ik een niveau of toelichting ben vergeten.

Deze functie lost beide op:
- **Controle met samenvatting:** vóór elke actie zie je per vaardigheid wat je invult, en bevestig je dat je het zeker weet.
- **Inlogbrowser die open blijft:** het dashboard sluit de inlogbrowser niet meer na het inloggen, maar houdt hem verborgen. Bij **Bewerken in Portflow** of **Open in Portflow** komt dat venster naar voren en opent het de evaluatie.

Dat dit werkt, is op 2026-12-14 twee keer getest met Chrome ([API §4.16](../../docs/portflow-API-reverse-engineer.md#416-schrijvende-aanroepen-voor-een-beoordeling-gevonden-en-getest-2026-12-14)). Een open evaluatie opende in evaluatiemodus, met de knop Evaluatie indienen.

Bijvangst: zolang de inlogbrowser open blijft, blijft ook de Canvas-sessie bestaan. Dan hoef je bij het verversen niet steeds opnieuw een account te kiezen bij SURFconext ([spec 003](../003-portflow-verbinden/spec.md), bevinding 2026-11-09).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- De knoppen zijn er alleen bij een open verzoek **aan de gebruiker**, net als het invullen ([spec 055](../055-evaluatie-invullen/spec.md), F11) en het versturen (spec 073, F1).

## Betrokken begrippen

- Evaluatieverzoek, beoordeling: [begrippen.md](../../docs/begrippen.md)
- Vaardigheden OC … RE (in deze volgorde) en niveaus `0` … `4`: [vaardigheden-openict.md](../../docs/vaardigheden-openict.md), [voortgangsregels.md](../../docs/voortgangsregels.md)
- Het niveau dat de student per vaardigheid vraagt ("student vraagt 2"): spec 055
- Inlogbrowser, profiel en Instellingen › Browsers: [spec 003](../003-portflow-verbinden/spec.md), [spec 045](../045-browserkeuze/spec.md)

## Functionele eisen

### Knoppen en controle

*Herzien op 2026-12-14 na het testen: drie acties in plaats van "Naar Portflow" en "Naar Portflow als concept", en een knop in plaats van de link.*

- [x] **F1 – Drie acties en een knop om te openen.** Onderaan de zijbalk van de evaluatie (spec 073, F1) staan:

  | Knop | Na bevestiging |
  |---|---|
  | **Verstuur naar Portflow als concept** | Niveaus en toelichtingen gaan naar Portflow. De evaluatie wordt niet ingediend; Portflow opent niet. |
  | **Bewerken in Portflow** | Niveaus en toelichtingen gaan naar Portflow, en de evaluatie opent in Portflow (F8). |
  | **Indienen in Portflow (definitief)** | Niveaus en toelichtingen gaan naar Portflow, en de evaluatie wordt ingediend (F6). Portflow opent niet. |
  | **Open in Portflow** | Opent de evaluatie in Portflow, zonder iets te versturen en zonder samenvatting (F7). |

  - Bij elk van de drie acties staat een **i**-icoon. Bij aanwijzen, focussen of aantikken toont het de uitleg uit de tabel hierboven.
  - De vier knoppen zijn even breed; de i-iconen staan in een kolom ernaast.
  - **Bewerken in Portflow** is de hoofdknop. **Indienen in Portflow (definitief)** heeft een rand en tekst in de waarschuwingskleur, zonder gevulde achtergrond. De andere twee zijn gewone knoppen. Alleen **Definitief indienen** in de samenvatting is gevuld in de waarschuwingskleur.
  - Na het indienen staan de drie acties uit; **Open in Portflow** blijft werken.
  - Deze knoppen vervangen **Naar Portflow** en **Naar Portflow als concept** (spec 073, F1). Er is geen knop meer die verstuurt zonder samenvatting.
  - De knoppen staan er alleen als het verzoek open is en aan de gebruiker gericht is.
  - Zonder geldige Portflow-verbinding kun je op geen van de vier klikken, en er staat bij waarom.
  - *Acceptatie:*
    - Een open verzoek aan mij toont de vier knoppen, elk van de drie acties met een i-icoon.
    - Aanwijzen van het i-icoon bij Indienen toont "Niveaus en toelichtingen gaan naar Portflow, en de evaluatie wordt ingediend. Portflow opent niet."
    - Een verzoek aan een collega of een beoordeeld verzoek toont de knoppen niet.
- [x] **F2 – Samenvatting vóór elke actie.** Een klik op een van de drie acties verstuurt nog niets. Eerst opent een samenvatting, met de naam van de actie als titel. Daarin staat een regel per vaardigheid van het verzoek, in de vaste volgorde (OC … RE):

  | Vaardigheid | Student vraagt | Jouw niveau | Toelichting | In Portflow nu |
  |---|---|---|---|---|

  - **Student vraagt:** het niveau uit het verzoek (spec 055).
  - **Jouw niveau:** het niveau uit het concept, of "niet ingevuld".
  - **Toelichting:** een icoon, geen tekst.
    - Is er een toelichting, dan een spraakwolkje met regels erin.
    - Is er geen toelichting, dan een icoon dat "leeg" betekent.
    - Elk icoon heeft een tekst voor schermlezers en een tooltip: "Toelichting ingevuld" of "Geen toelichting".
  - **In Portflow nu:** wat er al in de beoordeling in Portflow staat. Dat is het niveau, plus hetzelfde icoon voor de tekst, of "leeg".

  Boven de vaardigheden staat een regel voor de **algemene toelichting** (spec 073, F0), met hetzelfde icoon.
  - *Acceptatie:* een verzoek met KPM (vraagt 2) en JKO (vraagt 1). Het concept heeft KPM niveau 2 met tekst, en JKO zonder niveau en zonder tekst. De samenvatting toont eerst JKO en dan KPM. Bij JKO staat "niet ingevuld" met het lege icoon, bij KPM "2" met het spraakwolkje.
- [x] **F3 – Waarschuwen bij ontbrekende onderdelen.** Ontbreekt bij een vaardigheid het **niveau** of de **toelichting**, dan staat bij die regel een waarschuwing, bijvoorbeeld "Geen niveau gekozen" of "Geen toelichting". Bovenaan staat een korte telling, bijvoorbeeld "Bij 1 vaardigheid ontbreekt een niveau."
  - Versturen en indienen mogen toch, ook zonder niveau: de waarschuwing is een controle, geen verbod.
  - Is alles ingevuld, dan staat er "Alles is ingevuld."
  - Er komt **geen** waarschuwing bij:
    - een lege algemene toelichting;
    - een niveau dat afwijkt van het gevraagde niveau.
  - *Acceptatie:* een concept met JKO zonder niveau toont een waarschuwing bij JKO, en de bevestigknop blijft aanklikbaar. Een concept met alle niveaus en toelichtingen maar zonder algemene toelichting toont "Alles is ingevuld."
- [x] **F4 – Overschrijven in dezelfde stap.** Staat er in Portflow al iets bij een veld, dan staat in de samenvatting bij dat veld een vakje **Overschrijven**, zoals in spec 073, F6. Het vakje is standaard niet aangevinkt. Er komt geen tweede vraagvenster.
  - *Acceptatie:* in Portflow staat al tekst bij OC. Bij OC staat dan een niet-aangevinkt vakje "Overschrijven". Laat je het uit, dan blijft OC in Portflow ongewijzigd.
- [ ] **F5 – Bevestigen.** Onder de samenvatting staan een bevestigknop en **Terug**.
  - De vraag "Weet je het zeker?" staat erboven, met wat er gaat gebeuren (de uitleg uit F1).
  - De bevestigknop heet naar de actie: **Versturen als concept**, **Versturen en bewerken** of **Definitief indienen**.
  - **Terug** sluit de samenvatting zonder iets te versturen.
  - Na bevestigen gaat de beoordeling als concept naar Portflow (spec 073, F2–F4, F7 en F8), daarna:
    - **concept:** de melding "Staat als concept in Portflow." Portflow opent niet.
    - **bewerken:** het dashboard opent de evaluatie in Portflow (F8). Staat het openhouden uit (F12), dan toont het de knop **Open in Portflow (via Canvas)** (spec 073, F9).
    - **indienen:** het dashboard dient in (F6).
  - Lukt het versturen niet, dan gebeurt er verder niets en staat er een melding (spec 073, F8).
  - *Acceptatie:*
    - Na Versturen als concept staat de beoordeling als concept in Portflow, staat onder het concept "Verstuurd naar Portflow op: …", en opent Portflow niet.
    - Na Versturen en bewerken komt daarnaast het Portflow-venster naar voren met de evaluatie.
    - Terug verstuurt niets.
- [ ] **F6 – Indienen (definitief).** Bij **Indienen in Portflow (definitief)** dient het dashboard de beoordeling na het versturen in Portflow in. Het doet dat alleen na **Definitief indienen** in de samenvatting.
  - In de samenvatting staat bij deze actie duidelijk dat indienen niet ongedaan kan worden: "Na indienen kun je de beoordeling niet meer aanpassen, en ziet de student hem."
  - **Rol.** Portflow vraagt bij indienen een rol. Is de student een coachstudent van de gebruiker ([gegevensmodel.md](../../docs/gegevensmodel.md), "Mijn coachstudenten"), dan is de rol **coach**; anders **beoordelaar**. De samenvatting toont de rol: "Je dient in als coach." Er is geen keuze.
  - Na het indienen staat onder het concept "Ingediend in Portflow op: …", in plaats van "Verstuurd naar Portflow op: …" (spec 073, F7).
  - Lukt het, dan staat er "Ingediend in Portflow." Het dashboard haalt de gegevens van de student opnieuw op, zodat het verzoek als beoordeeld verschijnt.
  - Lukt indienen niet (bijvoorbeeld omdat Portflow een onderdeel verplicht vindt), dan meldt het dashboard dat in gewone taal. Het concept staat dan wel al in Portflow; je kunt het afmaken met **Bewerken in Portflow**.
  - *Acceptatie:*
    - Na Definitief indienen is de status van het verzoek in Portflow "ingediend", en staat de beoordeling met de niveaus en toelichtingen uit het dashboard bij de student.
    - Bij een coachstudent staat in de samenvatting "Je dient in als coach." en is de beoordeling in Portflow als coach ingediend; bij een andere student als beoordelaar.
    - Indienen met een vaardigheid zonder niveau lukt, na de waarschuwing.
- [x] **F7 – Knop "Open in Portflow".** De link wordt een knop **Open in Portflow**. Hij opent de evaluatie in de inlogbrowser (F8), **zonder** samenvatting en zonder iets te versturen. Staat het openhouden uit (F12), of lukt het openen niet (F11), dan werkt hij zoals in spec 073, F9: Portflow via Canvas in een nieuw tabblad, met als tekst **Open in Portflow (via Canvas)**.
  - *Acceptatie:* met het openhouden aan opent een klik op Open in Portflow de evaluatie in het Portflow-venster, en verandert er niets in Portflow. Met het openhouden uit opent een nieuw tabblad met Portflow in Canvas.

### De inlogbrowser blijft open

Dit geldt voor alle drie de inlogbrowsers: Chrome, Edge en Firefox ([spec 045](../045-browserkeuze/spec.md)).

- [x] **F8 – De evaluatie openen in de inlogbrowser.** Het dashboard haalt het venster van de inlogbrowser naar voren ([spec 003](../003-portflow-verbinden/spec.md), F18). Daarin opent het Portflow in Canvas, als dat nog niet open is. Daarna schakelt het binnen Portflow door naar de evaluatie.
  - Portflow staat daarna in evaluatiemodus, met **Evaluatie indienen**.
  - Het tabblad met het dashboard blijft op de evaluatiepagina staan.
  - *Acceptatie:* na Versturen en bewerken staat het Portflow-venster vóór de andere vensters. Het toont "Je evalueert het portfolio van …" en het evaluatievenster van dit verzoek. Dit werkt met Chrome, Edge en Firefox.
- [x] **F9 – Inlogbrowser blijft verborgen open.** Na het inloggen of verversen (spec 003, F1, F6 en F7) sluit het dashboard de inlogbrowser niet meer. Het venster gaat naar de achtergrond (geminimaliseerd).
  - Na het **indienen** in Portflow gaat het venster vanzelf weer naar de achtergrond.
  - Na het naar voren halen zonder indienen blijft het venster staan; de gebruiker kan het zelf minimaliseren.
  - *Acceptatie:* na Verbinden met Portflow verdwijnt het venster uit beeld, maar het staat nog in het Dock of de taakbalk. Na Evaluatie indienen in dat venster gaat het weer naar de achtergrond.
- [x] **F10 – Verversen in het open venster.** Is de inlogbrowser open, dan ververst het dashboard het token daarin: het laadt Portflow in Canvas opnieuw en vangt het nieuwe token op. Er opent geen tweede venster. Moet de gebruiker toch inloggen, dan komt het venster naar voren (spec 003, F18), en daarna gaat het weer naar de achtergrond.
  - *Acceptatie:* bij een open inlogbrowser wordt het token ververst zonder dat er een venster in beeld komt, zolang de Canvas-sessie geldig is.
- [x] **F11 – Venster gesloten of openen mislukt.**
  - Sluit de gebruiker het venster zelf, of is het dashboard opnieuw gestart, dan start de volgende actie de inlogbrowser opnieuw, zoals nu. Dat geldt voor verversen, Verbinden, Bewerken in Portflow en Open in Portflow. Is dan opnieuw inloggen nodig, dan komt het venster naar voren.
  - Lukt het openen van de evaluatie niet, dan meldt het dashboard dat in gewone taal en toont het de knop **Open in Portflow (via Canvas)** (spec 073, F9). Dat gebeurt als Portflow niet binnen de time-out laadt, of als de route van Portflow is veranderd. Na Versturen en bewerken is het concept dan wel al verstuurd.
  - *Acceptatie:*
    - Venster dichtklikken en daarna Bewerken in Portflow: de inlogbrowser start opnieuw en opent de evaluatie, zo nodig na inloggen.
    - Als het doorschakelen faalt, staat er "Staat als concept in Portflow, maar de evaluatie kon niet worden geopend." met de knop naar Canvas.
- [x] **F12 – Instelling: openhouden.** In **Instellingen › Browsers** ([spec 045](../045-browserkeuze/spec.md), F11) staat een vinkje **"Inlogbrowser openhouden om evaluaties direct in Portflow te openen"**, standaard **aan**. Eronder staat de uitleg: "Er draait dan een extra {browser}-venster op de achtergrond (zichtbaar in het Dock/de taakbalk)."
  - **Uit** betekent het gedrag van nu: de inlogbrowser sluit na het inloggen en verversen (spec 003). Bewerken in Portflow verstuurt dan wel en toont daarna de knop via Canvas (F5). Open in Portflow gaat dan via Canvas (F7). Concept en indienen werken zonder inlogbrowser.
  - Uitzetten sluit een open inlogbrowser.
  - Aanzetten geldt vanaf de volgende inlogpoging of de volgende klik op Bewerken in Portflow of Open in Portflow.
  - *Acceptatie:*
    - Met het vinkje uit sluit na Verbinden het venster, zoals nu, en opent Open in Portflow een tabblad met Canvas.
    - Een open inlogbrowser sluit zodra je het vinkje uitzet.

### Buiten scope

- Een beoordeling weer intrekken of aanpassen na het indienen: dat kan in Portflow ook niet.
- De gewone browser van de gebruiker besturen: dat kan niet met het eigen profiel (zie Technische eisen).
- Andere controles dan een ontbrekend niveau of een ontbrekende toelichting bij een vaardigheid.

## Schermen

Schets (nog geen ontwerp in `design/`). 💬 staat voor het spraakwolkje met regels, ○ voor het lege icoon, ⓘ voor het i-icoon met uitleg.

Onderaan de zijbalk:

```
│ [Bewerken in Portflow] ⓘ                        │
│ [Verstuur naar Portflow als concept] ⓘ          │
│ [Indienen in Portflow (definitief)] ⓘ           │
│ [Open in Portflow]                              │
```

De samenvatting, hier bij Indienen:

```
┌ Indienen in Portflow (definitief) ─────────────────────────────────┐
│ ⚠ Bij 1 vaardigheid ontbreekt een toelichting.                     │
│                                                                     │
│ Algemene toelichting                 💬            Portflow: ○       │
│                                                                     │
│ Vaardigheid  Student vraagt  Jouw niveau  Toel.  In Portflow nu      │
│ JKO          1               1            💬     leeg                │
│ KPM          2               2            ⚠ ○    1 · 💬              │
│                                                  [ ] Overschrijven   │
│                                                                     │
│ Weet je het zeker? De niveaus en toelichtingen gaan naar Portflow,  │
│ en de evaluatie wordt ingediend. Na indienen kun je de beoordeling  │
│ niet meer aanpassen, en ziet de student hem.                        │
│ Je dient in als coach.                                              │
│ [Definitief indienen]  [Terug]                                      │
└─────────────────────────────────────────────────────────────────────┘
```

Gedrag:
- **Laden:** de samenvatting leest eerst de beoordeling in Portflow, voor de kolom "In Portflow nu". Daarbij staat "Bezig met ophalen uit Portflow…".
- **Fout bij het lezen:** dezelfde meldingen als spec 073, F8. Versturen kan dan niet.
- **Na bevestigen:** de melding van de actie (F5, F6). Bij bewerken: "Portflow is geopend in het {browser}-venster."
- **Icoonstijl:** in de stijl van de andere iconen ([design-system.md](../../docs/design-system.md)), als inline SVG zonder externe bron. Het i-icoon is te bereiken met het toetsenbord en heeft de uitleg ook als tekst voor schermlezers.

## Data

- **Bron:** de Portflow API, met `start-review` en `PUT …/reviews/{id}` (spec 073, [API §4.16](../../docs/portflow-API-reverse-engineer.md#416-schrijvende-aanroepen-voor-een-beoordeling-gevonden-en-getest-2026-12-14)).
  - De webapp-route van de beoordeling is `/portfolio/progress-review/start-review/{invitation_id}/portfolio/{portfolio_id}`.
  - Indienen (F6): `POST …/portfolios/{portfolio_id}/progress-review/reviews/{review_id}/submit`, met dezelfde inhoud als opslaan plus een `role` (API §4.16). Dit is de enige plek waar het dashboard indient.
  - De rolwaarden zijn `coach` en `assessor` (beoordelaar), zoals ze voorkomen in de ingediende beoordelingen van de gebruiker (API §4.16). Weigert Portflow de rol, dan meldt het dashboard dat (F6) en verstuurt het niets anders.
  - Het indienen in de inlogbrowser herkent het dashboard aan Portflows eigen aanroep van hetzelfde adres (F9).
- **Benodigde velden:**
  - het concept: niveaus, toelichtingen en de algemene toelichting;
  - het gevraagde niveau per vaardigheid;
  - de `invitation_id` en `portfolio_id` van het verzoek.
- **Verversen:** de beoordeling in Portflow wordt gelezen bij het openen van de samenvatting.
- **Privacy:** niets nieuws. Het venster van de inlogbrowser toont Portflow zoals Portflow dat aan de gebruiker toont.

## Technische eisen

- **Eén inlogbrowser tegelijk.** Een profiel kan maar door één browser tegelijk gebruikt worden. Verversen (F10) en openen (F8) gebruiken daarom dezelfde open browser.
  - Eén vaste achtergronddraad beheert die browser. Andere delen van de app geven die draad opdrachten.
  - Dat moet zo, omdat Playwright-objecten horen bij de draad die ze maakte.
- **Doorschakelen binnen Portflow:** in het Portflow-kader van Canvas `history.pushState` naar de route, gevolgd door een `popstate`-event, zoals getest (API §4.16). Een nieuwe pagina laden werkt niet: dan is de sessie weg.
- **Chrome en Edge:** via Playwright, zoals nu.
  - Minimaliseren en herstellen gaat met CDP `Browser.setWindowBounds` (getest).
  - Naar voren halen gaat met `window_front` (spec 003, F18; getest op macOS).
- **Firefox:** via WebDriver BiDi, zoals nu (`firefox_login.py`).
  - Het kader van Portflow en het script zijn ook via BiDi te bereiken, met `browsingContext.getTree` en `script.evaluate`.
  - Hoe het venster in Firefox geminimaliseerd en hersteld kan worden, wordt bij de bouw uitgezocht. Een mogelijkheid is BiDi `browser.setClientWindowState`, met het besturingssysteem als terugval.
  - Het submit-verzoek (F9) is te volgen met `network.beforeRequestSent`.
- **Je gewone browser kan niet:** Chrome weigert sinds versie 136 besturing op het standaardprofiel, en een browser die al draait neemt geen nieuwe startopties over. Daarom gaat het via de inlogbrowser met een eigen profiel.
- Het token komt niet in de browser van het dashboard, in templates of in logs ([architectuur.md](../../docs/architectuur.md)).
- Er is een route voor de samenvatting (lezen) en een voor versturen, met de actie (concept, bewerken of indienen) als keuze. De logica van spec 073 (`portflow_send`) wordt hergebruikt; indienen komt als nieuwe aanroep in `portflow_api`, alleen aangeroepen vanuit die route na bevestiging.
- Na de bouw worden `docs/architectuur.md` en de specs 003 en 045 bijgewerkt: de inlogbrowser blijft open, en er is een nieuwe instelling.

## Open vragen

- [x] Blijft **Naar Portflow als concept** bestaan? *Ja, naast Naar Portflow, dat de hoofdknop wordt (F1).*
- [x] Opent **Openen in Portflow** ook de evaluatie in de inlogbrowser? *Ja, met Canvas als terugval (F7).*
- [x] Firefox? *Ja, alle drie de inlogbrowsers (F8–F12).*
- [x] Een extra browservenster en geheugengebruik? *Geen probleem; er komt een instelling om het uit te zetten (F12).*
- [x] Waarschuwen bij een lege algemene toelichting? *Nee (F3).*
- [x] Hoe toon je de toelichting in de samenvatting? *Met een icoon: een spraakwolkje met inhoud als er een toelichting is, en een "leeg"-icoon als die er niet is (F2).*
- [x] Waarschuwen als je niveau afwijkt van het gevraagde? *Nee (F3).*
- [x] Venster na het indienen terug naar de achtergrond? *Ja (F9).*
- [x] **Rol bij indienen (F6).** *Een coachstudent van de gebruiker: coach. Anders: beoordelaar.*
- [x] **Indienen met iets ontbrekends (F3, F6).** *Mag, ook zonder niveau; alleen een waarschuwing.*
- [x] **i-icoon of kleine tekst (F1).** *i-icoon met uitleg.*
- [x] **Welke knop valt het meest op?** *Bewerken in Portflow als hoofdknop, Indienen in een waarschuwingskleur (F1).*
- [x] **Datum van indienen.** *Ja: "Ingediend in Portflow op: …" in plaats van de verstuurd-regel (F6).*
- [ ] **Experiment E1: de beoordeling openen in de eigen browser.** *(2026-12-15, op verzoek van de gebruiker.)* Kan het openen zonder de inlogbrowser? Het directe adres van de beoordeling ([API §4.16](../../docs/portflow-API-reverse-engineer.md)) werkt alleen in een browser met een eigen Portflow-sessie. Zo'n sessie ontstaat via "Open in nieuw tabblad" in Portflow of via inloggen op `/sso`. De link uit de meldingsmail van Portflow is niet na te maken: die is door Portflow ondertekend. Voor de test staat onderaan het knoppenblok een link "Test: open in je eigen browser", alleen zichtbaar voor de ontwikkelaar (de naam staat in `portflow_send.DIRECT_LINK_TESTER`). Nog uit te zoeken: hoe lang de sessie in de eigen browser geldig blijft (ook na het herstarten van de browser). Daarna kiezen we: F7 vervangen of de testlink weghalen.

## Logboek

- 2026-12-14 – spec aangemaakt op verzoek van de gebruiker, na twee geslaagde proeven met een verborgen Chrome-inlogbrowser (een al ingediende en een open evaluatie)
- 2026-12-14 – open vragen beantwoord door de gebruiker: beide knoppen blijven, Openen in Portflow opent de evaluatie, ook Firefox, een instelling voor het openhouden (standaard aan), iconen voor de toelichting, geen waarschuwing bij een lege algemene toelichting of een afwijkend niveau, en het venster gaat na het indienen naar de achtergrond. Status: uitgewerkt. Zelf ingevuld: met de instelling uit verstuurt Naar Portflow wel en toont daarna de link via Canvas (F5, F12)
- 2026-12-14 – gebouwd: `dashboard/login_window.py` (één draad die de open inlogbrowser bestuurt; Chrome en Edge via Playwright, Firefox via WebDriver BiDi), de verbinding verbindt en ververst daarin als de instelling aan staat (`portflow_connection.py`), de samenvatting in `portflow_send.summary`, de routes `…/naar-portflow/samenvatting` en `…/openen-in-portflow`, de knop, het venster met de samenvatting en de iconen op de evaluatiepagina, en het vinkje in Instellingen › Browsers. 27 nieuwe tests (met een nep-browser; de tests weigeren een echte browser te starten); alle 1253 slagen. Live getest met Chrome op de Mac van de gebruiker: Openen in Portflow opende de evaluatie in het verborgen venster (vanaf een koude start in 11 seconden, daarna direct), de samenvatting toonde de waarschuwingen en iconen, en Opnieuw verbinden haalde een nieuw token via het open venster. Firefox 161 en Chrome getest met een leeg profiel: verbergen, terughalen, een tabblad op de achtergrond en sluiten werken (Firefox heeft `browser.setClientWindowState`; de terugval via het besturingssysteem was niet nodig).
  Afwijkingen en aanvullingen:
  - De samenvatting leest de beoordeling via `start-review`. Bij een verzoek dat nog op "niet begonnen" staat, start alleen het openen van de samenvatting de beoordeling dus al (zoals spec 073, F2 bij versturen).
  - Verversen gebeurt in een tijdelijk tabblad op de achtergrond, zodat een evaluatie die je in het venster open hebt niet herlaadt. Chrome haalt het venster terug bij een gewoon nieuw tabblad; daarom opent het dashboard het tabblad via CDP `Target.createTarget` met `background`.
  - Bij een SIGTERM (installatie- of updatescript, uitloggen) sluit het dashboard eerst de inlogbrowser (`app.py`); anders bleef een Firefox achter met een geblokkeerd profiel.
  - Een Portflow-pagina die ouder is dan 7 uur wordt opnieuw geladen voordat de evaluatie opent, omdat het token in die pagina na 8 uur verloopt.
  Nog niet getest: F5 (versturen en openen met een echte beoordeling), F9 (venster naar de achtergrond na indienen), Edge, Firefox met Portflow, en Windows.
- 2026-12-14 – getest door de gebruiker: het venster kwam naar voren met de evaluatie, indienen in Portflow lukte, en daarna ging Chrome vanzelf naar de achtergrond (F9 afgevinkt). Daarna herzien op verzoek van de gebruiker: drie acties (concept, bewerken, definitief indienen), elk na een samenvatting met bevestiging, met een i-icoon met uitleg, en Open in Portflow als knop (F1, F5–F7). Het dashboard mag nu ook indienen, alleen via Definitief indienen. Status terug naar idee: vijf open vragen
- 2026-12-14 – open vragen beantwoord door de gebruiker: rol coach bij een coachstudent, anders beoordelaar; indienen mag ook zonder niveau; i-icoon; Bewerken als hoofdknop en Indienen in een waarschuwingskleur; "Ingediend in Portflow op: …". Status: uitgewerkt. Zelf ingevuld: de rol staat in de samenvatting zonder keuze, en de Portflow-waarde voor beoordelaar wordt bij de bouw nagekeken
- 2026-12-14 – herbouwd volgens de herziene spec: vier knoppen met i-icoon (F1, F7), samenvatting met "Weet je het zeker?" en een bevestigknop per actie (F5), indienen met rol coach of assessor en "Ingediend in Portflow op: …" (F6; nieuwe kolom `review_draft_extras.submitted_at`). Het oude vraagvak van spec 073 is weg: elke actie gaat via de samenvatting. Indienen zonder iets te versturen (alles al in Portflow, niets aangevinkt om te overschrijven) dient wel in. Weigert Portflow het indienen, dan blijft het concept staan met een melding. Nog niet live getest: F5 en F6 (indienen)
- 2026-12-14 – getest door de gebruiker in de productieomgeving: indienen gelukt ("Ingediend in Portflow op: 14 december 2026, 16:33"), Open in Portflow opende het Chrome-venster. Daarna op verzoek rustiger gemaakt: de knoppen even breed, en Indienen omlijnd in plaats van gevuld (F1). Fout hersteld: na het indienen zette Open in Portflow de drie acties weer aan
- 2026-12-15 – experiment E1 toegevoegd (zie Open vragen): een testlink naar het directe adres van de beoordeling, die opent in de eigen browser en alleen zichtbaar is voor de ontwikkelaar
- 2027-01-02 – aangepast door [spec 087](../087-ux-review/spec.md), R7 en R8 (Rust-versie): twee acties in plaats van drie, en de link Openen of Verder in Portflow (F1, F7); een waarschuwing als een niveau in Portflow blijft staan
- 2027-01-02 – een toelichting zonder niveau geeft geen waarschuwing meer (Rust-versie): dat is een gewone situatie ([spec 087](../087-ux-review/spec.md), R7; F3)
