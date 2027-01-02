# 087 – UX-review van alle schermen

**Status:** in bouw (rondes 1, 2 en 3 gebouwd, nog te bekijken door de gebruiker)
**Laatst bijgewerkt:** 2027-01-02

## Doel

Als **coach** wil ik dat elk scherm alleen toont wat ik nodig heb, zodat ik sneller zie wat ik moet doen.

Op verzoek van de gebruiker zijn alle schermen van de Rust-app ([spec 085](../085-rust-gpui/spec.md)) één keer beoordeeld met de skill `ux-laws`. Aanleiding: informatie staat er vaak dubbel of is overbodig.

## Uitgevoerde reviews

| Datum | Wat | Rapport |
|---|---|---|
| 2027-01-02 | Alle schermen van de Rust-app, met verzonnen gegevens | [rapport-2027-01-02.md](rapport-2027-01-02.md) (met wat niet bekeken is) |
| 2027-01-02 | Tien tips om de app rustiger en mooier te maken | [tips-2027-01-02.md](tips-2027-01-02.md) |

Een rapport is een advies. Een voorstel geldt pas als het hieronder als besluit staat.

## Besluiten

- **LEF-tekst pas na het kiezen van een niveau: blijft zo** (gebruiker, 2027-01-02). Het voorstel om de tekst al vóór het kiezen te tonen (rapport, "Eén evaluatie" punt 2 en top tien punt 7) gaat niet door. Coaches zijn dit gewend van de vorige applicatie, en LEF is een losstaande applicatie die vaak al openstaat. Zie [spec 055](../055-evaluatie-invullen/spec.md), F5.
- **Wachttijd in plaats van datum** (gebruiker, 2027-01-02): op Evaluaties heeft "hoeveel dagen geleden" de voorkeur boven de dag van indienen. Gebouwd als R2.
- **Ronde 1** (R1–R6): akkoord van de gebruiker, 2027-01-02.
- **Geen deadlines** (gebruiker, 2027-01-02): de opleiding kent geen deadlines, behalve het einde van het semester. Portflow kan een voorgestelde datum bewaren, maar die wordt niet gebruikt. De app toont hem dus niet.
- **Ronde 2** (R7–R10 en de tips): akkoord van de gebruiker, 2027-01-02, met ook ruimte voor tips van de review-agent om de app rustiger en mooier te maken.
- **Ronde 3** (R11–R17, uit de tips; gebruiker, 2027-01-02), met deze keuzes:
  - de pijltjes in de regel *Assessment* ("2 → 2") blijven, ook bij gelijke niveaus;
  - de weeknummers onder de weekgrafieken blijven: een semester is ongeveer 20 weken, en intern wordt er op getimed (bijvoorbeeld de semester roadmaps in week 3);
  - de gildekleuren blijven; alleen de knoppen op de beheerkaarten worden lichter.

- **De tellers in de zijbalk blijven terracotta** (gebruiker, 2027-01-02). Komt er ooit een andere kleur, dan denkt de gebruiker aan lichtblauw.
- **Wat in het dashboard staat, telt** (gebruiker, 2027-01-02): bij versturen vervangt het wat in Portflow staat. Zie R7.

## Functionele eisen

Alleen in de Rust-app; de Python-app blijft zoals hij is.

- [x] **R1 – Zelfassessment onder de juiste vaardigheid.** Op de studentpagina staat elk niveau in de regel *Assessment* recht onder de kolom van zijn vaardigheid, ook als er kolommen na de vaardigheden komen.
- [x] **R2 – Eén tijd per regel.** In lijsten met verzoeken staat één tijd; de datums staan in de tooltip.
  - Evaluaties en de studentpagina: "vandaag", "gisteren", "32 dagen geleden". Bij een beoordeelde evaluatie telt de dag van de beoordeling.
  - Feedback: hoe lang geleden het is gevraagd. De voorgestelde datum uit Portflow staat nergens in de app.
- [x] **R3 – Eerst wat op je wacht.** *Te beoordelen door mij* staat standaard bovenaan Evaluaties; een eigen volgorde ([spec 082](../082-onderdelen-volgorde-en-een-kolomrij/spec.md)) blijft gelden. De periode en de keuzelijst "wie" staan boven het eerste onderdeel waarvoor ze gelden. Op de studentpagina staan openstaande evaluaties bovenaan als ze er zijn; zonder blijft de kaart onder Voortgang.
- [x] **R4 – Geen dubbele kolommen.** In de voortgangstabellen staan Semester en Rol standaard uit: ze staan al bij de naam, of op de studentpagina boven de tabel. Project heeft standaard geen kolom als de tabel op project gegroepeerd is en op de studentpagina. Wat de gebruiker zelf koos, blijft gelden.
- [x] **R5 – Verwijderen valt op als verwijderen.** *Definitief verwijderen* heeft de waarschuwingsstijl in plaats van die van de hoofdknop.
- [x] **R6 – Minder uitleg, één datumnotatie.** Uitlegzinnen vervallen bij Jouw beoordeling, Jouw antwoord, Feedbackverzoeken, Projecten en Kolommen. Waar je iets in Portflow vindt, staat in de tooltip van de knop. Tooltips die alleen herhalen wat er staat, vervallen (badge bij Feedback, de Portflow-knop, tabbladen met een korte naam). Een datum is overal "1-9-2026"; "01-09-2026" typen mag ook.
- [x] **R7 – Een niveau weer uitzetten.** Een klik op het gekozen niveau haalt de keuze weg; de toelichting blijft staan. Een toelichting zonder niveau kan verstuurd worden, maar de samenvatting waarschuwt er wel voor: het kan ook een vergissing zijn (gebruiker, 2027-01-02; spec 074, F3).
  - Wat bij een vaardigheid in het dashboard staat, vervangt bij versturen het niveau én de toelichting in Portflow; is een van beide hier leeg, dan wordt het daar ook leeg. De samenvatting noemt wat er verdwijnt. *Overschrijven* staat aangevinkt; zonder vinkje blijft het veld in Portflow zoals het is.
  - Een vaardigheid of algemene toelichting die hier helemaal leeg is, wordt niet verstuurd en blijft in Portflow staan ([spec 073](../073-concept-naar-portflow/spec.md), F4).
