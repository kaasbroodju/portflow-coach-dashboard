# 079 – Lege velden aanvullen uit Portflow

**Status:** idee <!-- idee | uitgewerkt | in bouw | klaar -->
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

- [ ] **F1** – **Semester uit de template.** Is het semester van een student leeg, dan leidt het dashboard het af uit de templates die de student **in de huidige semesterperiode** importeerde (vanaf twee weken vóór het begin, zodat een import eind augustus meetelt):
  - Open-ICT-template: het **nummer vooraan** ("3. Semester 1 Open Projecten" → 3; het woord "Semester 1" telt binnen de fase en wordt niet gebruikt);
  - afstudeertemplate ("Afstuderen 25-26", "Afstuderen - 4e jaar IICT") → 8;
  - andere templates (TBK, SD, Feedback aanvragen, Open-ICT-Vaardigheden, …) geven geen semester.
  Geven die templates verschillende semesters, of is er in deze periode geen, dan blijft het veld leeg. De regel welke template bij welk semester hoort, komt op één plek in `docs/` (bij het bouwen).
  - *Acceptatie:* student zonder semester die op 3 september "5. Semester 1 Open Innovatie" importeerde → semester 5. Student met alleen "2. Semester 2 Open Propedeuse" uit februari → blijft leeg. Student met "3. …" en "4. …" op dezelfde dag → blijft leeg. Student met semester 3 en template "7. …" → blijft 3.
- [ ] **F2** – **Invulling volgt.** Vult F1 het semester, dan geldt de bestaande regel voor de invulling ([spec 025](../025-invulling-en-stage/spec.md), F1: semester 3 of 4 → Open projecten, 8 → Afstuderen, alleen als de invulling leeg is).
  - *Acceptatie:* student zonder semester en invulling met template "3. Semester 1 Open Projecten" uit deze periode → semester 3 en invulling Open projecten.
- [ ] **F3** – **Coach uit de evaluaties.** Heeft een student geen coach, dan wordt dat de beoordelaar die **in de huidige semesterperiode** de meeste beoordeelde evaluaties gaf op PL, BD, SW, FO, PH en RE. Uitgesloten beoordelaars (spec 019, F12) tellen niet mee. Bij gelijke aantallen telt de laatste beoordeling. Staat de persoon nog niet bij Coaches, dan is hij er door spec 019, F11 al bij gezet.
  - *Acceptatie:* student zonder coach, dit semester vier evaluaties op SW en RE door A en één door B → coach A. Student met coach C → blijft C.
- [ ] **F4** – **Gildemeester (en gilde) uit de evaluaties.** Heeft een student geen gildemeester, dan wordt dat de beoordelaar die in de huidige semesterperiode de meeste beoordeelde evaluaties gaf op OC, KO, JKO en KPM (zelfde regels als F3). Omdat de gildemeester bij een gilde van de student hoort:
  - student met **één gilde zonder gildemeester** → de persoon wordt daar gildemeester;
  - student met **meer gildes** → de persoon wordt gildemeester bij het gilde dat hij zelf heeft (bij Gildemeesters); heeft hij geen van die gildes, dan niets;
  - student **zonder gilde** en de persoon heeft **precies één gilde** → de student krijgt dat gilde met deze gildemeester;
  - student zonder gilde en de persoon heeft geen of meer gildes → niets (zie V3).
  - *Acceptatie:* student zonder gilde, dit semester OC en KPM beoordeeld door D, en D is bij Gildemeesters alleen gildemeester van BIT → gilde BIT met gildemeester D.
- [ ] **F5** – **Wanneer.** Aan het eind van **elke ophaalronde** voor de studenten in die ronde, dus ook in de ronde na een nieuwe versie (spec 077, alle studenten, ook de verborgen) en in de eerste ronde bij een nieuwe gebruiker (spec 019). Zo krijgt een nieuwe student het meteen, en vult het zich aan in de loop van het semester (zie V4).
  - *Acceptatie:* na de ronde voor een nieuwe versie heeft een verborgen student zonder semester met template "7. Semester 3 Open Innovatie" van deze periode semester 7.
