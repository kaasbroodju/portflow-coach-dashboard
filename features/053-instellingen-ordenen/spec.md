# 053 – Instellingen ordenen: inklapbare secties

**Status:** idee <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-03

## Doel

Als **coach** of **gildemeester** wil ik dat Instellingen overzichtelijk is, zodat ik snel zie hoe alles staat en meteen bij de instelling kom die ik zoek.

Instellingen is nu één lange pagina van negen secties onder elkaar: zo'n 4400 pixels hoog, zes à zeven schermen. Alles is tegelijk zichtbaar, en AI-advies alleen al is bijna anderhalf scherm. Met inklapbare secties in vier groepen past de pagina met alles dicht ongeveer op anderhalf scherm. Onder de kop van elke dichte sectie staat in één regel hoe die sectie nu is ingesteld.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Geen vaardigheden of niveaus. Het gaat om de bestaande secties van Instellingen: Portflow-koppeling ([spec 003](../003-portflow-verbinden/spec.md)), Browsers ([spec 045](../045-browserkeuze/spec.md)), AI-advies ([spec 040](../040-ai-advies-niveau/spec.md), [042](../042-ai-logboek/spec.md), [050](../050-instellingen-ai-apart-laden/spec.md)), Kleuren in de tabellen ([spec 044](../044-kleurschema-niveaulabels/spec.md), [046](../046-ingediend-bij-collega/spec.md)), Semesterperiode, Versie ([spec 020](../020-installatie/spec.md)), Data ([spec 031](../031-gegevensbestand/spec.md)), Demodata en Alles verwijderen ([spec 014](../014-alles-verwijderen/spec.md)).

## Functionele eisen

- [ ] **F1 – Inklapbare secties.** Elke sectie van Instellingen heeft een kop waarop je klikt om de sectie open of dicht te klappen. De kop bevat een pictogram, de naam van de sectie en rechts een pijltje (› dicht, ⌄ open).
  - *Acceptatie:* klik op de kop van een dichte sectie → de sectie gaat open; nog een klik → ze gaat weer dicht.
- [ ] **F2 – Openen met alles dicht.** Instellingen opent altijd met alle secties dicht. De uitzonderingen staan in F8 en F9. Het dashboard onthoudt niet welke secties de vorige keer open stonden.
  - *Acceptatie:* een sectie openklappen, naar Overzicht gaan en terug naar Instellingen → alle secties zijn dicht.
- [ ] **F3 – Meerdere tegelijk open.** Een sectie openklappen klapt de andere niet dicht.
  - *Acceptatie:* open Browsers en daarna Semesterperiode → beide staan open.
- [ ] **F4 – Samenvatting in de dichte kop.** Onder de naam van een dichte sectie staat in één regel (grijs, `muted`) hoe die sectie nu is ingesteld. Bij een open sectie staat die regel er niet. Wat er staat:

  | Sectie | Samenvatting (zoals in het voorbeeld) |
  |---|---|
  | Portflow-koppeling | statusbolletje en toestand, met "geldig tot …" als de verbinding er is (bijv. "● Verbonden · geldig tot 4 dec 14:20") |
  | Browsers | "Inloggen met … · dashboard in …" |
  | Kleuren in de tabellen | naam van het gekozen kleurschema met de voorbeeldlabels van dat schema |
  | Semesterperiode | begin- en einddatum, met "nog niet opgeslagen" als dat zo is |
  | AI-advies | toestand van Ollama en het standaardmodel; zolang de status nog laadt ([spec 050](../050-instellingen-ai-apart-laden/spec.md)): "Ollama controleren…" |
  | Versie | het versienummer, en of er gecontroleerd wordt op nieuwe versies |
  | Data | "Database, browserprofielen, reservekopieën en logbestand" |
  | Demodata | "Niet geladen" of wat er geladen is |
  | Alles verwijderen | "Zet het dashboard terug in de begintoestand" |

  - *Acceptatie:* met alles dicht zie je bij elke sectie de regel uit de tabel, met de echte waarden; verander je een instelling en sla je die op, dan klopt de regel na het opslaan.