- [x] **R8 – Versturen met twee knoppen.** Onder Jouw beoordeling staan **Indienen…** (hoofdknop) en **Als concept versturen…**, met daarnaast de link **Openen in Portflow**. Staat er een concept in Portflow, dan heet de link **Verder in Portflow**. "Bewerken in Portflow" vervalt. De samenvatting en de bevestiging vóór het versturen blijven ([spec 074](../074-naar-portflow/spec.md), F2–F6). Meldingen staan boven de knoppen. *Kopiëren* is een kleine link naast de naam van het tekstvak, ook bij Feedback.
- [x] **R9 – Rustige bovenbalk.** Is de verbinding goed, dan toont de statusknop alleen een groene stip en "Portflow"; anders de toestand, zoals "Verlopen sinds 14:05". Verversen staat op één regel met het moment: "14:32", "gisteren" of "31-12"; de hele tekst staat in de tooltip. De knoppen zijn zo breed als hun tekst. Het kruimelpad heeft één grootte (20 px), en vanaf een formulier onder Beheer brengt een klik op de ouder je terug naar de lijst.
- [x] **R10 – Mijn beoordelingen: waar je afweek.** Bovenaan staat "Anders dan gevraagd": één regel met aantallen (alleen wat voorkomt, percentages pas vanaf tien niveaus) en per vaardigheid het gevraagde en het gegeven niveau. Geen namen van studenten. De drie grote getallen en de tabel vervallen; het diagram blijft.
- [x] **R11 – Zachtere kleuren.** "-/-", één evaluatie en lege cellen hebben een lichtere achtergrond, zodat de "?" opvallen. De betekenis blijft gelijk.
- [x] **R12 – Minder lijnen.** In de voortgangstabel op Overzicht staan alleen lijnen rond de groepen, niet tussen studenten. De rij onder de muis licht op, ook in de Studentenlijst.
- [x] **R13 – De afgesproken maten.** Koppen en marges volgen [spec 002](../002-app-schil/spec.md), F20–F22: kop van een kaart 20 px, titel in een raster 18 px, subkop 16 px, binnenmarge 32 px opzij en 24 px tussen kaarten.
- [x] **R14 – Eén soort pijltjes.** Uitklappen en keuzelijsten hebben een dun lijnpijltje.
- [x] **R15 – Rustiger beoordelingsformulier.** Alleen het gekozen niveau heeft een kader; tekstvakken beginnen met drie regels; 32 px tussen vaardigheden.
- [x] **R16 – Maximale breedte.** Evaluaties, Feedback, Mijn beoordelingen en de studentpagina zijn hoogstens 1120 px breed, of zo breed als de voortgangstabel nodig heeft. Overzicht en Beheer houden de volle breedte.
- [x] **R17 – Gereedschap bij aanwijzen.** Een lege waarde in de tabellen is leeg in plaats van "–". Het oogje, de pijltjes van de keuzelijsten en "invullen" bij een lege eigen kolom verschijnen als je de rij aanwijst. Bij een verborgen student blijft het oogje staan. Bewerken en Verwijderen op kaarten en in lijsten van Beheer hebben geen rand meer.

Gecontroleerd en niet aangepast: het rapport noemt de datum "2026-12-30" in het AI-gesprek (P7). Die kwam uit de verzonnen testgegevens; de app schrijft zelf "30-12-2026".

## Open vragen

- [ ] Mag het label "gevraagd" wel bij het gevraagde niveau staan? Dat zat in hetzelfde voorstel als de LEF-tekst, maar staat er los van.

## Logboek

- 2027-01-02 – review uitgevoerd, rapport bewaard en spec aangemaakt op verzoek van de gebruiker; besluit over de LEF-tekst vastgelegd
- 2027-01-02 – ronde 1 (R1–R6) gebouwd, met tests; bekeken met verzonnen gegevens
- 2027-01-02 – R2 aangepast (geen voorgestelde datum) en R7–R10 gebouwd, met tests; bekeken met verzonnen gegevens. Versturen is niet met het echte Portflow geprobeerd
- 2027-01-02 – R11–R17 gebouwd; de waarschuwing bij een toelichting zonder niveau teruggezet (R7); tips bewaard. Bekeken met verzonnen gegevens
- 2027-01-02 – versturen: wat in het dashboard staat, vervangt wat in Portflow staat (R7); kleur van de tellers blijft
- 2027-01-02 – op verzoek van de gebruiker: het aantal staat niet meer bij "Te beoordelen door mij" (de zijbalk heeft het al), en "semesterperiode aanpassen" is een icoon rechtsboven in de kaart met de periode
- 2027-01-02 – op verzoek van de gebruiker: de periode staat op Evaluaties niet meer los boven de kaarten, maar in "Mijn werkvoorraad" en "Evaluaties per week"