- [ ] **F6** – **Eenmaal per veld.** Het dashboard vult een veld van een student hoogstens één keer. Maakt de gebruiker het daarna leeg, dan blijft het leeg (zie V4).
  - *Acceptatie:* coach automatisch ingevuld, gebruiker maakt hem leeg → na de volgende ronde nog steeds leeg.

### Buiten scope

- Een ingevuld veld aanpassen, ook als Portflow iets anders zegt.
- Invulling Stage of Open innovatieproject: beide groepen importeren dezelfde template "Open Innovatie" (in de echte gegevens: 8 stagestudenten en 1 open innovatieproject), dus niet af te leiden.
- Project, tribe, rol, studentnummer en e-mail: niet in Portflow (zie *Onderzoek*).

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

## Schermen

Geen nieuw scherm. Wat is aangevuld, zie V5.

## Data

- **Bron:** wat de ophaalronde al ophaalt: templates (`GET /portfolios/{id}/collections`, `last_import`) en evaluaties met beoordelaar. Geen nieuwe aanroepen (behalve bij V6).
- **Bewaard:** semester, invulling, coach, gilde en gildemeester in de bestaande velden; per student welke velden al eens automatisch zijn ingevuld (F6).
- **Verversen:** bij elke ophaalronde (F5).
- **Privacy:** geen nieuwe gegevens buiten het dashboard; bij V6 een profielfoto per student in de lokale database.

## Technische eisen

- De regels (template → semester, beoordelaar → coach/gildemeester) staan op één plek in de code, met tests.
- Bij een student die in de ronde niet volledig is opgehaald (ongewijzigd, spec 047) gebruikt het dashboard de templates en evaluaties die al bewaard zijn.

## Open vragen

- [ ] **V1 – Set opslaan?** Je vroeg ook de set op te slaan als die leeg is. Een lege set betekent nu "automatisch": de set volgt de nieuwste template (spec 076, F5), en de kolom Set laat hem al zien. Opslaan zet hem vast, zodat hij bij een nieuwe template (bijvoorbeeld van semester 7 naar afstuderen) niet meer meeverandert. *Voorstel:* niet opslaan; automatisch laten.
- [ ] **V2 – Ook open verzoeken?** Als er nog geen beoordeling is: de persoon die de student dit semester om een beoordeling vroeg (open verzoek) als coach of gildemeester? *Voorstel:* ja, alleen als er geen beoordeelde evaluatie is.
- [ ] **V3 – Gildemeester zonder gilde.** Student zonder gilde, beoordelaar met geen of meer gildes: de gildemeester kan nu alleen bij een gilde staan. *Voorstel:* dan niets invullen. Een nieuwe gebruiker heeft nog geen gildes bij zijn gildemeesters, dus het gilde wordt pas ingevuld als de gebruiker die eenmaal bij Gildemeesters heeft gezet.
- [ ] **V4 – Elke ronde, of alleen de ronde na een nieuwe versie?** *Voorstel:* elke ronde (F5), met F6 zodat een veld dat de gebruiker leeg maakt leeg blijft.
- [ ] **V5 – Laten zien wat is aangevuld?** Bijvoorbeeld in Student bewerken een regel "Ingevuld uit Portflow op 16-12-2026" bij het veld, of een melding na de ronde ("4 studenten aangevuld"). *Voorstel:* de regel in Student bewerken, geen melding.
- [ ] **V6 – Profielfoto van studenten?** Portflow heeft bij elke student een profielfoto (of de standaardafbeelding). Ophalen en tonen in plaats van de initialen? Vraagt per student een extra aanroep en opslag van de foto. *Voorstel:* aparte spec, later.
- [ ] **V7 – Afwijking melden?** Een signaal als de template iets anders zegt dan het ingevulde semester (zoals de drie studenten hierboven)? *Voorstel:* niet in deze spec.

## Logboek

- 2026-12-16 – spec aangemaakt op verzoek van de gebruiker: semester, coach, gildemeester en gilde aanvullen bij de ronde na een nieuwe versie, en onderzoeken wat Portflow nog meer geeft. Onderzoek gedaan op de echte gegevens (alleen lezen, geen namen genoteerd).
