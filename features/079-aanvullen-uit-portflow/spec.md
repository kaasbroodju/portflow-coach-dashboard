# 079 – Lege velden aanvullen uit Portflow

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Code:** F3–F7 op main; F1 en F2 (semester en invulling uit templates) op de branch `feature/076-sets-van-vaardigheden`, omdat de templates door de code van spec 076 worden opgehaald.
**Laatst bijgewerkt:** 2026-12-16

## Doel

Als **coach** of **gildemeester** wil ik dat het dashboard lege velden van een student zelf invult met wat het uit Portflow kan afleiden (semester, coach, gildemeester, gilde), zodat ik bij de eerste start, of zonder alles via Beheer te koppelen, al een ingedeeld overzicht heb.

Het dashboard voegt studenten en beoordelaars al vanzelf toe ([spec 019](../019-eenvoudige-start/spec.md), F1–F3 en F11), maar zonder semester, coach, gildemeester of gilde. Die gegevens zitten deels al in wat het ophaalt: in de templates van de collecties ([spec 076](../076-sets-van-vaardigheden/spec.md)) en in wie de evaluaties beoordeelde. Het aanvullen hoort bij de volledige ronde na een nieuwe versie ([spec 077](../077-ophalen-na-nieuwe-versie/spec.md)), zodat ook bestaande studenten het meteen krijgen.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Voor beide hetzelfde.

## Betrokken begrippen

