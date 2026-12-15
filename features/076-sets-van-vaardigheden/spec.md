# 076 – Verschillende sets van vaardigheden

**Status:** idee <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-15

## Doel

Als **coach** of **gildemeester** wil ik studenten met verschillende sets van vaardigheden in het dashboard volgen, ook naast elkaar, zodat ik een afstudeerder (vijf vermogens) of een student van een andere opleiding (eigen namen voor de LEF-vaardigheden, of eigen vaardigheden) net zo goed kan volgen als een Open-ICT-student uit semester 1 tot en met 7.

Nu kent het dashboard alleen de tien LEF-vaardigheden (OC … RE, [vaardigheden-openict.md](../../docs/vaardigheden-openict.md)). Doelen in Portflow met een andere naam worden overgeslagen ([architectuur.md](../../docs/architectuur.md#endpoints-die-het-dashboard-gebruikt); `skills.skill_for_goal_name`). In de toekomst gaan ook andere opleidingen met het dashboard werken, elk met eigen leerdoelen. Drie situaties moeten passen:

1. **Zelfde inhoud, andere naam:** Open-ICT, HU Duaal, de master HCAI en Software Development werken met de tien LEF-vaardigheden, maar de doelen heten in hun portfolio's verschillend.
2. **Andere inhoud, ander aantal:** afstudeerders hebben vijf vermogens, LU1 tot en met LU5 ([leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md)).
3. **Eigen inhoud:** een opleiding met een eigen set, met een eigen aantal vaardigheden.

Een student kiest aan het begin van het semester in Portflow meestal een template voor zijn collectie. De naam van die template geeft de API terug (`last_import.template_name`, [API §4.8](../../docs/portflow-API-reverse-engineer.md#48-get-portfoliosportfolio_idcollections--collecties-gevonden-2026-11-18)); de doelen zelf staan op het portfolio (API §4.4).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Wie welke vermogens beoordeelt (nu: productvaardigheden de gildemeester, de rest de coach) is voor afstuderen nog niet bekend; zie open vragen.

## Betrokken begrippen

- Vaardigheden OC … RE en niveaus startniveau, 1–4: [vaardigheden-openict.md](../../docs/vaardigheden-openict.md)
- Vermogens LU1 … LU5 en hun mapping naar de vaardigheden: [leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md)
- Collectie, doel (goal), template: [begrippen.md](../../docs/begrippen.md), API §4.4 en §4.8
- Toetsprogramma en semester behaald (gelden nu alleen voor LEF): [voortgangsregels.md](../../docs/voortgangsregels.md)
- **Nieuw begrip, voorstel:** *set van vaardigheden* (code: `skill_set`): een benoemde, geordende lijst vaardigheden met codes, namen en de namen waaronder Portflow ze kent (de *herkenning*). Zie open vraag V1.

## Sets

Het dashboard levert deze sets mee. **Elke set is aan te passen**, ook de meegeleverde, en de gebruiker kan eigen sets maken.

| Soort | Set | Vaardigheden | Herkenning |
|---|---|---|---|
| Generiek: 10 LEF-vaardigheden | **Open-ICT** | OC … RE ([vaardigheden-openict.md](../../docs/vaardigheden-openict.md)) | Eigen namen, zoals nu (spec 005, F14) |
| | **HU Duaal** | OC … RE | Eigen namen |
| | **Master HCAI** | OC … RE | Eigen namen, met de toevoegingen van HCAI rond de naam ("Boodschap delen (HCAI) - semester 1"; zie V9) |
| | **Software Development** | OC … RE | Eigen namen (zie V2) |
| Afstuderen: 5 vermogens | **Afstuderen Open-ICT** | LU1 … LU5 ([leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md)) | `LU1 - Onderzoekend vermogen`, `Afstuderen S8 LU1: …` en dergelijke |
| Eigen sets | door de gebruiker gemaakt | eigen codes en namen | eigen namen |

De vier LEF-sets hebben dezelfde tien vaardigheden (codes, volgorde, categorieën, LEF-teksten); ze verschillen alleen in de herkenning. Zie V10 over de vraag of ze ook in voortgangsregels verschillen.

## Functionele eisen

Eerste opzet; nog niet toetsbaar genoeg om te bouwen.

- [ ] **F1** – Het dashboard levert de sets uit de tabel [Sets](#sets) mee. Bij een nieuwe installatie staan ze er met hun codes in de vaste volgorde.
  - *Acceptatie:* gegeven een nieuwe installatie, wanneer de gebruiker de pagina met sets opent, dan staan de vijf meegeleverde sets er.
- [ ] **F2** – **Elke set is aan te passen:** naam, vaardigheden (code, naam, categorie, volgorde) en herkenning. De gebruiker kan een set kopiëren als begin van een eigen set, en een eigen set verwijderen.
  - *Acceptatie:* gegeven de set Open-ICT, wanneer de gebruiker hem kopieert en de kopie "Opleiding X" noemt, dan is er een nieuwe set met dezelfde tien vaardigheden en herkenning, die los van Open-ICT te bewerken is.
- [ ] **F3** – **Herkennen is een instelling** per set: per vaardigheid de doelnamen waaronder Portflow hem kent, met de bestaande vergelijkregels (hoofdletters, accenten, streepjes, begin van de naam; spec 005, F14).
  - *Acceptatie:* gegeven een portfolio met het doel "⟨SD-naam voor Plannen⟩", wanneer de gebruiker die naam bij PL in de set Software Development zet en ververst, dan staan de evaluaties op dat doel in de kolom PL.
- [ ] **F4** – **Niet-herkende doelen** op het scherm waar een set gemaakt of bewerkt wordt: een lijst met de doelnamen die het dashboard in de opgehaalde portfolio's tegenkwam en die in geen enkele set herkend worden, met het aantal studenten. Per naam kan de gebruiker hem in één handeling aan een vaardigheid van de set koppelen, of hem negeren.
  - *Acceptatie:* gegeven een student met het doel "LU1 - Onderzoekend vermogen" dat nergens herkend wordt, wanneer de gebruiker de set Afstuderen Open-ICT bewerkt, dan staat die naam in de lijst; na koppelen aan LU1 verdwijnt hij eruit.
- [ ] **F5** – **Set van een student.** Elke student heeft één set. De gebruiker kan die per student instellen (Student bewerken, studentenlijst). Is er niets ingesteld, dan bepaalt het dashboard de set zelf: zie V11.
  - *Acceptatie:* gegeven een student bij wie Afstuderen Open-ICT is ingesteld, dan blijft dat zo na verversen, ook als zijn portfolio ook LEF-doelen heeft.
- [ ] **F6** – **Een tabelblok per set.** Op Overzicht (en de compacte voortgangstabel op Evaluaties) krijgt elke set een eigen blok met **een titel** (de naam van de set en het aantal studenten, bijvoorbeeld "Afstuderen Open-ICT · 4 studenten") en **eigen kolomkoppen**. Binnen een blok blijft het groeperen werken zoals nu (per squad, invulling, semester of gilde). Is er maar één set op het scherm, dan blijft het overzicht zoals nu, met de titel erboven.
  - *Acceptatie:* gegeven drie studenten met Open-ICT en twee met Afstuderen Open-ICT, dan staan er twee blokken onder elkaar, "Open-ICT · 3 studenten" met tien kolommen en "Afstuderen Open-ICT · 2 studenten" met vijf kolommen.
- [ ] **F7** – **Filter op set** op Overzicht, naast de filters op semester, invulling, squad en gilde; standaard alle sets. Het filter wordt onthouden ([spec 023](../023-filters-onthouden/spec.md)).
  - *Acceptatie:* gegeven het filter "Afstuderen Open-ICT", dan staat alleen dat blok op Overzicht.
- [ ] **F8** – De voortgangsregels (toetsprogramma, semester behaald, signaal "Aan te sporen") gelden alleen voor de LEF-sets. Voor andere sets toont het dashboard de niveaus, maar geen oordeel over het semester, tot daar regels voor zijn vastgelegd in [voortgangsregels.md](../../docs/voortgangsregels.md).
- [ ] **F9** – Studentpagina, Evaluaties, evaluatiepagina, AI-overzicht en export gebruiken de vaardigheden, namen en (bij LEF en Afstuderen) beschrijvingen van de set van de student.

### Buiten scope

- Toetsregels voor afstuderen (wanneer is het afstuderen "behaald"); eerst vastleggen in `docs/voortgangsregels.md`.
- Een student met twee sets tegelijk in hetzelfde semester.
- Sets delen tussen gebruikers (bijvoorbeeld via een bestand); kan later.
- Vermogens over de LEF-kolommen leggen (LU1 over KO + JKO): afgewezen, werkt niet voor PL + FO en OC + KPM.

## Gekozen richting

Besproken met de gebruiker op 2026-12-15.

- **Sets:** meegeleverd en aanpasbaar, plus eigen sets (F1, F2).
- **Herkennen:** per set extra namen per vaardigheid, met de lijst niet-herkende doelen op het scherm waar de gebruiker een set maakt of bewerkt (F3, F4).
- **Overzicht:** een tabelblok per set, met titel, plus een filter op set (F6, F7). Afgewezen: kolommen per positie (een kolom betekent per rij iets anders), alle kolommen naast elkaar (te breed), vermogens over de LEF-kolommen (zie Buiten scope), alleen één set tegelijk (dan niet tegelijk zichtbaar).
- **Set van een student zonder instelling:** nog open (V11).

Mogelijkheden voor V11, uit het eerste voorstel:

| | Bron | Toelichting |
|---|---|---|
| **B1** | **De doelen in het portfolio** | De set waarvan de meeste doelen herkend worden. Werkt altijd, ook zonder template. Een afstudeerder heeft vaak nog de tien vaardigheden van eerdere semesters in hetzelfde portfolio (doelen staan op het portfolio, niet op de collectie). Bij de vier LEF-sets is het verschil klein: vaak worden dezelfde namen door meerdere sets herkend. |
| **B2** | **De template van de nieuwste collectie** | Per set een lijst templatenamen (`Afstuderen 25-26` → Afstuderen Open-ICT). Betrouwbaar als de student een template gebruikte; 48 collecties in de steekproef hadden er geen. |
| **B3** | **Het semester** | Een semester krijgt een set (semester 8 → Afstuderen Open-ICT). Sluit aan op Beheer › Semesters; werkt alleen als de student een semester heeft. |
| — | **Een vaste standaardset** | Bijvoorbeeld Open-ICT, in te stellen in Instellingen. |

## Schermen

Nog geen ontwerp. Nodig voor:

- **Beheer › Sets** (of een sectie in Instellingen, zie V12): de lijst sets; een set maken, kopiëren, bewerken (vaardigheden en herkenning) en verwijderen; de niet-herkende doelen (F4).
- **Overzicht** met twee blokken, elk met titel en eigen kolomkoppen (F6), en het filter op set (F7).
- **Student bewerken** en **Beheer › Studenten:** het veld Set.

## Data

- **Bron:** Portflow API – `GET /portfolios/{id}/goals` (namen van de doelen, al opgehaald), `GET /portfolios/{id}/collections` (`last_import.template_name`; nu alleen opgehaald bij het openen van de studentpagina; nodig als V11 voor B2 kiest).
- **Benodigde velden:** `goal.name`; eventueel `collection.last_import.template_name` en `imported_at`; de `level_set` van een evaluatie (welke niveaus een vermogen kent).
- **Lokaal:** de sets, hun vaardigheden en herkenning; de set per student; de doelnamen die tegenkwamen, met het aantal studenten.
- **Verversen:** met de gewone ophaalronde.
- **Privacy:** geen nieuwe persoonsgegevens. Eigen doelen van studenten (zoals "roadmap") komen wel in de lijst niet-herkende doelen; die blijft lokaal.

## Technische eisen

- `evaluations.skill` bevat nu een code uit de LEF-set; met sets wordt dat een code binnen de set van de student (`LU1`). De codes van een eigen set kunnen botsen met die van een andere set; de set moet dus mee bepalen wat een code betekent.
- `dashboard/skills.py` (`SKILLS`, `NAMES`, `CATEGORY`, `skill_for_goal_name`) wordt op ongeveer twintig plekken gebruikt; die moeten de set van de student krijgen in plaats van de vaste lijst.
- Herkennen op één plek, getest, met de bestaande vergelijkregels van spec 005, F14.
- De meegeleverde sets komen uit een bestand in `docs/` (zoals de gildes en semesters), niet uit code.

## Open vragen

- [ ] **V1 – Naam van het begrip.** "Leerdoel" betekent in LEF iets anders ([begrippen.md](../../docs/begrippen.md), *Leerdoel / leerplan*). Voorstel: "set van vaardigheden" (code `skill_set`) en een vermogen is daarin ook een "vaardigheid". Of liever "leeruitkomsten", "kader" of "vaardighedenset"?
- [ ] **V2 – Namen bij Software Development.** Hoe heten de tien vaardigheden in de portfolio's van Software-Development-studenten? Graag de lijst, of een geanonimiseerde export van de doelen. Hetzelfde voor HU Duaal, als die afwijken.
- [x] **V3 – Andere sets.** Meegeleverd: Open-ICT, HU Duaal, Master HCAI, Software Development, Afstuderen Open-ICT; daarnaast eigen sets (2026-12-15).
- [ ] **V4 – Niveaus bij afstuderen.** Welke `level_set` heeft een LU-doel in Portflow: startniveau en 1–4, of iets anders (onvoldoende/voldoende/goed)? En wanneer is een vermogen "aangetoond"?
- [ ] **V5 – Beoordelaars bij afstuderen.** Wie beoordeelt de vermogens: coach, gildemeester, afstudeerbegeleider, examinator? Moet de lijst met beoordelaars (voortgangsregels, *Welke evaluaties tellen*) daarvoor worden uitgebreid?
- [ ] **V6 – Mapping gebruiken?** Moet het dashboard bij een afstudeerder ook de LEF-vaardigheden van eerdere semesters tonen, of de mapping (LU1 = KO + JKO) gebruiken om eerdere niveaus bij een vermogen te laten zien?
- [x] **V7 – Keuze richting.** Overzicht: een tabelblok per set met titel, plus filter (2026-12-15).
- [ ] **V8 – BOKSA.** Is BOKSA ([begrippen.md](../../docs/begrippen.md)) hetzelfde als de vijf vermogens, of een methodiek eromheen?
- [ ] **V9 – HCAI: voor of achter.** De HCAI-doelen die we kennen hebben de toevoeging **achter** de naam ("Boodschap delen (HCAI) - semester 1"). Komen er ook toevoegingen **vóór** de naam voor (prefixen)? Dan moet herkennen ook "ergens in de naam" kunnen.
- [ ] **V10 – Voortgangsregels per LEF-set.** Gelden het toetsprogramma en "semester behaald" ([voortgangsregels.md](../../docs/voortgangsregels.md)) voor alle vier LEF-sets, of alleen voor Open-ICT? HCAI werkt bijvoorbeeld met peilmomenten.
- [ ] **V11 – Set zonder instelling.** Welke set krijgt een student als er bij hem niets is ingesteld: B1 (doelen), B2 (template), B3 (semester), een vaste standaardset, of een volgorde daarvan? (Het antwoord van 2026-12-15 was afgebroken: "gebruik dan optie …".)
- [ ] **V12 – Plek van de sets.** Een eigen beheerpagina (Beheer › Sets, naast Kolommen) of een sectie in Instellingen?

## Logboek

- 2026-12-15 – spec aangemaakt (status `idee`); leeruitkomsten van het afstuderen vastgelegd in `docs/leeruitkomsten-afstuderen.md`.
- 2026-12-15 – keuzes van de gebruiker verwerkt: meegeleverde en aanpasbare sets, niet-herkende doelen bij het bewerken van een set, tabelblok per set met titel, filter op set. Nieuwe open vragen V9–V12.
