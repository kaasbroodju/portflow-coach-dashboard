# 081 – Herkennen per doel

**Status:** uitgewerkt <!-- idee | uitgewerkt | in bouw | klaar -->
**Code:** bouwt voort op spec 076 en hoort daarom op de branch `feature/076-sets-van-vaardigheden`.
**Laatst bijgewerkt:** 2026-12-16

## Doel

Als **coach** of **gildemeester** wil ik de behaalde niveaus van een student altijd correct zien, in de tabellen en bij evaluaties, **welke Portflow-template de student ook koos**, zodat ik zijn ontwikkeling kan volgen zonder te weten hoe hij zijn portfolio heeft ingericht.

Studenten kiezen hun template zelf, importeren een template maar één keer, maken eigen collecties en doelen, en kiezen per evaluatie een niveauschaal ([voortgangsregels.md](../../docs/voortgangsregels.md#schalen)). Het dashboard herkent nu doelen via de **set van de student** ([spec 076](../076-sets-van-vaardigheden/spec.md), F3 en F5): één lens per student. Wat buiten die set valt, verdwijnt.

Gevonden 2026-12-16 (alleen lezen, 51 gedeelde portfolio's):
- Bij twee afstudeerders staan **336 evaluaties** op de tien LEF-vaardigheden uit semester 7 en eerder in de database, maar het dashboard toont ze niet: hun set is nu Afstuderen, en die kent alleen LU1–LU5.
- **176 doelnamen** herkent geen enkele set, in 36 portfolio's. Ongeveer 80 zijn HBO-i-beroepstaken in wisselende schrijfwijze ("Software Realiseren", "Beroepstaak - Software Realiseren", "software analyseren", "Gebruikers Interactie Realiseren", "software manage- controle"). "Semester roadmap" staat in minstens 18 portfolio's als eigen doel. De rest zijn eigen doelen ("Check-in", "Check-out", "Daily", "Semesterdoel", "Sprint review 30/10/2025").
- Evaluaties op die doelen haalt het dashboard **niet op**: het vraagt alleen de feedback op van doelen die een set kent (`portflow_fetch`, spec 076, F3).

### Waarom herkennen

Herkent het dashboard een doel als een bekende vaardigheid, dan:
1. staan dezelfde vaardigheden in dezelfde kolom;
2. krijgt de vaardigheid een herkenbare afkorting;
3. kan het beoordelingscriterium bij een evaluatie getoond worden;
4. kunnen de niveaus met hun eigen niveaubeschrijving bij een evaluatie getoond worden.

Herkennen **verrijkt**; het mag nooit iets **weglaten**.

### Grote lijn: drie lagen

1. **De evaluatie zoals Portflow haar geeft:** doelnaam, niveau, schaal, datum en beoordelaar. Altijd bewaard en altijd te zien.
2. **Herkenning per doel:** een **catalogus van vaardigheden** koppelt een doelnaam aan een bekende vaardigheid, los van de student. Herkend levert: code, naam, afkorting, criterium, niveaubeschrijvingen.
3. **De set als weergave:** welke vaardigheden de kolommen van de tabel zijn, in welke volgorde, hoe de cel eruitziet en welke voortgangsregels gelden (toetsprogramma). De set bepaalt niet meer wat herkend wordt.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Zien hetzelfde.

## Betrokken begrippen

- Doel (goal), feedback item, set van vaardigheden: [begrippen.md](../../docs/begrippen.md).
- Groepen vaardigheden in de catalogus:
  - de tien LEF-vaardigheden OC … RE, in de schrijfwijzen van Open-ICT, Duaal en HCAI ([vaardigheden-openict.md](../../docs/vaardigheden-openict.md), [sets-van-vaardigheden.md](../../docs/sets-van-vaardigheden.md));
  - de vijf vermogens LU1–LU5 van het afstuderen, ook voor afstudeerders van andere richtingen van het Instituut ICT ([leeruitkomsten-afstuderen.md](../../docs/leeruitkomsten-afstuderen.md));
  - de zeven vaardigheden van Software Development ([sets-van-vaardigheden.md](../../docs/sets-van-vaardigheden.md#eigen-vaardigheden));
  - de HBO-i-beroepstaken met hun volledige code, zoals `SW-RE` ([HBOi-beroepstaken.md](../../docs/HBOi-beroepstaken.md)).
- **Catalogus van vaardigheden** (menu: **Vaardigheden**), zie [begrippen.md](../../docs/begrippen.md) (V8).

## Functionele eisen

- [ ] **F1** – **Catalogus van vaardigheden.** Eén plek waar het dashboard doelnamen aan bekende vaardigheden koppelt, per groep (LEF, Afstuderen, Software Development, Beroepstaken; eigen groepen toe te voegen). Een vaardigheid heeft een code, naam, afkorting, de doelnamen waaronder Portflow hem kent, en waar bekend een criterium en niveaubeschrijvingen (LEF-teksten, indicatoren van de vermogens). Sets verwijzen naar vaardigheden uit de catalogus. Codes zijn uniek **binnen een groep**; het dashboard onderscheidt intern groep + code, in beeld staat alleen de code (V1).
  - *Acceptatie:* "Samenwerken", "samenwerken" en "SW" worden bij elke student herkend als SW uit de groep LEF.
- [ ] **F2** – **Herkennen per doel, los van de set.** Elk doel van elke student wordt met de hele catalogus herkend, niet alleen met de set van de student.
  - *Acceptatie:* een afstudeerder met evaluaties op "Samenwerken" uit semester 7 → die evaluaties zijn herkend als SW en te zien (F4).
- [ ] **F3** – **De set bepaalt de weergave.** De kolommen van een tabelblok blijven die van de set (spec 076, F6). Een herkende vaardigheid buiten de set staat niet als kolom in dat blok, maar wel op de studentpagina (F4) en bij evaluaties (F5). Dat geldt ook voor de geschiedenis uit een eerdere set (V2) en voor beroepstaken (V3).
  - *Acceptatie:* de afstudeerder van F2 staat in het blok Afstuderen met kolommen LU1–LU5; zijn SW-evaluaties staan daar niet als kolom.
- [ ] **F4** – **Studentpagina: alles.** Per groep een blok met de vaardigheden waarop de student evaluaties heeft: eerst de groep van zijn set, dan de andere groepen (zoals LEF bij een afstudeerder, Beroepstaken), en als laatste **Overige doelen**: doelen die niet herkend zijn, met de volledige doelnaam en het niveau als tekst (afgekort volgens [voortgangsregels.md](../../docs/voortgangsregels.md#schalen), volledig in de tooltip).
  - *Acceptatie:* een student met evaluaties op "Check-in" ziet een blok Overige doelen met "Check-in" en de niveaus.
- [ ] **F5** – **Evaluaties: elk doel van het verzoek.** Op de evaluatiepagina en in het zijpaneel staan alle doelen van het verzoek. Herkend: met naam, criterium en niveaubeschrijvingen (als de schaal van het verzoek past, spec 076, F13). Niet herkend: met de doelnaam en de niveaus van de schaal van het verzoek, zonder beschrijving.
  - *Acceptatie:* een verzoek op "Software Realiseren" en "Semester roadmap" toont beide doelen; Software Realiseren als `SW-RE` met naam, Semester roadmap met zijn eigen naam.
- [ ] **F6** – **Ook ophalen wat niet herkend is.** Het ophalen vraagt ook de feedback op van **alle** doelen die de catalogus niet kent, ook zonder bewijsstuk (V4). Ongewijzigde studenten slaat de ronde al over (spec 047).
  - *Acceptatie:* een evaluatie op "Check-out" komt na een ophaalronde in het dashboard.
- [ ] **F7** – **Beroepstaken herkennen** in de schrijfwijzen die voorkomen: laag en activiteit in beide volgordes en elke hoofdlettervorm, met of zonder "Beroepstaak - ", "Gebruikers Interactie" als Gebruikersinteractie, "Manage & Control" ook als "manage- controle". Getoond met de volledige code (`SW-RE`, nooit alleen `RE`). Een doel met een niveau in de naam ("Realiseren 1: Meewerken op operationeel niveau", "Analyseren 1") is voorlopig een overig doel (V6).
  - *Acceptatie:* "Beroepstaak - Gebruikersinteractie Analyseren", "Gebruikersinteractie analyseren" en "Gebruikers Interactie Analyseren" → `GI-AN`.
- [ ] **F8** – **Beheer › Vaardigheden.** Een nieuw beheerscherm, menu-item **Vaardigheden**, paginatitel **Catalogus van vaardigheden** (V5, V8). Per groep de vaardigheden met code, naam, afkorting en de doelnamen waaronder Portflow ze kent; de gebruiker voegt doelnamen en eigen groepen of vaardigheden toe, en ziet de doelnamen die niet herkend worden (wat nu bij Set bewerken staat, spec 076, F4, verhuist hierheen). Bij Beheer › Sets kiest de gebruiker de kolommen van een set uit de catalogus; templates, niveaus, weergave en toetsprogramma blijven bij de set.
  - *Acceptatie:* een doelnaam "Samen werken" toevoegen bij SW → na de volgende ophaalronde zijn evaluaties op "Samen werken" herkend als SW, bij elke student. De lijst niet-herkende doelen toont "Check-in" met het aantal portfolio's.
- [ ] **F9** – **Afstuderen ICT.** De groep vermogens en de meegeleverde set heten **Afstuderen ICT**: de vermogens gelden voor afstudeerders van alle richtingen van het Instituut ICT (V7). Een bestaand dashboard krijgt de nieuwe naam eenmalig, alleen als de gebruiker de set niet hernoemde.
  - *Acceptatie:* een nieuw dashboard toont het blok "Afstuderen ICT"; een dashboard met de set "Afstuderen Open-ICT" heet na de update "Afstuderen ICT"; een set die de gebruiker "Afstuderen 2027" noemde, houdt die naam.

### Buiten scope

- **Verwachte producten** zoals de semester-roadmap ("heeft de student dit semester een roadmap?"). Dat is geen vaardigheid maar een product, en het bewijsstuk kan onder elk doel staan ("Semester roadmap", "Roadmap", maar ook Reflecteren of Plannen). Herkennen op doelnaam is daar niet genoeg; het vraagt herkennen op de titel van het bewijsstuk. Aparte spec, na deze; eerst onderzoeken hoe betrouwbaar die titels zijn.
- Voortgangsregels (semester behaald) voor andere groepen dan LEF.
- Het semester afleiden ([spec 079](../079-aanvullen-uit-portflow/spec.md), F1a): voor het tonen van niveaus is het semester niet meer nodig.

## Schermen

Geen eigen ontwerp; de schermen volgen bestaande ontwerpen van [spec 076](../076-sets-van-vaardigheden/spec.md#schermen):

| Scherm | Volgt | Opmerking |
|---|---|---|
| Beheer › Vaardigheden (Catalogus van vaardigheden) | [`02-beheer-sets.png`](../076-sets-van-vaardigheden/design/02-beheer-sets.png), [`03-set-bewerken.png`](../076-sets-van-vaardigheden/design/03-set-bewerken.png) | Een kaart per groep met de vaardigheden en hun doelnamen; daaronder, in een eigen kaart, de niet-herkende doelnamen. Menu-item onder Beheer, na Sets |
| Beheer › Sets, set bewerken | [`03-set-bewerken.png`](../076-sets-van-vaardigheden/design/03-set-bewerken.png) | De vaardigheden kies je uit de catalogus in plaats van ze in te typen; de doelnamen en de kaart met niet-herkende doelen verhuizen naar Vaardigheden |
| Studentpagina | het huidige blok van de set | Eén blok per groep, Overige doelen als laatste, in dezelfde vorm |
| Evaluatiepagina en zijpaneel | de huidige vorm (spec 076, F9) | Niet-herkende doelen zonder beschrijving |

Gedrag dat niet uit een afbeelding blijkt:
- Een student zonder evaluaties op andere groepen ziet alleen het blok van zijn set, zoals nu.
- Lege toestand van Overige doelen: het blok staat er niet.

## Data

- **Bron:** Portflow API: doelen (§4.4: `name`, `evidence_count`, `goal_set`, `imported_goal`), feedback per doel (§4.5), resultaten van een verzoek (§4.14).
- **Benodigde velden:** zoals nu; per evaluatie de doelnaam (`evaluations.goal_name`, al opgeslagen).
- **Verversen:** bij elke ophaalronde.
- **Privacy:** niets nieuws; doelnamen van studenten blijven lokaal.

## Technische eisen

- Herkennen op één plek in de code: een evaluatie krijgt de code uit de catalogus, onafhankelijk van de set van de student (nu `skill_sets.assign_skills` met de set van de student).
- Codes zijn alleen uniek binnen een groep: `LU1`–`LU5` van het afstuderen en `LU1`–`LU7` van Software Development zijn verschillende vaardigheden, en `SW`/`RE` (LEF) mogen niet verward worden met beroepstaak `SW-RE` (V1).
- Meer doelen ophalen kost per doel een aanroep (V4).
- Bestaande sets en hun doelnamen gaan mee over naar de catalogus; wat de gebruiker bij Beheer › Sets instelde, blijft werken.

## Open vragen

- [x] **V1 – Codes binnen een groep.** Afstuderen LU5 (Vakbekwaamheid) en SD LU5 (Analyseren, ontwerpen en adviseren) hebben dezelfde code. *Voorstel:* intern groep + code, in beeld alleen de code (binnen een blok is de groep duidelijk). *Antwoord (2026-12-16):* akkoord: intern groep + code, in beeld alleen de code (F1).
- [x] **V2 – Geschiedenis uit een eerdere set in de tabel?** De LEF-evaluaties van een afstudeerder: alleen op de studentpagina, of ook in de overzichtstabel? *Voorstel:* alleen de studentpagina; de tabel volgt de set (F3). *Antwoord (2026-12-16):* akkoord: alleen de studentpagina; de tabel volgt de set (F3).
- [x] **V3 – Beroepstaken in de tabel?** *Voorstel:* niet als kolommen (25 mogelijk, per student andere); wel op de studentpagina en bij evaluaties. *Antwoord (2026-12-16):* akkoord: niet in de tabel; wel op de studentpagina en bij evaluaties (F3).
- [x] **V4 – Welke onbekende doelen ophalen?** Alle, of alleen met `evidence_count` > 0? Zonder bewijsstuk kan er wel een evaluatie zijn (te onderzoeken). *Voorstel:* alle; de ophaalronde slaat al ongewijzigde studenten over (spec 047). *Antwoord (2026-12-16):* akkoord: alle onbekende doelen (F6).
- [x] **V5 – Waar beheer je de catalogus?** Bij Beheer › Sets (per set de vaardigheden en doelnamen, zoals nu) of op een nieuw scherm Beheer › Vaardigheden, waar sets naar verwijzen? *Voorstel:* nieuw scherm voor de catalogus; Beheer › Sets kiest daaruit de kolommen. *Antwoord (2026-12-16):* akkoord: een eigen scherm voor de catalogus; Beheer › Sets kiest daaruit (F8).
- [x] **V6 – Niveau in de doelnaam.** Doelen als "Realiseren 1: Meewerken op operationeel niveau" en "Analyseren 1" dragen een niveau in de naam. Herkennen als beroepstaak met dat niveau, of als overig doel? *Voorstel:* eerst als overig doel; later beslissen. *Antwoord (2026-12-16):* akkoord: voorlopig een overig doel (F7).
- [x] **V7 – Afstuderen voor alle richtingen.** De vermogens gelden ook voor afstudeerders van andere richtingen van het Instituut ICT. Heet de groep (en de meegeleverde set) dan "Afstuderen ICT" in plaats van "Afstuderen Open-ICT"? *Voorstel:* ja; de bewijslast per richting staat al in `docs/leeruitkomsten-afstuderen.md`. *Antwoord (2026-12-16):* akkoord: de groep en de meegeleverde set heten Afstuderen ICT (F9).
- [x] **V8 – Naam van het begrip.** "Catalogus van vaardigheden" (in code `skill_catalog`), of een ander woord? *Antwoord (2026-12-16):* het menu-item heet **Vaardigheden**, de volledige naam is **Catalogus van vaardigheden** (F8).

## Logboek

- 2026-12-16 – spec aangemaakt (status `idee`) na een gesprek met de gebruiker: herkennen per doel in plaats van per set, de set als weergave. Onderzoek in 51 portfolio's: 336 onzichtbare LEF-evaluaties bij twee afstudeerders, 176 niet-herkende doelnamen, evaluaties op onbekende doelen worden niet opgehaald.
- 2026-12-16 – V1–V8 beantwoord (voorstellen overgenomen; V8: menu-item Vaardigheden, volledige naam Catalogus van vaardigheden). F8 uitgewerkt als Beheer › Vaardigheden, F9 (Afstuderen ICT) toegevoegd, schermen verwijzen naar de ontwerpen van spec 076. Status `uitgewerkt`; het begrip staat in `docs/begrippen.md`.
- 2026-12-16 – Te bouwen op de branch `feature/076-sets-van-vaardigheden` (spec 076 staat niet op main).
