# 021 – Mezelf als coach of gildemeester instellen

**Status:** klaar
**Laatst bijgewerkt:** 2026-12-01

## Doel

Als **coach** of **gildemeester** wil ik in het Overzicht met één klik mezelf als coach of gildemeester van een student instellen, zodat ik na de eenvoudige start ([spec 019](../019-eenvoudige-start/spec.md)) snel mijn eigen studenten kan aanwijzen zonder elke student te openen.

Het werkt net als het semesterkeuzelijstje in de tabel (spec 019): wijzigen zonder het bewerkscherm.

## Gebruikers

- [x] Coach: de kolom Coach
- [x] Gildemeester: de kolom Gildemeester
- "Jezelf" is de gebruiker: de naam uit Portflow ([gegevensmodel](../../docs/gegevensmodel.md#gebruiker)).

## Betrokken begrippen

- Coach, gildemeester, gilde: [begrippen](../../docs/begrippen.md).
- De gildemeester hoort bij een gilde van de student; een student heeft nul of meer gildes, elk met een eigen gildemeester ([spec 016](../016-gildes-van-een-student/spec.md), [spec 018](../018-beroepsrol-in-gilde/spec.md)).

## Functionele eisen

- [x] **F1 – Knop bij een lege coach.** In het Overzicht staat in de kolommen Coach en Coach (volledig), als de student geen coach heeft, altijd een klein icoontje in plaats van "–". Klikken maakt de gebruiker coach van deze student. De tabel toont daarna je naam, op dezelfde plek in de pagina.
  - *Acceptatie:* student zonder coach → icoontje; klik → de cel toont je naam, ook na herladen. Student met een coach → geen icoontje.
- [x] **F2 – Knop "mij gildemeester van mijn gilde".** In de kolommen Gildemeester (voornaam en volledige naam) staat een klein icoontje als je bij deze student gildemeester kunt worden van een gilde van jou (jouw gildes in de lijst Gildemeesters, [spec 006](../006-gildemeesters/spec.md)) zonder iemand te vervangen. Of andere gildes van de student al een gildemeester hebben, maakt niet uit. Is de cel leeg, dan staat het icoontje in plaats van "–"; staat er al een naam, dan staat het icoontje achter de naam. Een klik:
  - **Student zit in een gilde van jou zonder gildemeester:** je wordt gildemeester van dat gilde (van elk zo'n gilde, als het er meer zijn).
  - **Student zit in geen enkel gilde van jou, en je hebt precies één gilde:** de student wordt aan jouw gilde gekoppeld, met jou als gildemeester. Zijn andere gildes blijven staan.
  - **Geen icoontje** als de student in jouw gilde(s) al een gildemeester heeft (jij of iemand anders; vervangen gaat via Student bewerken), als je geen gilde hebt, of als je meer gildes hebt en de student in geen ervan zit.
  - De tooltip zegt wat de klik doet: "Maak mij gildemeester van BE" of "Koppel aan BE, met mij als gildemeester".
  - *Acceptatie:*
    - Student met AI (gildemeester X) en BE (geen gildemeester), jij hebt BE → icoontje achter "X"; klik → bij BE ben jij gildemeester, AI houdt X.
    - Student met AI (gildemeester X), jij hebt alleen BE → icoontje; klik → de student heeft AI (X) en BE (jij).
    - Student zonder gilde, jij hebt alleen BE → icoontje; klik → de student krijgt BE met jou.
    - Student met BE (gildemeester Y of jij) → geen icoontje.
    - Jij hebt geen gilde → nergens een gildemeester-icoontje.
    - Jij hebt BE en FE, student zit in geen van beide → geen icoontje; student zit in FE zonder gildemeester → klik maakt jou gildemeester van FE.
- [x] **F3 – Alleen met een bekende gebruiker.** Is de naam van de gebruiker niet bekend (nooit verbonden met Portflow), dan verschijnt het icoontje niet.
  - *Acceptatie:* zonder naam geen icoontje; een POST geeft een melding en wijzigt niets.
- [x] **F4 – Rol vanzelf erbij.** Sta je nog niet als coach (F1) of gildemeester (F2) in de lijst Coaches/Gildemeesters, dan zet de klik die rol bij je naam aan, of voegt je toe.
  - *Acceptatie:* gebruiker zonder rol gildemeester → na de klik staat hij op Gildemeesters.
- [x] **F5 – Alleen in het Overzicht.** De Studentenlijst krijgt het icoontje niet.
  - *Acceptatie:* de Studentenlijst toont bij een lege coach nog steeds "–".

### Buiten scope

- Een ingevulde coach of gildemeester vervangen of weghalen; dat blijft via Student bewerken ([spec 011](../011-student-bewerken/spec.md)).
- Meerdere studenten tegelijk.

## Schermen

Geen eigen ontwerp. Volgt het Overzicht ([spec 001](../001-studentenoverzicht/spec.md)) en het semesterkeuzelijstje uit spec 019. Icoontje in de stijl van `_icons.html`, met een tooltip als "Maak mij coach" of de tooltips uit F2.

## Data

- **Bron:** eigen opslag; `students.coach_id` en `student_guilds.guild_master_id`. Geen Portflow-aanroepen.
- **Privacy:** niets nieuws.

## Technische eisen

- Een POST-route per actie, zoals `/studenten/<id>/semester`. Met JavaScript via `fetch`, daarna herlaadt de pagina op dezelfde scrollpositie (er kunnen meer cellen veranderen, zoals de kolom Gilde en het filter op jouw studenten). Zonder JavaScript een gewone redirect.
- Tests: de gevallen uit F1-F5.

## Open vragen

- [x] **Waar:** alleen in het Overzicht (F5).
- [x] **Gildemeester bij geen gilde:** jouw gilde erbij, als je precies één gilde hebt (F2).
- [x] **Gildemeester bij meerdere gildes:** alleen jouw gildes; hoort geen ervan bij jou, dan alle (F2). *Vervallen op 2026-12-01, zie hieronder.*
- [x] **Ook als een ander gilde al een gildemeester heeft?** Ja: het gaat alleen om jouw gilde(s) (F2, 2026-12-01).
- [x] **Student zit al in jouw gilde zonder gildemeester:** icoontje, klik maakt je gildemeester (F2).
- [x] **Student zit in jouw gilde met een andere gildemeester:** geen icoontje; vervangen via Student bewerken (F2).
- [x] **Geen eigen gilde of meerdere en de student zit in geen ervan:** geen icoontje. De oude regel "geen van zijn gildes is van jou, dan word je gildemeester van al zijn gildes" vervalt (F2).
- [x] **Veel icoontjes bij één gilde:** geaccepteerd; de tooltip zegt precies wat de klik doet (F2).
- [x] **Rol:** de rol komt vanzelf bij je naam (F4).
- [x] **Zichtbaarheid:** altijd zichtbaar (F1).

## Logboek

- 2026-11-11 – spec aangemaakt op verzoek van de gebruiker
- 2026-11-11 – open vragen beantwoord; status uitgewerkt
- 2026-11-11 – gebouwd: routes `/studenten/<id>/mij-als-coach` en `/mij-als-gildemeester`, icoontje `user-plus`, 9 tests (259 in totaal slagen). In de browser gecontroleerd met de echte gegevens: icoontjes in lege cellen, na een klik de naam en dezelfde scrollpositie; de testwijziging is teruggezet. Het gildemeester-icoontje alleen met tests gecontroleerd. Status klaar
- 2026-12-01 – F2 herzien op verzoek van de gebruiker: het icoontje gaat over jouw eigen gilde en verschijnt ook als een ander gilde van de student al een gildemeester heeft; zit de student niet in jouw (enige) gilde, dan koppelt de klik hem eraan met jou als gildemeester. Status uitgewerkt
- 2026-12-01 – nieuwe F2 gebouwd: `guild_master_targets` kijkt per gilde naar de gildemeester, tooltip met de gildecode, icoontje ook achter een naam; tests herschreven (11 in test_make_me, 747 in totaal slagen). In de browser gecontroleerd met demogegevens: icoontjes achter de namen van andere gildemeesters, geen icoontje waar BE al een gildemeester heeft, beide soorten klikken werken. Status klaar