- [ ] **F5 – Groepen en volgorde.** De secties staan in vier groepen, elk met een kleine kop (`eyebrow`), in deze volgorde:
  1. **Verbinding:** Portflow-koppeling, Browsers
  2. **Weergave:** Kleuren in de tabellen, Semesterperiode
  3. **AI:** AI-advies
  4. **Onderhoud:** Versie, Data, Demodata, Alles verwijderen
  - *Acceptatie:* de pagina toont de groepen en secties in deze volgorde; Alles verwijderen staat onderaan.
- [ ] **F6 – Alles openklappen of dichtklappen.** Rechts boven de secties staan twee knoppen in de vorm van links: **Alles openklappen** en **Alles dichtklappen**. Er staat geen teller van het aantal open secties.
  - *Acceptatie:* Alles openklappen → alle negen secties open; Alles dichtklappen → alle negen dicht.
- [ ] **F7 – Onderdelen binnen een sectie.** Lange onderdelen binnen een sectie klappen op dezelfde manier in en uit, met een kleinere kop en een eigen pijltje. Als de sectie opengaat, zijn ze dicht:
  - AI-advies: **Modellen downloaden** en **De laptop ontlasten** (de status en het standaardmodel blijven altijd zichtbaar; het logboek "Wat de app deed" was al inklapbaar);
  - Kleuren in de tabellen: **Kleuren voor ingediend**;
  - Portflow-koppeling: **Lukt het niet? Token plakken** (was al inklapbaar).
  - *Acceptatie:* open AI-advies → status en standaardmodel zijn zichtbaar, Modellen downloaden en De laptop ontlasten zijn dicht en gaan open met een klik.
- [ ] **F8 – Actie nodig.** Als er in een sectie iets moet gebeuren, staat achter de naam het label **Actie nodig** en is de sectie al open wanneer Instellingen opent. De samenvatting zegt wat er aan de hand is. Dit geldt voor:
  - Portflow-koppeling, als de verbinding verlopen is of opnieuw inloggen nodig is (zie *Open vragen*);
  - Versie, als er een nieuwere versie beschikbaar is.
  - *Acceptatie:* verbinding verlopen → Portflow-koppeling staat open met "Actie nodig"; nieuwe versie beschikbaar → Versie staat open met "Actie nodig"; anders zijn beide dicht.
- [ ] **F9 – Terugkomen op de goede plek.** Kom je op Instellingen via een link naar een sectie of onderdeel, na opslaan, na een foutmelding of in een bevestigingsstap, dan staat die sectie (en het onderdeel erin) open, en de pagina springt erheen. Dat geldt voor:
  - opslaan in elke sectie (met "✓ Opgeslagen" zoals nu), ook bij Portflow-koppeling en Demodata, die nu terugkomen bovenaan de pagina;
  - links van elders: "semesterperiode aanpassen" (Evaluaties), "Kies een andere browser in Instellingen › Browsers" (spec 045, F10), het einde van bijwerken (`#versie`), het logboek (`#ai-logboek`), de laptopinstellingen (`#ai-laptop`), kleuren voor ingediend (`#kleuren-ingediend`);
  - de bevestigingsstappen van Verbinding verbreken, Demodata verwijderen en Alles verwijderen, en de foutmeldingen bij Semesterperiode en Alles verwijderen.
  - *Acceptatie:* sla de laptopinstellingen op → Instellingen met AI-advies open, De laptop ontlasten open, "✓ Opgeslagen" erbij en de pagina staat daar; klik "Verbinding verbreken" in het Portflow-paneel → Instellingen met Portflow-koppeling open en de bevestigingsvraag in beeld.
- [ ] **F10 – Met het toetsenbord.** Een kop is met Tab te bereiken en met Enter of spatie open en dicht te klappen, met een zichtbare focusrand.
  - *Acceptatie:* met Tab naar de kop van Browsers en Enter → Browsers gaat open.
- [ ] **F11 – Alles werkt zoals voorheen.** Binnen de secties verandert niets aan wat er staat en wat het doet. Het apart laden van AI-advies (spec 050) werkt ook als die sectie dicht is: de status laadt na de pagina, zodat de samenvatting klopt.
  - *Acceptatie:* de bestaande tests van Instellingen blijven groen; downloaden, de schuifregelaar, Kopiëren en de beta-keuze werken na het openklappen.

