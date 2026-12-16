# Leeruitkomsten afstuderen (Open-ICT)

> **Bron:** handreiking afstuderen Open-ICT, aangeleverd door de gebruiker op 2026-12-15.
> De teksten zijn letterlijk overgenomen; alleen de opmaak en de kopjes zijn toegevoegd. Taalfouten uit de bron staan onder [Opmerkingen bij de brontekst](#opmerkingen).

Studenten die afstuderen (semester 8) worden niet beoordeeld op de tien vaardigheden uit LEF ([vaardigheden-openict.md](vaardigheden-openict.md)), maar op **vijf vermogens**: de leeruitkomsten LU1 tot en met LU5. In Portflow staan ze als doel in het portfolio, bijvoorbeeld `LU1 - Onderzoekend vermogen` of `Afstuderen S8 LU1: …` ([API-document §4.8](portflow-API-reverse-engineer.md#48-get-portfoliosportfolio_idcollections--collecties-gevonden-2026-11-18)).

**Inhoud**

- [De vijf vermogens (overzicht)](#overzicht)
- [In Portflow: doelen, niveaus en peilmomenten](#portflow)
- [Leeruitkomsten](#leeruitkomsten)
- [Semesterleeruitkomst](#semesterleeruitkomst)
- Leeruitkomsten: [LU1](#lu1) · [LU2](#lu2) · [LU3](#lu3) · [LU4](#lu4) · [LU5](#lu5)
- [Vermogens en vaardigheden](#mapping)
- [Indicatoren](#indicatoren)
- [Bewijslast per afstudeerrichting](#bewijslast)
- [Opmerkingen bij de brontekst](#opmerkingen)

<a id="overzicht"></a>
## De vijf vermogens (overzicht)

Gebruik in het dashboard deze **codes** en deze **volgorde**.

| # | Code | Vermogen | Vaardigheden uit LEF (zie [mapping](#mapping)) |
|---|---|---|---|
| 1 | **LU1** | Onderzoekend vermogen | KO, JKO |
| 2 | **LU2** | Organiserend vermogen | PL, FO |
| 3 | **LU3** | Interactief vermogen | SW, BD |
| 4 | **LU4** | Zelflerend vermogen | PH, RE |
| 5 | **LU5** | Vakbekwaamheid | KPM, OC |

De bron beschrijft per vermogen één eindniveau, geen niveaus 1 tot en met 4 zoals LEF. In Portflow heeft een vermogen vier niveaus; zie hieronder.

<a id="portflow"></a>
## In Portflow: doelen, niveaus en peilmomenten

Waargenomen op 2026-12-15 in het portfolio van één afstudeerder (alleen lezen), en aangevuld door de gebruiker.

- **Template:** de student maakt de collectie aan met de template `Afstuderen 25-26` (in een eerdere steekproef ook `Afstuderen - 4e jaar IICT`, [API §4.8](portflow-API-reverse-engineer.md#48-get-portfoliosportfolio_idcollections--collecties-gevonden-2026-11-18)). Het portfolio had alleen de vijf LU-doelen, geen LEF-vaardigheden.
- **Doelnamen:** `LU1 - Onderzoekend vermogen`, `LU2 - Organiserend vermogen`, `LU3 - Interactief vermogen`, `LU4 - (Zelf)lerend vermogen`, `LU5 - Vakbekwaamheid`. Let op: LU4 heet in Portflow "(Zelf)lerend vermogen", in de bron "Zelflerend vermogen". Elders komt ook `Afstuderen S8 LU1: …` voor.
- **Niveaus:** vier, van laag naar hoog: **Gestart**, **In ontwikkeling**, **Op niveau**, **Boven niveau** (de `level_set` van elk LU-doel). Dit zijn geen getallen zoals bij LEF.
  *Aangevuld 2026-12-16 (alleen lezen, vier afstudeerders):* de niveauset hoort bij het **evaluatieverzoek**, niet vast bij het doel. Naast de vier hierboven kwamen voor: `Nog niet op niveau`, `Op niveau`, `Boven niveau` (in Portflow van hoog naar laag gegeven), en de LEF-schaal `Startniveau`, `1`–`4` of alleen `1`–`4`, soms bij dezelfde student en bij beide templates. Binnen één verzoek hebben alle vermogens dezelfde set.
- **Peilmomenten:** er zijn drie peilmomenten (1, 2 en 3). Het evaluatieverzoek heet naar het peilmoment ("Peilmoment 1"). Per peilmoment is er:
  - een **zelfevaluatie** door de student (rol `self`);
  - een **beoordeling door een examinator**;
  - eventueel een **tweede beoordeling** door de tweede examinator.
  
  De rol van een examinator in Portflow wisselt: zowel `assessor` als `teacher` kwam voor, en bij één peilmoment twee keer `assessor`.

<a id="leeruitkomsten"></a>
## Leeruitkomsten

Leeruitkomsten zijn de kennis en vaardigheden die je moet hebben na een studieperiode (NVAO, 2019), zoals een semester op het HBO. Het zijn meetbare resultaten van je leerprestaties, ofwel de competenties (eindkwalificaties). Leeruitkomsten verschillen van leerdoelen doordat ze breder zijn en over een langere periode gaan. Leerdoelen zijn vaak specifieker en gericht op individuele lessen. Het mooie van leeruitkomsten is dat ze flexibiliteit bieden: je moet laten zien dat je iets kunt, maar hoe je daar komt, is aan jou. Dit opent mogelijkheden om op verschillende momenten en manieren te bewijzen dat je de kennis, begrip en vaardigheden beheerst. Voor het afstudeersemester zijn de leeruitkomsten als volgt geformuleerd:

<a id="semesterleeruitkomst"></a>
## Semesterleeruitkomst

De student analyseert individueel een beroepssituatie waarin nog ruimte is voor eigen invulling en volgens een zelf gedefinieerde passende aanpak in samenwerking met de beroepsomgeving, ontwerpt en realiseert vanuit diens expertise ict-beroepsproducten, adviseert hierover, coördineert dit en levert dit op adequate manier op aan relevante stakeholders met veranderlijke en/of verschillende vereisten en prioriteiten. De student stemt de wenselijke oplossing voortdurend en systematisch af met een diversiteit aan stakeholders. De student weegt eigen en andermans normen af en past hier diens handelen op aan, en houdt bij elke stap rekening met de impact van (tussen)resultaten op organisatie en maatschappij.

<a id="lu1"></a>
## LU1 – Onderzoekend vermogen

Je analyseert een kwestie binnen een niet helemaal afgebakende praktijksituatie en je formuleert zelfstandig welk vraagstuk je gaat oplossen. Vanuit een nieuwsgierige en kritische houding verzamel je op grondige en gestructureerde wijze nieuwe, relevante en herleidbare informatie. Deze informatie gebruik je om onderbouwde keuzes te maken voor de oplossing van een complex/meervoudig praktijkvraagstuk. Je analyseert de verzamelde informatie over het vraagstuk en trekt op basis daarvan conclusies; deze conclusies leiden (in principe) tot een gewenste en impactvolle oplossing. Je toetst deze oplossing aan de praktijksituatie. Daarbij houd je rekening met de waarden en belangen van directe en indirecte stakeholders en je houdt rekening met de gevolgen voor ecologische, sociale en economische duurzaamheid op zowel de korte als de lange termijn.

<a id="lu2"></a>
## LU2 – Organiserend vermogen

Je maakt zelfstandig of samen met jouw team een planning voor een complex project. Dit doe je in overleg met relevante interne en externe stakeholders. Je ziet verbanden en afhankelijkheden binnen het project en je houdt daarom rekening met de volgorde van (deel)taken, de beschikbare tijd en middelen maar ook met ethiek, duurzaamheid, risico's (ook op lange termijn), wetten en regels en de verschillende belangen van mens en maatschappij. Je past de planning zo nodig aan wanneer er onverwachte gebeurtenissen zich voordoen, met het einddoel in gedachten. Daarbij verantwoord je de wijzigingen op een passende manier aan de relevante stakeholders en als er eventuele weerstand ontstaat, zoek je naar een gezamenlijke oplossing.

<a id="lu3"></a>
## LU3 – Interactief vermogen

Je werkt zelfstandig en ook in samenwerking met meerdere stakeholders doelgericht in complexe projecten. Je neemt initiatief en je werkt aan een gezamenlijke oplossing. Je anticipeert op mogelijke conflicten of misverstanden en je bespreekt deze op een constructieve manier. Je kunt in een gesprek verschillende belangen met elkaar verbinden en bij tegenstijdige belangen kom je tot een zo breed mogelijk gedragen oplossing. Je communiceert zowel mondeling als schriftelijk op passende wijze; je stemt je boodschap af op de stakeholders, rekening houdend met verschillen in de sociale en culturele normen en waarden van die stakeholders.

<a id="lu4"></a>
## LU4 – Zelflerend vermogen

Je neemt de regie over je eigen leer- en ontwikkelproces op basis van een duidelijk beeld van jouw toekomst in de ICT. Je onderneemt hiervoor tijdig de nodige stappen. Je bent je bewust van de technologische en maatschappelijke ontwikkelingen en handelt hiernaar vanuit een bewust ontwikkeld moreel kompas, gebaseerd op je normen en waarden. Je bent in staat om bestaande werkwijzen en ideeën op professionele wijze ter discussie te stellen en je onderbouwt jouw standpunten hierin. Je reflecteert doorlopend op en neemt verantwoordelijkheid voor de door jouw gemaakte keuzes. Je vraagt hiervoor input van zowel interne als externe stakeholders, zodat je jezelf continu kan blijven ontwikkelen, ook als dit afwijkt van eerder gestelde doelen.

<a id="lu5"></a>
## LU5 – Vakbekwaamheid

Je analyseert individueel een beroepssituatie waarin nog ruimte is voor eigen invulling en volgens een zelf gedefinieerde passende aanpak in samenwerking met de beroepsomgeving, ontwerpt en realiseert vanuit diens expertise ict-beroepsproducten, adviseert hierover, coördineert dit en levert dit op adequate manier op aan relevante stakeholders met veranderlijke en/of verschillende vereisten en prioriteiten.

Je stemt de wenselijke oplossing met vooraf opgestelde acceptatie- en kwaliteitscriteria voortdurend en systematisch, door het stellen van cruciale vragen, af met een diversiteit aan stakeholders. Je weegt eigen en andermans normen af en past hier diens handelen op aan, en houdt bij elke stap rekening met de impact van (tussen)resultaten op organisatie en maatschappij.

Er is een lijst met mogelijke [indicatoren](#indicatoren) opgesteld die je kunt gebruiken in je onderbouwing.

<a id="mapping"></a>
## Vermogens en vaardigheden

Je wordt tijdens je afstuderen beoordeeld op vijf vermogens (deze zie je dus ook terug in je portfolio) en niet meer op de tien vaardigheden, zoals je gewend was. Onderstaande tabel is een mapping tussen de vijf vermogens en de tien vaardigheden.

| Vermogen | Vaardigheden |
|---|---|
| Onderzoekend vermogen | Kritisch oordelen + Juiste kennis ontwikkelen |
| Organiserend vermogen | Plannen + Flexibel opstellen |
| Interactief vermogen | Samenwerken + Boodschap delen |
| Zelflerend vermogen | Pro-actief handelen + Reflecteren |
| Vakbekwaamheid | Kwalitatief product maken + Overzicht creëren |

Elke vaardigheid uit LEF hoort bij precies één vermogen. Let op: de paren volgen niet de drie LEF-categorieën. Organiserend vermogen combineert een sociale vaardigheid (PL) met een persoonsvormende (FO).

<a id="indicatoren"></a>
## Indicatoren

Mogelijke bewijsstukken per leeruitkomst.

### LU1 – Onderzoekend vermogen

Onderzoeksrapport, data-analyse, opzet en uitvoering van interviews/tests/enquêtes etc., samenvatting van bron(nen), scriptie, adviesrapport, paper, probleemanalyse, probleemomschrijving, probleemstelling, stakeholderanalyse, contextanalyse, requirement specificaties, requirement analyse, domein verkenning, antwoord(en) op de (hoofd)vragen, logische redeneerketens, transparant en betrouwbaar gebruik van bronnen, literatuuronderzoek, uitgewerkt theoretisch kader, correcte literatuurverwijzingen, gebruik/toepassing van één of meer (ict-)onderzoeksmethoden, aantoonbare validiteit en betrouwbaarheid, statische uitwerking en presentatie van data, research stories, learning stories, etc.

### LU2 – Organiserend vermogen

Planning, (waterval, agile), gannt/strokenplanning, sprintplanning, (mbv Jira, Azure) of MS-Projects), scrumboard, backlog (items), userstories, burn down chart, plan van aanpak, offerte, probleemverkenning, contextanalyse, inzicht in risicobeheer, risicomitigatie en resourceplanning, risicoanalyse, SWOTS, impactanalyse, logboek, verantwoordingsdocument, versiebeheer, urenverantwoording, financiële verantwoording, verantwoording van afwijkingen, projectevaluatie, ethische paragraaf, sprintretrospectives, toepassingen van SDG's binnen ICT, ect.

### LU3 – Interactief vermogen

Teamcontract, stakeholdersanalyse, rapporten, peerreviews, presentaties, demonstraties, sprintreviews, duidelijke (eigen) rolbeschrijving, aantoonbaar nakomen van afspraken, (peer)-feedback, conflicthantering, verslagen, rapporten, e-mails, brieven, posters, papers, blogs, vlogs instructiefilmpje, interviews, presentaties, (ook op conferenties) tweegesprekken, vergaderingen, stand-ups, adviesgesprekken, handleidingen, overdrachtsdocumenten, technische documentatie, etc.

### LU4 – Zelflerend vermogen

Reflectieverslag, zelfevaluatie, 360-graden feedback, peerreviews, feedbackgesprekken, zelftests,(vooraf) geformuleerde leerdoelen, verslag van slb-gesprekken, bewijs van proactieve houding en activiteiten ter oriëntatie op beroep, functioneringsverslag, beoordelingsverslag, taakverdeling, teamcontract, (het oppakken van) een leidersrol, POP's, honours-program, resultaten van extra-curriculaire activiteiten, ethische paragraaf, opstelling in ethische discussies/debatten, etc.

### LU5 – Vakbekwaamheid

Vakbekwaamheid is het vermogen om ICT-kennis en -vaardigheden toe te passen om praktijksituaties te analyseren, vraagstukken te achterhalen, passende oplossingen te ontwerpen en beroepsproducten te realiseren. Vanuit jouw vakinhoudelijke expertise draag je binnen een multidisciplinair team bij aan het begrijpen van de vraagstukken en het ontwikkelen en realiseren van beroepsproducten die passen bij de situatie waarin je werkt. Als vakbekwame ICT-professional lever je kwaliteit en werk je op een manier die past bij de professionele standaarden van het vakgebied. Je weet wat kwaliteit binnen jouw vakgebied betekent, neemt verantwoordelijkheid voor het behalen en borgen van die kwaliteit en stuurt waar nodig bij om deze te realiseren. Daarbij kun je omgaan met veranderende eisen, nieuwe inzichten en verschillende belangen, en pas je jouw aanpak en oplossingen hierop aan. Je neemt verantwoordelijkheid voor een zorgvuldige overdracht, zodat de ICT-oplossing duurzaam kan worden doorontwikkeld en toekomstbestendig blijft.

Voor LU5 geeft de bron geen lijst met bewijsstukken; die volgt per afstudeerrichting uit de [bewijslast](#bewijslast).

<a id="bewijslast"></a>
## Bewijslast per afstudeerrichting

Elke afstudeerrichting hoort bij een of meer beroepsrollen van Open-ICT. Codes en gildes van de beroepsrollen staan in [gildes-openict.md](gildes-openict.md).

| Afstudeerrichting | Beroepsrol(len) in de bron | Gilde(s) |
|---|---|---|
| [AI](#bewijslast-ai) | AI Engineer | AI |
| [BIM](#bewijslast-bim) | Business IT Engineer | BIT |
| [CSC](#bewijslast-csc) | Cyber Security Engineer, Cloud & Infra Engineer | CS, CI |
| [SD](#bewijslast-sd) | Back-end developer, Front-end developer, Game developer | BE, FE, GD |
| [TI](#bewijslast-ti) | Embedded Software Engineer | TI |

UI/UX (UX) heeft in de bron geen eigen afstudeerrichting.

<a id="bewijslast-ai"></a>
### Afstudeerrichting AI – beroepsrol AI Engineer

1. Portfolio toont aan dat student alle activiteiten (analyseren, adviseren, ontwerpen, realiseren, manage & control of de stappen uit bijv. CRISP-DM) in min of meerdere mate, maar passend bij de context/opdracht heeft ingezet om tot een AI-oplossing te komen.
2. Realisatie van een (werkend of prototype) beroepsproduct (of twee kleinere) behorend bij de afstudeerrichting. Denk hierbij aan een machine learning model (inclusief notebooks of code met de verschillende experimenten om tot een model te komen, notebooks of code waarin de data verzamelend en opgeschoond is en/of een dashboard of applicatie waarin het model gedeployed is) of een software oplossing waarin algoritmiek een belangrijk onderdeel vormt.
3. Passende samenhang tussen de verschillende producten die samen het beroepsproduct maken; d.w.z. samenhang tussen de producten die resulteren uit de toepassing van de activiteiten én samenhang tussen die producten en de diepgang/grondigheid die daarvoor wordt verwacht vanuit de context. Denk bijvoorbeeld aan samenhang tussen de deliverables van de stappen uit CRISP-DM of een ontwerp voor een oplossing die aansluit op de analyse of een realisatie van een product die aansluit op het ontwerp.
4. Verantwoording van de werkwijze en keuzes. Denk hierbij aan de keuze voor een datastructuur, ontwerp van de software, gebruik van de juiste libraries of algoritmes en het grondig testen van de oplossing.
5. Producten zijn op een professionele manier gerealiseerd. Denk hierbij aan code die goed overdraagbaar is (passende structuur, documentatie en tests) maar ook een professionele manier van het gebruik van tools zoals Git of de cloud.
6. Verantwoording (bijv. ethisch reflectie of reflectie op SDG's) om impact op organisatie en maatschappij helder en concreet te kunnen overdragen.

<a id="bewijslast-bim"></a>
### Afstudeerrichting BIM – beroepsrol Business IT Engineer

1. Portfolio toont aan dat student alle activiteiten (analyseren, adviseren, ontwerpen, realiseren, manage & control of de stappen uit bijv. CRISP-DM) in min of meerdere mate, maar passend bij de context/opdracht heeft ingezet om tot een BIM-oplossing te komen.
2. Realisatie van een (werkend of prototype) beroepsproduct (of twee kleinere) behorend bij de afstudeerrichting. Denk hierbij aan een verbeterd proces dat geïmplementeerd wordt in samenhang met de BPM lifecycle, een proof of concept van een bedrijfsbrede applicatie (CRM, ERP) of business intelligence dashboards.
3. Passende samenhang tussen de verschillende producten die samen het beroepsproduct maken; d.w.z. samenhang tussen de producten die resulteren uit de toepassing van de activiteiten én samenhang tussen die producten en de diepgang/grondigheid die daarvoor wordt verwacht vanuit de context. Denk bijvoorbeeld aan samenhang tussen de deliverables van de stappen uit CRISP-DM of een ontwerp voor een oplossing die aansluit op de analyse of een realisatie van een product die aansluit op het ontwerp.
4. Verantwoording van de werkwijze en keuzes. Denk hierbij bijvoorbeeld aan de keuze voor een veranderstrategie, ontwerp of selectie van de software, voorspellende analyse.
5. Producten zijn op een professionele manier gerealiseerd. Denk hierbij aan code die goed overdraagbaar is (passende structuur, documentatie en tests) maar ook een professionele manier van het gebruik van tools zoals Git of de cloud.
6. Verantwoording (bijv. ethisch reflectie of reflectie op SDGs) om impact op organisatie en maatschappij helder en concreet te kunnen overdragen.

<a id="bewijslast-csc"></a>
### Afstudeerrichting CSC – beroepsrol Cyber Security Engineer / Cloud & Infra Engineer

**Infrastructuur analyse:**
Analyse van (Cloud)infrastructuur gerelateerde incidenten, problemen en security-bedreigingen; of Uitvoering van een requirementsimpact- of gap-analyse voor een bestaande infrastructuur om kwaliteitseisen op te stellen.

**Infrastructuur ontwerpen:**
Functioneel en Technisch ontwerp van een (cloud)infrastructuur waarin rekening wordt gehouden met requirements met betrekking tot kwaliteitseisen zoals beschikbaarheid, performance, schaalbaarheid, security, privacy en duurzaamheid.

**Infrastructuur adviseren:**
Advies over de inrichting, het beheer of de migratie van een (cloud)infrastructuur, met onderbouwde keuzes op basis van (non)functionele requirements, gebruikte technologie, beheermethodes en informatiebeveiliging

**Infrastructuur realiseren:**
Het ontwikkelen en presenteren van een Proof of Concept (PoC) om het gegeven advies en ontwerp technisch te onderbouwen en de praktische uitvoerbaarheid aan te tonen.

<a id="bewijslast-sd"></a>
### Afstudeerrichting SD – beroepsrol Back-end developer / Front-end developer / Game developer

1. **Inzet van ICT-activiteiten passend bij de opdracht**
   Het portfolio toont aan dat de student de activiteiten analyseren, adviseren, ontwerpen, realiseren en manage & control in meer of mindere mate, maar passend bij de context en opdracht, heeft ingezet om tot een softwareoplossing of ander ICT-beroepsproduct te komen.
2. **Realisatie van een werkend of toetsbaar beroepsproduct**
   De student levert een werkend beroepsproduct, prototype of meerdere samenhangende deelproducten op die passen bij de afstudeerrichting Software Development. Denk hierbij aan een webapplicatie, backend/API, frontend, mobiele applicatie, integratie tussen systemen, technische migratie, uitbreiding op bestaande software, DevOps-inrichting of een ander softwarematig product dat waarde toevoegt voor de opdrachtgever.
3. **Passende samenhang tussen analyse, ontwerp, realisatie, proces en oplevering**
   Er is een logische samenhang tussen de verschillende producten die samen het beroepsproduct vormen. De analyse van het vraagstuk leidt tot passende requirements en kwaliteitscriteria; het ontwerp sluit daarop aan; de realisatie volgt herkenbaar uit het ontwerp; en de oplevering laat zien dat het product voldoet aan de gestelde doelen en bruikbaar is voor de opdrachtgever. Ook de gekozen werkwijze en procesmatige keuzes sluiten aan bij de context van de opdracht. De diepgang en grondigheid van deze producten en werkwijze passen bij de complexiteit van de opdracht en de professionele context.
4. **Verantwoording van werkwijze, proces en keuzes**
   De student verantwoordt belangrijke keuzes in het ontwikkelproces. Denk hierbij aan keuzes voor architectuur, frameworks, programmeertalen, libraries, datamodellen, API-ontwerp, securitymaatregelen, teststrategie, CI/CD-inrichting, gebruik van bestaande systemen of afwegingen tussen alternatieve oplossingsrichtingen. Daarnaast verantwoordt de student hoe die procesmatig te werk is gegaan: welke onderdelen van een professionele ontwikkelwerkwijze zijn ingezet, aangepast of juist weggelaten, waarom dit passend was bij de opdracht en hoe dit heeft bijgedragen aan een beter resultaat. Denk hierbij bijvoorbeeld aan iteratief werken, refinement, planning, reviews, feedbackmomenten, samenwerking met stakeholders, risicobeheersing, kwaliteitsbewaking en het omgaan met veranderende inzichten.
5. **Professionele realisatie, kwaliteitsborging en toepassing van vakkennis**
   Het beroepsproduct is op een professionele manier gerealiseerd. De bewijslast laat zien dat de student aandacht heeft besteed aan relevante kwaliteitsattributen uit ISO25010, passend bij de opdracht. Daarnaast legt de student een expliciete relatie tussen het uitgevoerde werk en de kennis, vaardigheden en methoden die in de opleiding zijn behandeld. Denk hierbij aan het toepassen van principes, technieken of werkwijzen op het gebied van softwareontwerp, architectuur, testen, security, requirements, DevOps, projectmatig of iteratief werken. De student laat zien hoe deze kennis in de stagecontext is toegepast, aangepast aan de praktijk of beargumenteerd niet toegepast.
6. **Adequate oplevering aan stakeholders**
   De student toont aan dat het product op een passende manier is opgeleverd aan relevante stakeholders. Denk hierbij aan een demo, acceptatietest, gebruikersdocumentatie, technische documentatie, installatie- of beheerinstructies, adviesrapport, overdrachtsdocument of presentatie waarin duidelijk wordt wat het product doet, hoe het gebruikt kan worden en welke vervolgstappen of beperkingen er zijn.
7. **Verantwoording van impact op organisatie en eventueel maatschappij**
   De student maakt helder welke impact het beroepsproduct heeft op de opdrachtgever, gebruikers en eventueel bredere maatschappelijke context. Denk hierbij aan de bijdrage aan efficiëntie, kwaliteit, gebruiksgemak, veiligheid, toegankelijkheid, privacy, duurzaamheid, ethiek of continuïteit van de organisatie. Waar relevant reflecteert de student op risico's, beperkingen en verantwoord gebruik van de oplossing.

<a id="bewijslast-ti"></a>
### Afstudeerrichting TI – beroepsrol Embedded Software Engineer

1. Portfolio toont aan dat student alle activiteiten (analyseren, adviseren, ontwerpen, realiseren, manage & control) in min of meerdere mate, maar passend bij de context/opdracht heeft ingezet om tot een TI-oplossing te komen.
2. Realisatie van een (werkend of prototype) beroepsproduct (of twee kleinere) behorend bij de afstudeerrichting. Denk hierbij aan een stuk software ten behoeve van de aansturing van hardware, een (PoC van een) hardware product (bijvoorbeeld in de vorm van een PCB) met bijbehorende software/firmware, of software waarin algoritmiek en optimalisatieprocessen, zoals memory management of andere vormen van performance optimalisaties, aan ten grondslag liggen.
3. Passende samenhang tussen de verschillende producten die samen het beroepsproduct maken; d.w.z. samenhang tussen de producten die resulteren uit de toepassing van de activiteiten én samenhang tussen die producten en de diepgang/grondigheid die daarvoor wordt verwacht vanuit de context. Denk bijvoorbeeld aan samenhang tussen de deliverables voortkomend uit het ontwerp voor een oplossing die aansluit op de analyse of een realisatie van een product die aansluit op het ontwerp.
4. Verantwoording van de werkwijze en keuzes. Denk hierbij bijvoorbeeld aan de keuzes voor gebruikte hardware, ontwerp van de software,
5. Producten zijn op een professionele manier gerealiseerd. Denk hierbij aan code die goed overdraagbaar is (passende structuur, documentatie, modellen en tests) maar ook een professionele manier van het gebruik van tools zoals Git of de cloud.
6. Verantwoording (bijv. ethisch reflectie of reflectie op SDGs) om impact op organisatie en maatschappij helder en concreet te kunnen overdragen.

<a id="opmerkingen"></a>
## Opmerkingen bij de brontekst

Letterlijk overgenomen, ook waar de bron een fout lijkt te bevatten:

- LU3: "tegenstijdige" (tegenstrijdige).
- Indicatoren LU1: "statische uitwerking en presentatie van data" (vermoedelijk: statistische).
- Indicatoren LU2: "gannt" (Gantt), "ect." (etc.) en een haakje te veel bij "(mbv Jira, Azure) of MS-Projects)".
- Bewijslast TI, punt 4 eindigt halverwege de zin ("ontwerp van de software,").
- LU5 begint met dezelfde tekst als de [semesterleeruitkomst](#semesterleeruitkomst), in de jij-vorm, met als toevoeging de acceptatie- en kwaliteitscriteria en "het stellen van cruciale vragen".
- De indicatoren van LU5 zijn een beschrijving, geen lijst met bewijsstukken.
- De relatie met **BOKSA** ([begrippen.md](begrippen.md)), dat ook vijf vermogens noemt, staat niet in de bron.