- Wie beoordeelt wat: coach de sociale en persoonsvormende vaardigheden (PL, BD, SW, FO, PH, RE), gildemeester de productvaardigheden (OC, KO, JKO, KPM): [vaardigheden-openict.md](../../docs/vaardigheden-openict.md#wie-beoordeelt-wat)
- Semester, invulling, coach, gilde, gildemeester van een student: [gegevensmodel.md](../../docs/gegevensmodel.md)
- Semesterperiode: [gegevensmodel.md](../../docs/gegevensmodel.md) (Instellingen)
- Templates van Open-ICT: [API §4.8](../../docs/portflow-API-reverse-engineer.md#48-get-portfoliosportfolio_idcollections--collecties-gevonden-2026-11-18)
- Beoordelaar uitsluiten: [spec 019](../019-eenvoudige-start/spec.md), F12

## Functionele eisen

Voor alle eisen geldt: het dashboard vult **alleen een leeg veld** en verandert nooit iets wat al is ingevuld.

- [x] **F1** – **Semester uit de template.** Is het semester van een student leeg, dan leidt het dashboard het af uit de templates die de student **in de huidige semesterperiode** importeerde (vanaf twee weken vóór het begin, zodat een import eind augustus meetelt):
  - Open-ICT-template: het **nummer vooraan** ("3. Semester 1 Open Projecten" → 3; het woord "Semester 1" telt binnen de fase en wordt niet gebruikt);
  - afstudeertemplate ("Afstuderen 25-26", "Afstuderen - 4e jaar IICT") → 8;
  - andere templates (TBK, SD, Feedback aanvragen, Open-ICT-Vaardigheden, …) geven geen semester.
  Geven die templates verschillende semesters, of is er in deze periode geen, dan blijft het veld leeg. De regel welke template bij welk semester hoort, staat in [gegevensmodel.md](../../docs/gegevensmodel.md#aanvullen-uit-portflow).
  - *Acceptatie:* student zonder semester die op 3 september "5. Semester 1 Open Innovatie" importeerde → semester 5. Student met alleen "2. Semester 2 Open Propedeuse" uit februari → blijft leeg. Student met "3. …" en "4. …" op dezelfde dag → blijft leeg. Student met semester 3 en template "7. …" → blijft 3.
- [ ] **F1a** – **Semester: voorstel na onderzoek (2026-12-16, niet gebouwd, zie V8–V11).** F1 klopt niet altijd, zie het onderzoek hieronder. Voorstel, in deze volgorde:
  1. **Sectie** met een semester in de naam, de bovenste sectie van het portfolio: "Semester 3" → 3; "Jaar 2 Semester 1", "Jaar 2 - semester 1", "Semester 1 jaar 3" → 2 × (jaar − 1) + semester; een getal 3 of hoger na "semester" telt als het semester zelf ("Jaar 2 Semester 4" → 4). Een sectie zonder semester ("jaar 2", "Software Development", "Oud") telt niet.
  2. **Template** van deze periode (F1), maar niet bij `7. Semester 3 Open Innovatie` (ook "2e ronde"): die kiezen studenten van semester 3 omdat er "Semester 3" in staat.
  3. **Geschiedenis als controle:** de laatste Open-ICT-template uit een eerdere periode plus het aantal periodes sindsdien. Zegt die iets anders dan stap 2, dan blijft het veld leeg.
  Alleen invullen bij één duidelijk antwoord; anders leeg laten (de gebruiker vult het zelf in).
  - *Acceptatie:* de casus hieronder (secties "Semester 3/2/1", template "Feedback aanvragen (Openbaar)") → 3. Student zonder sectie met alleen `7. Semester 3 Open Innovatie` uit deze periode → leeg. Student met `4. Semester 2 Open Projecten` nu en `2. Semester 2 Open Propedeuse` vorige periode → leeg (3 ≠ 4).
- [x] **F2** – **Invulling volgt.** Vult F1 het semester, dan geldt de bestaande regel voor de invulling ([spec 025](../025-invulling-en-stage/spec.md), F1: semester 3 of 4 → Open projecten, 8 → Afstuderen, alleen als de invulling leeg is).
  - *Acceptatie:* student zonder semester en invulling met template "3. Semester 1 Open Projecten" uit deze periode → semester 3 en invulling Open projecten.
- [x] **F3** – **Coach uit de evaluaties.** Heeft een student geen coach, dan wordt dat de beoordelaar die **in de huidige semesterperiode** de meeste beoordeelde evaluaties gaf op PL, BD, SW, FO, PH en RE. Uitgesloten beoordelaars (spec 019, F12) tellen niet mee. Bij gelijke aantallen telt de laatste beoordeling. Staat de persoon nog niet bij Coaches, dan is hij er door spec 019, F11 al bij gezet.
  - *Acceptatie:* student zonder coach, dit semester vier evaluaties op SW en RE door A en één door B → coach A. Student met coach C → blijft C.
- [x] **F3a** – **Open verzoeken als het nog niet beoordeeld is.** Heeft niemand dit semester de vaardigheden van F3 (of F4) beoordeeld, dan telt wie de student in deze periode om een beoordeling op die vaardigheden vroeg in een verzoek dat nog openstaat (V2).
  - *Acceptatie:* student zonder gildemeester, zonder beoordeling op OC–KPM, met een open verzoek op KO aan E → gildemeester E (volgens de regels van F4).
- [x] **F4** – **Gildemeester (en gilde) uit de evaluaties.** Heeft een student geen gildemeester, dan wordt dat de beoordelaar die in de huidige semesterperiode de meeste beoordeelde evaluaties gaf op OC, KO, JKO en KPM (zelfde regels als F3). Omdat de gildemeester bij een gilde van de student hoort:
  - student met **één gilde zonder gildemeester** → de persoon wordt daar gildemeester;
  - student met **meer gildes** → de persoon wordt gildemeester bij het gilde dat hij zelf heeft (bij Gildemeesters); heeft hij geen van die gildes, dan niets;
  - student **zonder gilde** en de persoon heeft **precies één gilde** → de student krijgt dat gilde met deze gildemeester;
  - student zonder gilde en de persoon heeft geen of meer gildes → niets (zie V3).
  - *Acceptatie:* student zonder gilde, dit semester OC en KPM beoordeeld door D, en D is bij Gildemeesters alleen gildemeester van BIT → gilde BIT met gildemeester D.
- [x] **F5** – **Wanneer.** Aan het eind van **elke ophaalronde** voor de studenten in die ronde, dus ook in de ronde na een nieuwe versie (spec 077, alle studenten, ook de verborgen) en in de eerste ronde bij een nieuwe gebruiker (spec 019). Zo krijgt een nieuwe student het meteen, en vult het zich aan in de loop van het semester (zie V4).
  - *Acceptatie:* na de ronde voor een nieuwe versie heeft een verborgen student zonder semester met template "7. Semester 3 Open Innovatie" van deze periode semester 7.
- [x] **F6** – **Eenmaal per veld.** Het dashboard vult een veld van een student hoogstens één keer. Maakt de gebruiker het daarna leeg, dan blijft het leeg (zie V4).
  - *Acceptatie:* coach automatisch ingevuld, gebruiker maakt hem leeg → na de volgende ronde nog steeds leeg.

- [x] **F7** – **Laten zien.** In Student bewerken staat onder een veld dat het dashboard invulde een regel "Ingevuld uit Portflow op ⟨datum⟩" (V5). Geen melding na de ronde.
  - *Acceptatie:* na het aanvullen van de coach staat in Student bewerken onder Coach "Ingevuld uit Portflow op 16-12-2026".

### Buiten scope

- Een ingevuld veld aanpassen, ook als Portflow iets anders zegt.
- Invulling Stage of Open innovatieproject: beide groepen importeren dezelfde template "Open Innovatie" (in de echte gegevens: 8 stagestudenten en 1 open innovatieproject), dus niet af te leiden.
- Project, tribe, rol, studentnummer en e-mail: niet in Portflow (zie *Onderzoek*).
- De set opslaan: een lege set blijft automatisch (V1).
- Profielfoto's van studenten (V6) en een signaal bij een afwijkend semester (V7).

## Onderzoek: wat kan nog meer uit Portflow? (2026-12-16)

Bekeken met alleen lezende aanroepen op de 51 gedeelde portfolio's van de gebruiker en de opgeslagen gegevens. Er zijn geen namen genoteerd.

| Gegeven | In Portflow? | Bruikbaar? |
|---|---|---|
| Semester | Nummer vooraan in de Open-ICT-template, en afstuderen | **Ja** (F1). Bij ingevulde studenten klopt het bij 27, wijkt het af bij 6; 8 zonder semester zouden er een krijgen |
| Coach | Beoordelaar van PL, BD, SW, FO, PH, RE | **Ja** (F3). Bij 32 van 32 studenten met coach was hij de grootste beoordelaar |
| Gildemeester | Beoordelaar van OC, KO, JKO, KPM | **Ja** (F4). Bij 23 van 26 studenten met gildemeester was hij de grootste beoordelaar |
| Wie gevraagd is, nog zonder beoordeling | Open verzoeken (`open_reviewers`) | Mogelijk als aanvulling op F3/F4 (V2): 4 extra studenten voor gildemeester, 0 voor coach |
| Invulling | Template "Open Projecten", "Open Innovatie", "Afstuderen" | Alleen via het semester (F2); Open Innovatie geldt ook voor stage |
| Profielfoto student | `user.profile_picture_url` bij alle 51 | Mogelijk, in plaats van initialen (V6) |
| Voornaamwoorden | `user.pronouns`, `custom_pronouns` | Bij niemand ingevuld |
| Studentnummer, e-mail | Niet (`lms_id` is het Canvas-nummer) | Nee |
| Project, tribe | Geen veld; collecties hebben een Canvas-`section_id` zonder naam (28 verschillende) | Nee |
| Startdatum | `imported_at` van de template | Nee: studenten importeren vaak weken later |
| Gilde uit de doelen | Beroepstaken als doel ("Software Realiseren", wisselend geschreven) | Nee, te onbetrouwbaar; gilde via de gildemeester (F4) |

Opvallend: 3 studenten met semester 3 importeerden "7. Semester 3 Open Innovatie", vermoedelijk een vergissing door "Semester 3" in de naam. Met F1 blijft hun semester 3, omdat het ingevuld is (V7).

## Onderzoek: semester bij een publieke en een privécollectie (2026-12-16)

Aanleiding: een student met per semester een publieke en een privécollectie. Een template is per portfolio maar één keer te importeren, dus in semester 3 importeerde ze "Feedback aanvragen (Openbaar)" en maakte de tweede collectie zelf. F1 vindt dan geen semester. Ze heeft haar collecties wel in **secties** gezet: "Semester 3", "Semester 2", "Semester 1" (`GET /portfolios/{id}/sections`, [API §4.8](../../docs/portflow-API-reverse-engineer.md#48-get-portfoliosportfolio_idcollections--collecties-gevonden-2026-11-18)).

Onderzocht in alle 51 gedeelde portfolio's (alleen lezen), vergeleken met de 39 semesters die de gebruiker zelf invulde:

| Bron | Goed | Fout | Geen antwoord |
|---|---|---|---|
| F1: nummer vooraan van de template van deze periode (zoals gebouwd) | 27 | **7** | 5 |
| "Semester X" uit de templatenaam | 3 | 30 | 6 |
| Sectienaam (11 van de 51 studenten hebben secties) | 6 | 0 | 33 |
| Laatste eerdere template plus verstreken periodes | 17 | 4 | 18 |
| Eerste evaluatie in Portflow | niet bruikbaar: vrijwel iedereen begon eind 2025 met Portflow | | |
| Voorstel F1a (sectie, template behalve "7.", geschiedenis als controle) | 27 | **0** | 12 |

Bevindingen:
- **De fouten van F1** komen vooral van `7. Semester 3 Open Innovatie`: drie studenten van semester 3 importeerden die (F1 vulde 7 in), en ook een stagiair van semester 6 en een student van semester 5. Verder twee studenten met een "2e ronde"-template van één semester verder (4 in plaats van 3), van wie één de collectie "Semester 3 Prive" noemde.
- **Collectienamen** ("Feedback aanvragen (Privé) S3", "Semester 3 Open ICT, prive", "J1S2") zijn vrij gekozen en even dubbelzinnig als "Semester X" in de templatenaam; niet gebruiken.
- **Doelen in de collectie** (`goals_count`) zeggen niets over het semester: de tien LEF-vaardigheden staan in elke semestercollectie.
- Wie de constructie "publiek + privé" gebruikt, heeft vaak secties per semester; drie van de zes studenten met een bruikbare sectienaam hadden die constructie.

## Schermen

Geen nieuw scherm. In Student bewerken staat onder een aangevuld veld een regel (F7).

## Data

- **Bron:** wat de ophaalronde al ophaalt: templates (`GET /portfolios/{id}/collections`, `last_import`) en evaluaties met beoordelaar. Geen nieuwe aanroepen (behalve bij V6).
- **Bewaard:** semester, invulling, coach, gilde en gildemeester in de bestaande velden; per student welke velden al eens automatisch zijn ingevuld (F6).
- **Verversen:** bij elke ophaalronde (F5).
- **Privacy:** geen nieuwe gegevens buiten het dashboard; bij V6 een profielfoto per student in de lokale database.

## Technische eisen

- De regels (template → semester, beoordelaar → coach/gildemeester) staan op één plek in de code, met tests.
- Bij een student die in de ronde niet volledig is opgehaald (ongewijzigd, spec 047) gebruikt het dashboard de templates en evaluaties die al bewaard zijn.

## Open vragen

- [x] **V1 – Set opslaan?** Je vroeg ook de set op te slaan als die leeg is. Een lege set betekent nu "automatisch": de set volgt de nieuwste template (spec 076, F5), en de kolom Set laat hem al zien. Opslaan zet hem vast, zodat hij bij een nieuwe template (bijvoorbeeld van semester 7 naar afstuderen) niet meer meeverandert. *Antwoord (2026-12-16):* niet opslaan; automatisch laten.
- [x] **V2 – Ook open verzoeken?** Als er nog geen beoordeling is: de persoon die de student dit semester om een beoordeling vroeg (open verzoek) als coach of gildemeester? *Antwoord (2026-12-16):* ja, alleen als er geen beoordeelde evaluatie is (F3a).
- [x] **V3 – Gildemeester zonder gilde.** Student zonder gilde, beoordelaar met geen of meer gildes: de gildemeester kan nu alleen bij een gilde staan. *Antwoord (2026-12-16):* dan niets invullen. Een nieuwe gebruiker heeft nog geen gildes bij zijn gildemeesters, dus het gilde wordt pas ingevuld als de gebruiker die eenmaal bij Gildemeesters heeft gezet.
- [x] **V4 – Elke ronde, of alleen de ronde na een nieuwe versie?** *Antwoord (2026-12-16):* elke ronde (F5), met F6 zodat een veld dat de gebruiker leeg maakt leeg blijft.
- [x] **V5 – Laten zien wat is aangevuld?** Bijvoorbeeld in Student bewerken een regel "Ingevuld uit Portflow op 16-12-2026" bij het veld, of een melding na de ronde ("4 studenten aangevuld"). *Antwoord (2026-12-16):* de regel in Student bewerken, geen melding (F7).
- [x] **V6 – Profielfoto van studenten?** Portflow heeft bij elke student een profielfoto (of de standaardafbeelding). Ophalen en tonen in plaats van de initialen? Vraagt per student een extra aanroep en opslag van de foto. *Antwoord (2026-12-16):* aparte spec, later.
- [x] **V7 – Afwijking melden?** Een signaal als de template iets anders zegt dan het ingevulde semester (zoals de drie studenten hierboven)? *Antwoord (2026-12-16):* niet in deze spec.

- [ ] **V8 – Sectienaam als eerste bron?** Secties zijn vrij te benoemen, maar de zes die een semester noemden, klopten alle zes. *Voorstel:* ja, vóór de template (F1a, stap 1).
- [ ] **V9 – "7. Semester 3 Open Innovatie" niet meer gebruiken?** Gaf 5 van de 7 fouten. Alleen invullen als de geschiedenis het bevestigt (vorige periode template 5 of 6)? *Voorstel:* ja.
- [ ] **V10 – Al ingevulde verkeerde semesters.** F1 is gebouwd en vult in de echte database bij de volgende ronde ook 7 in bij studenten van semester 3 die nog geen semester hebben. Die zijn herkenbaar (tabel `autofilled`, waarde nog ongewijzigd). *Voorstel:* bij het bouwen van F1a eenmalig de door F1 ingevulde waarden die F1a niet zou geven weer leegmaken, alleen als de gebruiker ze niet veranderde. Nog geen nieuwe versie uitbrengen met alleen F1.
- [ ] **V11 – Twijfelgevallen tonen?** Bij een tegenspraak blijft het veld leeg. Een suggestie in Student bewerken ("Portflow wijst op semester 3 of 7") helpt de gebruiker kiezen. *Voorstel:* niet in deze spec, eerst zien hoeveel er leeg blijven.

## Logboek

- 2026-12-16 – spec aangemaakt op verzoek van de gebruiker: semester, coach, gildemeester en gilde aanvullen bij de ronde na een nieuwe versie, en onderzoeken wat Portflow nog meer geeft. Onderzoek gedaan op de echte gegevens (alleen lezen, geen namen genoteerd).
- 2026-12-16 – V1–V7 beantwoord: alle voorstellen overgenomen. F3a (open verzoeken) en F7 (regel in Student bewerken) toegevoegd. Status uitgewerkt.
- 2026-12-16 – F1–F7 gebouwd (`dashboard/autofill.py`, tabel `autofilled`, aanroep aan het eind van elke ophaalronde, regel in Student bewerken); regels vastgelegd in gegevensmodel.md. 18 nieuwe tests; alle 1330 tests slagen. Op een kopie van de echte database: 38 velden aangevuld (8 semesters, 2 invullingen, 8 coaches, 14 gildemeesters waarvan 6 met gilde), een tweede keer 0. In de browser bekeken op die kopie. Status `in bouw` tot de ronde na een nieuwe versie het met echte gegevens heeft gedaan.
- 2026-12-16 – Na een melding van de gebruiker (student met een publieke en een privécollectie per semester; F1 vindt geen semester): secties en templates van alle 51 portfolio's onderzocht. F1 vulde 7 van de 34 vergelijkbare semesters verkeerd in, vooral door `7. Semester 3 Open Innovatie`. Voorstel F1a met V8–V11; nog niet gebouwd.
- 2026-12-16 – F1 en F2 van main gehaald: ze hangen af van de templates die spec 076 ophaalt, en die code staat nu op de branch `feature/076-sets-van-vaardigheden`. Coach en gildemeester invullen (F3–F7) blijven op main.