### Buiten scope

- Onthouden welke secties open stonden (F2).
- Maar één sectie tegelijk open (F3).
- Zoeken in Instellingen.
- Andere pagina's inklapbaar maken.
- De inhoud of teksten binnen de secties veranderen.

## Schermen

| Scherm | Bestand | Opmerking |
|---|---|---|
| Instellingen, inklapbaar | [`design/voorbeeld-inklapbaar.html`](design/voorbeeld-inklapbaar.html) | Klikbaar voorbeeld, gemaakt van de echte pagina met verzonnen gegevens. Open het in een browser. Rechtsonder kun je wisselen met "Zoals nu" en situaties uitproberen: Portflow verlopen, nieuwe versie, opslaan, link naar een sectie. |

Gedrag dat niet uit de afbeelding blijkt:

- Bij hover krijgt de kop een heel lichte achtergrond; bij een sectie met "Actie nodig" heeft de kaart de rand van Alles verwijderen (`#ebd5cb`).
- Bij een sprong naar een sectie (F9) licht de kaart kort op in mint.
- Een dichte sectie is één kaart (`card`) met alleen de kop; een open sectie heeft onder de kop een dunne lijn en daaronder de inhoud, ingesprongen tot onder de naam.

## Data

- **Bron:** geen Portflow. Alleen de instellingen die Instellingen nu al toont.
- **Privacy:** geen verandering.

## Technische eisen

- Elke sectie is een `<details class="card setting">` met een `<summary>`; open- en dichtklappen werkt zonder JavaScript.
- De server zet `open` op een sectie bij "Actie nodig" (F8), bij een bevestigingsstap of foutmelding en bij een parameter als `?laptop=ok` (F9).
- `app.js` opent bij het laden en bij `hashchange` de `<details>` rond het doel van de `#anker` (ook geneste, en ook in het later geladen fragment van AI-advies, spec 050) en springt er dan heen. Hetzelfde voor Alles openklappen en Alles dichtklappen.
- Redirects die nu zonder anker teruggaan (Portflow-instellingen opslaan, Verbinding verbreken, Demodata laden en verwijderen) krijgen het anker van hun sectie, net als de link "Verbinding verbreken" (`bevestig=verbinding-verbreken`).
- De samenvattingen (F4) komen uit dezelfde gegevens als de secties; de samenvatting van AI-advies uit het fragment van spec 050.
- Leg het onderdeel "inklapbare sectie" vast bij *Componenten* in [`docs/design-system.md`](../../docs/design-system.md).
- Tests: alle secties dicht bij een gewone aanvraag; `open` bij "Actie nodig", bij `bevestig=…` en bij `?…=ok`; de redirects hebben het goede anker; de samenvatting per sectie; de volgorde van groepen en secties.

## Open vragen

- [ ] Akkoord met deze spec?
- [ ] Bij welke toestanden van Portflow is er "Actie nodig"? Voorstel: verlopen, opnieuw inloggen nodig en niet verbonden; niet tijdens inloggen of verversen.
- [ ] Krijgt Browsers "Actie nodig" als de gekozen browser niet gevonden is (de melding van spec 045, F10)? Voorstel: ja.
- [ ] Krijgt Semesterperiode "Actie nodig" zolang de periode nog niet is opgeslagen? Voorstel: nee, want het lopende semester is al ingevuld; de samenvatting zegt "nog niet opgeslagen".
- [ ] De demodatabalk zegt "Naar Instellingen": springt die link naar Demodata, en gaat die sectie dan open? Voorstel: ja.

## Logboek

- 2026-12-03 – klikbaar voorbeeld gemaakt (`design/voorbeeld-inklapbaar.html`) van de echte pagina. De gebruiker koos: openen met alles dicht, meerdere tegelijk open, de vier groepen, samenvatting, onderdelen ook inklapbaar, "Actie nodig", pictogrammen en Alles openklappen/dichtklappen; de teller van open secties eruit. Spec aangemaakt
