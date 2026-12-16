# 076 – Verschillende sets van vaardigheden

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Code:** op de branch `feature/076-sets-van-vaardigheden`, niet op main; samenvoegen alleen op aangeven van de gebruiker (besluit 2026-12-16). De spec blijft op main.
**Laatst bijgewerkt:** 2026-12-15

## Doel

Als **coach** of **gildemeester** wil ik studenten met verschillende sets van vaardigheden in het dashboard volgen, ook naast elkaar, zodat ik een afstudeerder (vijf vermogens) of een student van een andere opleiding (eigen namen voor de LEF-vaardigheden, of eigen vaardigheden) net zo goed kan volgen als een Open-ICT-student uit semester 1 tot en met 7.

Nu kent het dashboard alleen de tien LEF-vaardigheden (OC … RE, [vaardigheden-openict.md](../../docs/vaardigheden-openict.md)). Doelen in Portflow met een andere naam worden overgeslagen ([architectuur.md](../../docs/architectuur.md#endpoints-die-het-dashboard-gebruikt); `skills.skill_for_goal_name`). In de toekomst gaan ook andere opleidingen met het dashboard werken, elk met eigen leerdoelen. Drie situaties moeten passen:

1. **Zelfde inhoud, andere naam:** Open-ICT, HU Duaal en de master HCAI werken met de tien LEF-vaardigheden, maar de doelen heten in hun portfolio's verschillend.
2. **Andere inhoud, ander aantal:** afstudeerders hebben vijf vermogens, LU1 tot en met LU5 ([leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md)).
3. **Eigen inhoud:** een opleiding met een eigen set, met een eigen aantal vaardigheden. Software Development werkt in semester 3 en 4 met zeven doelen: vier vermogens en drie beroepstaken (V2).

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
- **Set van vaardigheden** (code `skill_set`): [begrippen.md](../../docs/begrippen.md). Ook een set met vermogens heet zo, en een vermogen is daarin een vaardigheid (V1). De doel- en templatenamen waaronder Portflow een set kent, heten samen de *herkenning*.
- Examinator, peilmoment: [begrippen.md](../../docs/begrippen.md), [leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md#portflow)

## Sets

Het dashboard levert deze sets mee; de precieze inhoud staat in [sets-van-vaardigheden.md](../../docs/sets-van-vaardigheden.md). **Elke set is aan te passen**, ook de meegeleverde, en de gebruiker kan eigen sets maken.

| Soort | Set | Vaardigheden | Niveaus | Doelnamen | Templates |
|---|---|---|---|---|---|
| Generiek: 10 LEF-vaardigheden | **Open-ICT** (Standaard) | OC … RE ([vaardigheden-openict.md](../../docs/vaardigheden-openict.md)) | startniveau, 1–4 | zoals nu (spec 005, F14) | de semestertemplates van Open-ICT, zoals `3. Semester 1 Open Projecten` ([API §4.8](../../docs/portflow-API-reverse-engineer.md#48-get-portfoliosportfolio_idcollections--collecties-gevonden-2026-11-18)) |
| | **HU Duaal** | OC … RE | startniveau, 1–4 | voorlopig als Open-ICT | nog onbekend (V13) |
| | **Master HCAI** | OC … RE | startniveau, 1–4 | als Open-ICT; de toevoeging achter de naam ("Boodschap delen (HCAI) - semester 1") wordt herkend zoals nu: het begin van de naam is genoeg (V9) | nog onbekend (V13) |
| Eigen vaardigheden | **Software Development** | LU1–LU4 (de vier vermogens), LU5–LU7 (de drie beroepstaken) | voorlopig startniveau, 1–4 (V16) | `SD S3 - Onderzoekend Vermogen` …, `SD S4 - 1. Onderzoekend vermogen` … (V2) | `SD Semester 3 (2026)`, `SD Semester 4 (2026 sept)` |
| Afstuderen: 5 vermogens | **Afstuderen Open-ICT** | LU1 … LU5 ([leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md)) | Gestart, In ontwikkeling, Op niveau, Boven niveau | `LU1 - Onderzoekend vermogen` … `LU5 - Vakbekwaamheid`, met `LU4 - (Zelf)lerend vermogen`; ook `Afstuderen S8 LU1` enz. | `Afstuderen 25-26`, `Afstuderen - 4e jaar IICT` |
| Eigen sets | door de gebruiker gemaakt | eigen codes en namen | eigen | eigen | eigen |

De drie LEF-sets hebben dezelfde tien vaardigheden (codes, volgorde, categorieën, LEF-teksten); ze verschillen in de herkenning, en alleen Open-ICT heeft een toetsprogramma (F8). Omdat de doelnamen (voorlopig) gelijk zijn, onderscheidt het dashboard deze sets aan de template, niet aan de doelen (F5). Ook bij Software Development, dat eigen doelnamen heeft, beslist de template.

## Functionele eisen

Eerste opzet; nog niet toetsbaar genoeg om te bouwen.

- [x] **F1** – Het dashboard levert de sets uit de tabel [Sets](#sets) mee. Bij een nieuwe installatie staan ze er met hun codes in de vaste volgorde.
  - *Acceptatie:* gegeven een nieuwe installatie, wanneer de gebruiker de pagina met sets opent, dan staan de vijf meegeleverde sets er.
- [x] **F2** – **Elke set is aan te passen:** naam, vaardigheden (code, naam, categorie, volgorde), herkenning (doelnamen en templatenamen), niveaus, weergave in de cel (*niveaus achter elkaar* of *een plek per peilmoment*) en of het toetsprogramma van Open-ICT geldt ([ontwerp](design/03-set-bewerken.png)). Een set heeft minstens één vaardigheid; codes zijn binnen een set uniek. Een meegeleverde set die verwijderd is, komt terug met "Meegeleverde sets toevoegen". De gebruiker kan een set kopiëren als begin van een eigen set, en een eigen set verwijderen.
  - *Acceptatie:* gegeven de set Open-ICT, wanneer de gebruiker hem kopieert en de kopie "Opleiding X" noemt, dan is er een nieuwe set met dezelfde tien vaardigheden en herkenning, die los van Open-ICT te bewerken is.
- [x] **F3** – **Herkennen is een instelling** per set: de templatenamen waaraan het dashboard de set van een student herkent (F5), en per vaardigheid de doelnamen waaronder Portflow hem kent, met de bestaande vergelijkregels (hoofdletters, accenten, streepjes; het begin van de naam is genoeg, als heel woord; spec 005, F14). Geen nieuwe regels zoals "ergens in de naam" (V9).
  - *Acceptatie:* gegeven een student met de set Software Development en het doel `SD S4 - 6. Realiseren`, dan staan de evaluaties op dat doel in de kolom LU6.
  - Een doelnaam die bij de vorige ophaalronde in geen enkele set stond en nu wel (een set aangepast, toegevoegd of bij een student gekozen, of de meegeleverde sets bijgewerkt), laat de studenten met dat doel bij de volgende keer Verversen volledig ophalen. Hun evaluaties op dat doel waren immers niet opgehaald (spec 047).
  - *Acceptatie:* gegeven een SD-student die is opgehaald toen de SD-doelen nog onbekend waren, wanneer de set Software Development die doelen kent en de gebruiker ververst, dan worden zijn evaluaties op die doelen opgehaald, ook als zijn portfolio niet veranderd is.
- [x] **F4** – **Niet-herkende doelen en templates** op het scherm waar een set gemaakt of bewerkt wordt: een lijst met de doel- en templatenamen die het dashboard in de opgehaalde portfolio's tegenkwam en die in geen enkele set herkend worden, met het aantal studenten. Per naam kan de gebruiker hem in één handeling aan de set (template) of aan een vaardigheid van de set (doel) koppelen, of hem negeren.
  - *Acceptatie:* gegeven een student met het doel "LU1 - Onderzoekend vermogen" dat nergens herkend wordt, wanneer de gebruiker de set Afstuderen Open-ICT bewerkt, dan staat die naam in de lijst; na koppelen aan LU1 verdwijnt hij eruit.
- [x] **F5** – **Set van een student.** Elke student heeft één set, in deze volgorde bepaald:
  1. de set die de gebruiker bij de student heeft ingesteld (Student bewerken; in de studentenlijst nog niet);
  2. anders de set waarvan de template overeenkomt met de template van de **nieuwste** collectie van de student met een template (`last_import`, hoogste `imported_at`) die in een set herkend wordt;
  3. anders de **standaardset** (F5a).

  De studentpagina toont waar de set vandaan komt, bijvoorbeeld "Afstuderen Open-ICT, volgens de template ‘Afstuderen 25-26’" of "Open-ICT (Standaard)".
  - *Acceptatie:* gegeven een student zonder ingestelde set met een collectie uit de template `Afstuderen 25-26`, dan heeft hij de set Afstuderen Open-ICT.
  - *Acceptatie:* gegeven een student bij wie Open-ICT is ingesteld en die een collectie uit `Afstuderen 25-26` heeft, dan blijft Open-ICT staan, ook na verversen.
  - *Acceptatie:* gegeven een student zonder ingestelde set en zonder herkende template, dan heeft hij de standaardset.
  - Templates en doelnamen leert het dashboard bij een volledige ophaalronde. Een student die deze versie nog niet volledig heeft opgehaald, of die sindsdien door een oudere versie op dezelfde database is opgehaald, wordt bij Verversen altijd volledig opgehaald (anders slaat spec 047 hem over en blijft zijn set onbekend).
  - *Acceptatie:* gegeven een afstudeerder die alleen door een oudere versie is opgehaald, wanneer de gebruiker ververst, dan wordt hij volledig opgehaald en krijgt hij de set Afstuderen Open-ICT, ook als zijn portfolio niet veranderd is.
- [x] **F5a** – **Standaardset.** Precies één set is de standaard; in de lijst van sets staat hij als "⟨naam⟩ (Standaard)". De gebruiker kan een andere set standaard maken. Bij een nieuwe gebruiker is **Open-ICT** de standaard. De standaardset kan niet verwijderd worden.
  - *Acceptatie:* gegeven een nieuwe installatie, dan staat "Open-ICT (Standaard)" in de lijst; na "Maak standaard" bij HU Duaal staat daar "HU Duaal (Standaard)" en krijgen studenten zonder instelling en zonder herkende template de set HU Duaal.
- [x] **F5b** – **Niveaus per set.** De niveaus en hun volgorde horen bij de set: bij LEF startniveau en 1–4 (weergave `0`–`4`, [voortgangsregels.md](../../docs/voortgangsregels.md#startniveau)), bij Afstuderen Open-ICT Gestart, In ontwikkeling, Op niveau, Boven niveau. Het hoogste niveau volgt uit die volgorde. Bij afstuderen staat een niveau afgekort in de cel (`G`, `IO`, `ON`, `BN`), met een plek per peilmoment ([voortgangsregels.md](../../docs/voortgangsregels.md#afstuderen)).
  - *Acceptatie:* gegeven een vermogen met de beoordelingen In ontwikkeling en Op niveau, dan is het hoogste niveau Op niveau.
  - *Acceptatie:* gegeven een afstudeerder met bij LU3 een beoordeling In ontwikkeling bij Peilmoment 1 en Op niveau bij Peilmoment 2, dan toont de cel LU3 drie plekken: `IO`, `ON` en een lege grijze plek.
  - *Acceptatie:* gegeven bij Peilmoment 1 eerst In ontwikkeling van de examinator en daarna Op niveau van de tweede examinator, dan toont de eerste plek `IO·ON`; geven beiden Op niveau, dan `ON`.
- [x] **F6** – **Een tabelblok per set.** Op Overzicht (en de compacte voortgangstabel op Evaluaties) krijgt elke set een eigen blok met **een titel** (de naam van de set en het aantal studenten, bijvoorbeeld "Afstuderen Open-ICT · 4 studenten") en **eigen kolomkoppen**. Binnen een blok blijft het groeperen werken zoals nu (per squad, invulling, semester of gilde). Is er maar één set op het scherm, dan blijft het overzicht zoals nu, met de titel erboven.
  - *Acceptatie:* gegeven drie studenten met Open-ICT en twee met Afstuderen Open-ICT, dan staan er twee blokken onder elkaar, "Open-ICT · 3 studenten" met tien kolommen en "Afstuderen Open-ICT · 2 studenten" met vijf kolommen.
- [x] **F7** – **Filter op set** op Overzicht, naast de filters op semester, invulling, squad en gilde; standaard alle sets. Het filter wordt onthouden ([spec 023](../023-filters-onthouden/spec.md)).
  - *Acceptatie:* gegeven het filter "Afstuderen Open-ICT", dan staat alleen dat blok op Overzicht.
- [x] **F8** – Het toetsprogramma, *semester behaald* en de signalen (filter "Aan te sporen") gelden **alleen voor een set met het vinkje Toetsprogramma (meegeleverd: Open-ICT), semester 1 tot en met 7** ([voortgangsregels.md](../../docs/voortgangsregels.md#toetsprogramma-eisen-per-semester)). Bij alle andere sets, en bij Open-ICT-studenten zonder semester of in semester 8, toont het dashboard de niveaus maar geen oordeel over het semester.
  - *Acceptatie:* gegeven een student met de set HU Duaal in semester 3, dan toont het dashboard zijn niveaus maar niet of hij het semester gehaald heeft.
  - Het zelfassessment ("Assessment ingeleverd"; een verzoek met alle vaardigheden telt niet mee als evaluatie) geldt bij sets met de weergave *niveaus achter elkaar*. Bij *een plek per peilmoment* is zo'n verzoek een gewoon peilmoment.
- [x] **F9** – Studentpagina, Evaluaties, evaluatiepagina, AI-overzicht en export gebruiken de vaardigheden, namen en (bij LEF en Afstuderen) beschrijvingen van de set van de student.
  - Evaluatiepagina: de niveaus van de set als keuze (bij Afstuderen Gestart … Boven niveau), bij een vaardigheid buiten LEF de omschrijving en indicatoren in een uitklapblok in plaats van de LEF-teksten. Versturen naar Portflow zoekt het gekozen niveau op naam in de niveaus van het criterium.
  - AI-overzicht: bij een vaardigheid buiten LEF zijn de omschrijving, indicatoren en niveaus van de set de maatstaf.
  - De teksten van de vermogens uit [leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md) horen bij een set met een plek per peilmoment (Afstuderen); bij een andere set met de codes LU1 … (Software Development) toont het dashboard ze niet.
  - Een vaardigheid zonder categorie (Afstuderen, Software Development) krijgt een neutrale kleur; de beoordelaar heet dan "examinator" (per peilmoment) of "beoordelaar".
  - *Acceptatie:* gegeven een afstudeerder met een open verzoek voor LU1, dan kiest de gebruiker op de evaluatiepagina uit Gestart, In ontwikkeling, Op niveau en Boven niveau, en zet het dashboard bij versturen het niveau met dat label in Portflow.
- [ ] **F10** – **Nieuwe set uit een onbekende template.** Komt het dashboard bij het ophalen een template tegen die geen set kent en die de gebruiker niet negeerde, dan maakt het zelf een set met de vaardigheden uit die template. Portflow geeft bij elk doel de template waaruit het komt (`last_import.template_name`), de doelset (`goal_set`), de bijnaam, de volgorde en een beschrijving ([API §4.4](../../docs/portflow-API-reverse-engineer.md#44-get-portfoliosportfolio_idgoals--doelenvaardighedenberoepstaken)). Voorstel, nog niet besloten (V17–V20):
  - **Set:** naam = de templatenaam; herkent die template; weergave *niveaus achter elkaar*; geen toetsprogramma; niet de standaard; gemarkeerd als "automatisch gemaakt" op Beheer › Sets, zodat de gebruiker hem kan nakijken, hernoemen, samenvoegen of verwijderen.
  - **Vaardigheden:** de doelen met die template, in hun Portflow-volgorde. Code = het begin van de bijnaam (`LU1` uit "LU1: Onderzoekend"), anders een afkorting van de naam; naam = de doelnaam; de doelnaam zelf wordt herkend; de beschrijving van het doel (als die er is) is de omschrijving bij het beoordelen (F9).
  - **Niveaus:** startniveau en 1–4, tot er een evaluatie op zo'n doel is; dan neemt het dashboard de niveaus over die Portflow daar geeft (`level_set`).
  - **Student:** krijgt de nieuwe set volgens F5 (de template).
  - **Verwijderd:** verwijdert de gebruiker een automatisch gemaakte set, dan komt de template op de lijst met genegeerde namen, zodat de set niet opnieuw ontstaat.
  - *Acceptatie (voorstel):* gegeven een student met een collectie uit de onbekende template `SD Semester 3 (2026)` met zeven doelen, wanneer de gebruiker ververst, dan staat op Beheer › Sets de set "SD Semester 3 (2026)" met die zeven doelen als vaardigheden, en heeft de student die set.
  - *Stand (2026-12-16):* nog niet gebouwd. Nu verschijnt een onbekende template als "niet herkend" op Beheer › Sets (F4) en krijgt de student de standaardset; een set maken en de template koppelen doet de gebruiker zelf.
- [x] **F11** – **Kolom Set op Beheer › Studenten.** In het tandwielmenu van de Studentenlijst ([spec 010](../010-studentenlijst/spec.md), F5) staat de kolom **Set**, standaard **uit**, ook bij een gebruiker die zijn kolomkeuze al eerder bewaarde. Aangezet toont hij per student de naam van zijn set (F5); de tooltip zegt waar die vandaan komt ("volgens de template …", "ingesteld" of "(Standaard)"). Sorteren op de kolomkop kan; het pennetje boven de kolom gaat naar Beheer › Sets. De set wijzigen blijft in Student bewerken.
  - *Acceptatie:* een nieuwe gebruiker ziet de kolom Set niet en in het tandwielmenu staat hij zonder vinkje; vinkje aan → de kolom toont "Afstuderen Open-ICT" bij een student met de template "Afstuderen 25-26"; na een herstart staat hij nog aan. Een gebruiker die vóór deze versie Invulling uitzette, ziet Set ook niet.
- [x] **F12** – **Onbekende en extra niveaus.** Portflow gebruikt op de afstudeerdoelen niet één niveauset, maar verschillende, per evaluatieverzoek (gevonden 2026-12-16, alleen lezen, 4 afstudeerders): `Gestart, In ontwikkeling, Op niveau, Boven niveau`; `Nog niet op niveau, Op niveau, Boven niveau`; en `Startniveau, 1–4` of `1–4`, soms bij dezelfde student. Een niveau dat de set niet kent, staat nu voluit in de cel ("Nog niet op niveau"). Besloten (V21, V22):
  - **Afkorting als terugval:** een niveau met een naam dat de set niet kent, toont de eerste letter met een beletselteken (`N…`); de volledige naam staat in de tooltip. Een getal (`3`) blijft een getal.
  - **"Nog niet op niveau" herkennen:** bij Afstuderen Open-ICT als niveau met afkorting `NON`, tussen In ontwikkeling en Op niveau: `Gestart = G`, `In ontwikkeling = IO`, `Nog niet op niveau = NON`, `Op niveau = ON`, `Boven niveau = BN`. Bestaande dashboards krijgen het niveau er één keer bij (zoals Duaal bij Invulling).
  - **Beoordelen:** de niveaus om uit te kiezen komen uit de niveauset van **dat verzoek** in Portflow, in hun volgorde; de niveaus van de set bepalen alleen de afkorting en de volgorde in de cel. Anders biedt het formulier "Gestart" aan bij een verzoek dat het niet kent, en mislukt het versturen.
  - **Instelbaar:** afkortingen zijn al per set in te stellen bij Beheer › Sets (veld Niveaus, `Naam = afkorting`). Per vaardigheid is niet nodig: de niveauset verschilt per verzoek, niet per vaardigheid; binnen één verzoek hebben alle vermogens dezelfde.
  - *Acceptatie:* een afstudeerder met "Nog niet op niveau" op LU1 toont `NON`; een onbekend niveau "Voldoende" toont `V…` met tooltip "Voldoende"; bij een verzoek met de niveauset `Nog niet op niveau, Op niveau, Boven niveau` biedt het beoordelingsformulier precies die drie.
- [x] **F13** – **Elke schaal uit Portflow.** Een student kiest per evaluatieverzoek een niveauschaal, en alle schalen in Portflow zijn voor alle studenten te kiezen; Portflow hoort dat op te lossen, het dashboard reageert robuust. Op 2026-12-16 kwamen in alle 51 gedeelde portfolio's negen schalen voor (alleen lezen), ook op LEF-vaardigheden; ze staan in `docs/voortgangsregels.md#schalen`, met de weergave.
  - Afkortingen van de meegeleverde sets gelden bij elke student ("Op niveau" is `ON`, ook bij Open-ICT); daarna de terugval van F12.
  - Beoordelen: valt de schaal van het verzoek binnen de niveaus van de set, dan biedt het formulier die niveaus; anders de niveaus van het verzoek zelf, van laag naar hoog. Een getallenschaal (`1`–`5`) houdt bij een LEF-set zijn getallen.
  - *Acceptatie:* voor elk van de negen schalen, bij een Open-ICT- en een afstudeerstudent, biedt het formulier precies de niveaus van de schaal, lukt het versturen voor elk niveau, wordt een opgeslagen niveau teruggelezen, is de cel hooguit vier tekens breed en laden het overzicht, de studentpagina en de lijsten zonder fout.

### Buiten scope

- Toetsregels voor afstuderen (wanneer is het afstuderen "behaald"); eerst vastleggen in `docs/voortgangsregels.md`.
- Een student met twee sets tegelijk in hetzelfde semester.
- Sets delen tussen gebruikers (bijvoorbeeld via een bestand); kan later.
- Vermogens over de LEF-kolommen leggen (LU1 over KO + JKO): afgewezen, werkt niet voor PL + FO en OC + KPM.

## Gekozen richting

- **Werken met sets gaat vanzelf** (besluit van de gebruiker, 2026-12-16): het dashboard herkent sets en koppelt studenten zelf; handmatig sets of vaardigheden aanpassen is de uitzondering. Na een nieuwe versie haalt het alle studenten volledig op ([spec 077](../077-ophalen-na-nieuwe-versie/spec.md)), zodat nieuwe gegevens zoals templates meteen meetellen.

Besproken met de gebruiker op 2026-12-15.

- **Sets:** meegeleverd en aanpasbaar, plus eigen sets (F1, F2).
- **Herkennen:** per set extra namen per vaardigheid, met de lijst niet-herkende doelen op het scherm waar de gebruiker een set maakt of bewerkt (F3, F4).
- **Overzicht:** een tabelblok per set, met titel, plus een filter op set (F6, F7). Afgewezen: kolommen per positie (een kolom betekent per rij iets anders), alle kolommen naast elkaar (te breed), vermogens over de LEF-kolommen (zie Buiten scope), alleen één set tegelijk (dan niet tegelijk zichtbaar).
- **Voortgangsregels:** alleen voor Open-ICT, semester 1–7 (F8).
- **Herkennen:** zoals nu, geen nieuwe regels (V9).
- **Plek:** een eigen beheerpagina, Beheer › Sets (V12).
- **Set van een student:** wat de gebruiker instelde, anders de template, anders de standaardset; Open-ICT is standaard bij een nieuwe gebruiker (V11, F5, F5a).

De mogelijkheden die voor V11 op tafel lagen:

| | Bron | Toelichting |
|---|---|---|
| **B1** | **De doelen in het portfolio** | De set waarvan de meeste doelen herkend worden. Werkt altijd, ook zonder template. Een afstudeerder heeft vaak nog de tien vaardigheden van eerdere semesters in hetzelfde portfolio (doelen staan op het portfolio, niet op de collectie). Bij de vier LEF-sets is het verschil klein: vaak worden dezelfde namen door meerdere sets herkend. |
| **B2** | **De template van de nieuwste collectie** | Per set een lijst templatenamen (`Afstuderen 25-26` → Afstuderen Open-ICT). Betrouwbaar als de student een template gebruikte; 48 collecties in de steekproef hadden er geen. |
| **B3** | **Het semester** | Een semester krijgt een set (semester 8 → Afstuderen Open-ICT). Sluit aan op Beheer › Semesters; werkt alleen als de student een semester heeft. |
| — | **Een vaste standaardset** | Bijvoorbeeld Open-ICT, in te stellen. |

Gekozen: B2 met een standaardset. B1 viel af omdat de vier LEF-sets (voorlopig) dezelfde doelnamen hebben; B3 omdat het semester niet zegt welke opleiding een student volgt.

## Schermen

Gemaakt op 2026-12-15 met de demodata; alle namen zijn verzonnen.

| Scherm | Bestand | Opmerking |
|---|---|---|
| Overzicht met twee sets | [`design/01-overzicht-twee-sets.png`](design/01-overzicht-twee-sets.png) | Een blok per set met titel en aantal; bij Afstuderen de legenda van de afkortingen en een plek per peilmoment. Het filter Set staat bij de andere filters (ingeklapt in het ontwerp) |
| Beheer › Sets | [`design/02-beheer-sets.png`](design/02-beheer-sets.png) | Beheerbalk met aantallen; per set de codes, waaraan hij herkend wordt en het aantal studenten; de standaardset heeft een label en geen knoppen Maak standaard en Verwijderen |
| Set bewerken | [`design/03-set-bewerken.png`](design/03-set-bewerken.png) | Daaronder, in een eigen kaart, de niet-herkende templates en doelen (F4) |
| Student bewerken | [`design/04-student-set.png`](design/04-student-set.png) | Het veld Set van vaardigheden, met bovenaan "Automatisch: …" (wat het dashboard zelf kiest) |

Gedrag dat niet uit de afbeeldingen blijkt:

- In Beheer staat **Sets** in het menu na Kolommen.
- Staat er maar één set op het scherm, dan heeft het blok toch een titel.
- Zoeken verbergt een blok waarin geen student meer overblijft; sorteren werkt per blok.
- De compacte tabel (Evaluaties, Overzicht, de pagina van één student) splitst ook per set.

Eerder genoemd als nodig:

- **Beheer › Sets**, een eigen beheerpagina naast Kolommen (V12), met een plek in de beheerbalk ([spec 027](../027-beheerbalk/spec.md)): de lijst sets; een set maken, kopiëren, bewerken (vaardigheden, niveaus en herkenning), standaard maken en verwijderen; de niet-herkende doelen en templates (F4).
- **Overzicht** met twee blokken, elk met titel en eigen kolomkoppen (F6), en het filter op set (F7).
- **Student bewerken** en **Beheer › Studenten:** het veld Set.

## Data

- **Bron:** Portflow API – `GET /portfolios/{id}/goals` (namen van de doelen, al opgehaald), `GET /portfolios/{id}/collections` (`last_import.template_name`; nu alleen opgehaald bij het openen van de studentpagina, voor F5 nodig in elke ophaalronde).
- **Benodigde velden:** `goal.name`; `collection.last_import.template_name` en `imported_at`; de labels van de `level_set` van een evaluatie (bij afstuderen: Gestart … Boven niveau).
- **Lokaal:** de sets, hun vaardigheden, niveaus en herkenning; welke set standaard is; de ingestelde set per student; de templates van de collecties per student; de doel- en templatenamen die tegenkwamen, met het aantal studenten.
- **Verversen:** met de gewone ophaalronde. De collecties komen er per student bij; bij een overgeslagen student ([spec 047](../047-sneller-verversen/spec.md)) blijven de bewaarde templates gelden.
- **Privacy:** geen nieuwe persoonsgegevens. Eigen doelen van studenten (zoals "roadmap") komen wel in de lijst niet-herkende doelen; die blijft lokaal.

## Technische eisen

- `evaluations.skill` bevat nu een code uit de LEF-set; met sets wordt dat een code binnen de set van de student (`LU1`). De codes van een eigen set kunnen botsen met die van een andere set; de set moet dus mee bepalen wat een code betekent.
- `dashboard/skills.py` (`SKILLS`, `NAMES`, `CATEGORY`, `skill_for_goal_name`) wordt op ongeveer twintig plekken gebruikt; die moeten de set van de student krijgen in plaats van de vaste lijst.
- Herkennen op één plek, getest, met de bestaande vergelijkregels van spec 005, F14.
- De meegeleverde sets komen uit een bestand in `docs/` (zoals de gildes en semesters), niet uit code.

## Open vragen

- [x] **V1 – Naam van het begrip.** "Leerdoel" betekent in LEF iets anders ([begrippen.md](../../docs/begrippen.md), *Leerdoel / leerplan*). Voorstel: "set van vaardigheden" (code `skill_set`) en een vermogen is daarin ook een "vaardigheid". Of liever "leeruitkomsten", "kader" of "vaardighedenset"? *Antwoord (2026-12-15):* "Set van vaardigheden"; soms gaat het om vermogens, vaker om vaardigheden.
- [x] **V2 – Namen bij Software Development.** Hoe heten de tien vaardigheden in de portfolio's van Software-Development-studenten? Graag de lijst, of een geanonimiseerde export van de doelen. Hetzelfde voor HU Duaal, als die afwijken. *Stand (2026-12-15):* de gebruiker vraagt het na; tot dan dezelfde namen als Open-ICT. Blokkeert het bouwen niet. *Besluit (2026-12-15):* bouwen met de namen van Open-ICT. *Antwoord (2026-12-16):* Software Development heeft geen LEF-vaardigheden maar zeven eigen doelen, in semester 3 (`SD S3 - Onderzoekend Vermogen` … `SD S3 - Manage & Control`) en semester 4 (`SD S4 - 1. Onderzoekend vermogen` … `SD S4 - 7. Manage & Control`). Vastgelegd in [sets-van-vaardigheden.md](../../docs/sets-van-vaardigheden.md#eigen-vaardigheden).
- [x] **V3 – Andere sets.** Meegeleverd: Open-ICT, HU Duaal, Master HCAI, Software Development, Afstuderen Open-ICT; daarnaast eigen sets (2026-12-15).
- [x] **V4 – Niveaus bij afstuderen.** Welke `level_set` heeft een LU-doel in Portflow? *Antwoord (2026-12-15, bekeken in het portfolio van een afstudeerder):* vier niveaus, Gestart, In ontwikkeling, Op niveau, Boven niveau (de aanname was drie, zonder Gestart). Vastgelegd in [leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md#portflow). Wanneer het afstuderen behaald is, valt buiten deze spec.
- [x] **V5 – Beoordelaars bij afstuderen.** *Antwoord (2026-12-15):* per peilmoment 1, 2 en 3 een zelfevaluatie door de student, een beoordeling door een examinator en eventueel een tweede beoordeling door de tweede examinator ([leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md#portflow)). De regels van *Welke evaluaties tellen* nemen al elke beoordeling die geen zelfevaluatie is, dus er hoeft niets bij.
- [ ] **V6 – Mapping gebruiken?** Moet het dashboard bij een afstudeerder ook de LEF-vaardigheden van eerdere semesters tonen, of de mapping (LU1 = KO + JKO) gebruiken om eerdere niveaus bij een vermogen te laten zien?
- [x] **V7 – Keuze richting.** Overzicht: een tabelblok per set met titel, plus filter (2026-12-15).
- [ ] **V8 – BOKSA.** Is BOKSA ([begrippen.md](../../docs/begrippen.md)) hetzelfde als de vijf vermogens, of een methodiek eromheen?
- [x] **V9 – HCAI: voor of achter.** De HCAI-doelen die we kennen hebben de toevoeging **achter** de naam ("Boodschap delen (HCAI) - semester 1"). Komen er ook toevoegingen **vóór** de naam voor (prefixen)? Dan moet herkennen ook "ergens in de naam" kunnen. *Antwoord (2026-12-15):* onbekend; houd de huidige herkenning aan.
- [x] **V10 – Voortgangsregels per LEF-set.** Gelden het toetsprogramma en "semester behaald" ([voortgangsregels.md](../../docs/voortgangsregels.md)) voor alle vier LEF-sets, of alleen voor Open-ICT? HCAI werkt bijvoorbeeld met peilmomenten. *Antwoord (2026-12-15):* alleen voor Open-ICT, semester 1 tot en met 7 (F8).
- [x] **V11 – Set zonder instelling.** *Antwoord (2026-12-15):* herken de Portflow-template en kies de set die erbij past; anders de standaardset, instelbaar, met Open-ICT als standaard voor een nieuwe gebruiker (F5, F5a).
- [x] **V12 – Plek van de sets.** Een eigen beheerpagina (Beheer › Sets, naast Kolommen) of een sectie in Instellingen? *Antwoord (2026-12-15):* een eigen beheerpagina.

- [x] **V13 – Templates van de andere opleidingen.** Hoe heten de Portflow-templates van HU Duaal, de master HCAI en Software Development? Tot ze bekend zijn, krijgen die studenten de standaardset, tenzij de gebruiker een set instelt. Via F4 zijn ze ook later toe te voegen. *Antwoord (2026-12-15):* akkoord met dit voorstel. *Stand (2026-12-16):* de templates van Software Development zijn bekend: `SD Semester 3 (2026)` en `SD Semester 4 (2026 sept)`.
- [x] **V14 – Weergave van de afstudeerniveaus.** Hoe staat een niveau in een cel: voluit, afgekort (bijvoorbeeld `G`, `IO`, `ON`, `BN`; ON en BN zijn ook semesteroordelen) of als kleur? Per peilmoment een plek, zoals bij HCAI ([voortgangsregels.md](../../docs/voortgangsregels.md#peilmomenten))? *Antwoord (2026-12-15):* afgekort, per peilmoment. Een peilmoment is één evaluatieverzoek, zodat beide examinatoren op dezelfde plek vallen ([voortgangsregels.md](../../docs/voortgangsregels.md#afstuderen)).
- [x] **V15 – Twee examinatoren, ander niveau.** Wat toont een plek als de examinator en de tweede examinator bij één peilmoment een ander niveau geven: het laatste oordeel, het laagste, of beide (bijvoorbeeld `IO·ON`)? *Antwoord (2026-12-15):* beide, op volgorde van indienen; bij hetzelfde niveau één keer ([voortgangsregels.md](../../docs/voortgangsregels.md#afstuderen)).
- [ ] **V16 – Software Development: codes, niveaus en beoordelaars.** Het dashboard gebruikte eerst de codes OND, ORG, INT, ZLV, AOA, REA en MC, startniveau en 1–4 als niveaus, en "beoordelaar" als rol, omdat er geen categorie is. Kloppen die codes? Welke niveaus (`level_set`) hebben de SD-doelen in Portflow, en wie beoordeelt welk doel: de coach, de gildemeester of een docent? Is er een beschrijving per doel (zoals de LEF-teksten) die het dashboard bij het beoordelen kan tonen? Alles is per set aan te passen op Beheer › Sets; het bouwen wacht er niet op. *Stand (2026-12-16, alleen lezen in Portflow, het gedeelde SD-portfolio):* de doelen hebben geen beschrijving, wel een bijnaam: `LU1` tot en met `LU7` ("LU1: Onderzoekend" … "LU7: M&C" in semester 3, "LU1 - Onderzoekend" … "LU7 - M&C" in semester 4). Er zijn nog geen evaluaties of evaluatieverzoeken op deze doelen, dus de niveaus zijn niet te zien: Portflow geeft die alleen bij een evaluatie of verzoek. *Besluit (2026-12-16):* de codes worden `LU1`–`LU7`, zoals de bijnamen in Portflow; een bestaande set Software Development met de oude codes zet het dashboard eenmalig om. Nog open: de niveaus (zodra er een SD-verzoek is) en wie welk doel beoordeelt.
- [ ] **V17 – Eén set per template of per opleiding?** Software Development heeft twee templates (semester 3 en 4) met dezelfde zeven vaardigheden onder andere namen; per template een set geeft twee sets. Voegt het dashboard templates samen als hun doelen dezelfde bijnamen hebben (LU1–LU7), of als ze dezelfde opleiding in de naam van de doelset hebben ("IICT - SD - …")? Of maakt het per template een set en voegt de gebruiker ze samen?
- [ ] **V18 – Welke templates niet?** Niet elke template gaat over vaardigheden: in de opgehaalde gegevens staan ook `Feedback aanvragen (Openbaar)`, `Open-ICT Ontwikkelgesprekken` en `Open-ICT Vaardigheden`. Voorstel: alleen een set maken als de template doelen heeft en minstens één daarvan in geen enkele set herkend wordt. Akkoord?
- [ ] **V19 – Een nieuwe set van een bekende opleiding.** Krijgt Open-ICT volgend jaar een template "1. Semester 1 Open Propedeuse (2027)", dan herkent geen set die naam, maar de doelen zijn de LEF-vaardigheden. Voorstel (volgt uit V18): dan geen nieuwe set, maar de template koppelen aan de set die alle doelen al herkent. Akkoord?
- [ ] **V20 – Automatisch of na bevestiging?** Maakt het dashboard de set meteen (en ziet de gebruiker hem op Beheer › Sets), of zet het hem klaar als voorstel dat de gebruiker met één klik aanneemt?
- [x] **V21 – "Nog niet op niveau": afkorting en plaats.** *Antwoord (2026-12-16):* voorstel overgenomen: `NON`, tussen In ontwikkeling en Op niveau (Portflow zet het direct onder Op niveau). Alternatief: `NNON`, of gelijk aan In ontwikkeling.
- [x] **V22 – Terugval en beoordelen.** *Antwoord (2026-12-16):* voorstel overgenomen: een onbekend niveau als eerste letter met `…` (F12), en bij beoordelen de niveaus van het verzoek zelf in plaats van die van de set.

## Logboek

- 2026-12-15 – spec aangemaakt (status `idee`); leeruitkomsten van het afstuderen vastgelegd in `docs/leeruitkomsten-afstuderen.md`.
- 2026-12-15 – keuzes van de gebruiker verwerkt: meegeleverde en aanpasbare sets, niet-herkende doelen bij het bewerken van een set, tabelblok per set met titel, filter op set. Nieuwe open vragen V9–V12.
- 2026-12-15 – V9 (huidige herkenning), V10 (toetsprogramma alleen Open-ICT, semester 1–7) en V12 (eigen beheerpagina) beantwoord.
- 2026-12-15 – V1, V4, V5 en V11 beantwoord, V2 voorlopig (namen als Open-ICT). Niveaus van afstuderen bekeken in Portflow: vier in plaats van drie. Nieuw: standaardset (F5a), niveaus per set (F5b), herkenning van templates; nieuwe open vragen V13 en V14.
- 2026-12-15 – V14 beantwoord: afgekort, per peilmoment; weergave vastgelegd in voortgangsregels.md. Nieuwe open vraag V15.
- 2026-12-15 – V15 beantwoord: bij verschil tussen de examinatoren beide niveaus tonen.
- 2026-12-15 – ontwerpen gemaakt (design/01–04), V2 en V13 beantwoord, meegeleverde sets vastgelegd in `docs/sets-van-vaardigheden.md`. Weergave, niveaus en toetsprogramma zijn eigenschappen van een set geworden (F2, F8). Status `in bouw`.
- 2026-12-15 – gebouwd: F1–F8 en een deel van F9 (zie de stand bij F9). Nieuwe module `skill_sets.py`; het ophalen bewaart de doelnaam bij elke evaluatie en de templates en doelnamen per student, zodat een gewijzigde set zonder nieuw ophalen doorwerkt. Instellen van de set in de studentenlijst en de rest van F9 nog niet. Status blijft `in bouw`.
- 2026-12-16 – V2 beantwoord: Software Development heeft zeven eigen doelen (vier vermogens, drie beroepstaken) in semester 3 en 4; de set is aangepast in `docs/sets-van-vaardigheden.md` (nieuwe tabel Eigen vaardigheden). Nieuwe open vraag V16. Rest van F9 gebouwd: evaluatiepagina, versturen, AI-overzicht, export, beoordeelde verzoeken, zelfassessment en bewijsstukken per set. De collecties van de SD-collega zijn niet bekeken (Portflow-token verlopen); de doelnamen kwamen van de gebruiker. Status blijft `in bouw` tot versturen bij een afstudeerder en een SD-student met echte gegevens is gecontroleerd.
- 2026-12-16 – Bij F3 toegevoegd: een doelnaam die nieuw herkend wordt, laat de studenten met dat doel opnieuw volledig ophalen (een SD-student werd anders overgeslagen omdat zijn portfolio niet veranderd was). De SD-templates `SD Semester 3 (2026)` en `SD Semester 4 (2026 sept)` gevonden in de opgehaalde gegevens en bij de set gezet (V13, deels).
- 2026-12-16 – V16 nagekeken in het gedeelde SD-portfolio (alleen lezen): bijnamen LU1–LU7, geen beschrijvingen, nog geen evaluaties, dus geen niveaus te zien. Vastgelegd bij V16.
- 2026-12-16 – V16 deels beantwoord: codes van Software Development worden LU1–LU7 (bijnamen in Portflow); bestaande sets worden eenmalig omgezet. Teksten van de afstudeervermogens alleen bij een set met een plek per peilmoment.
- 2026-12-16 – Bij F5: een student die deze versie nog niet volledig ophaalde, of die een oudere versie op dezelfde database sindsdien ophaalde, wordt volledig opgehaald (nieuw veld `students.seen_at`). Aanleiding: een afstudeerder kreeg zijn set niet, omdat de geïnstalleerde oude versie hem ophaalde zonder templates en doelen. F10 (nieuwe set uit een onbekende template) toegevoegd op verzoek van de gebruiker, met open vragen V17–V20; nog niet gebouwd.
- 2026-12-16 – F11 toegevoegd en gebouwd op verzoek van de gebruiker: kolom Set op Beheer › Studenten, via het tandwielmenu, standaard uit.
- 2026-12-16 – F12 toegevoegd na een melding van de gebruiker ("Nog niet op niveau" voluit in de cel): Portflow heeft per afstudeerverzoek een eigen niveauset. Voorstel met open vragen V21–V22; nog niet gebouwd. Bevinding vastgelegd in `docs/leeruitkomsten-afstuderen.md`.
- 2026-12-16 – V21–V22 beantwoord (voorstellen overgenomen) en F12 gebouwd: `skill_sets.short_level` (terugval `N…`, op één plek voor cel en tijdlijn), "Nog niet op niveau = NON" in de meegeleverde set en eenmalig in bestaande dashboards (concepten schuiven mee), niveaus per open verzoek bewaard (tabel `request_levels`) en het beoordelingsformulier biedt alleen die. Tests bijgewerkt en toegevoegd; alle 1335 tests slagen. In de browser: de afstudeerders tonen `NON`. Het formulier met de afstudeerniveaus van een verzoek is alleen in tests gecontroleerd (geen open afstudeerverzoek).
- 2026-12-16 – F13 op verzoek van de gebruiker ("robuust bij alle schalen"): alle schalen in de 51 gedeelde portfolio's verzameld (geen API voor een lijst; 9 schalen) en elke schaal door ophalen, cel, formulier, concept en versturen gehaald. Bij een Open-ICT-student liep het formulier vast op elke schaal met namen en op `1`–`5`; opgelost (`for_request`, `order_levels`, `known_abbreviations`). Tests per schaal en per pagina; alle 1340 tests slagen. In de proefdata staan de afwijkende schalen alleen in eerdere semesters.
- 2026-12-16 – [Spec 081](../081-herkennen-per-doel/spec.md) (idee) stelt voor het herkennen (F3, F5, F9) los te maken van de set: herkennen per doel met een catalogus van vaardigheden, de set alleen als weergave.
- 2026-12-16 – Op verzoek van de gebruiker staat de code van deze spec (F1–F13 en wat ermee samenhangt) op de branch `feature/076-sets-van-vaardigheden` en niet meer op main; alleen de spec en de docs blijven op main. Main kreeg één commit die de code terugzet naar de stand zonder sets, met spec 077, 078 en 079 (zonder F1, F2) erbij.
