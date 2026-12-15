# 075 – Eerdere evaluaties mee naar de AI, met eerder gebruikt bewijs

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-15

## Doel

Als **coach** of **gildemeester** wil ik dat het AI-overzicht laat zien of een student bewijsstukken of situaties opnieuw gebruikt die al bij een eerdere evaluatie van dezelfde vaardigheid zijn ingebracht, en wat er sindsdien is veranderd. Dan zie ik snel of een herkansing echt iets nieuws laat zien, of dat hetzelfde opnieuw wordt ingediend.

Aanleiding: [issue #22](https://github.com/petersnoek-hu/portflow-coach-dashboard/issues/22) (Niels). Daarbij een tegenargument van de beheerder: een student kan een niveau 1 krijgen, de verbeterpunten oppakken en dezelfde situatie opnieuw indienen. Dat is terecht. Het overzicht geeft daarom geen waarschuwing of oordeel, maar meldt dat het bewijs eerder is gebruikt en beschrijft wat er sindsdien is veranderd.

Nu ([spec 067](../067-ai-overzicht/spec.md), F8) gaan van eerdere evaluaties alleen de **beoordelingen** mee: niveau, datum, beoordelaar en tekst. De zelfevaluatie van toen en de bewijsstukken die de student toen noemde, gaan niet mee. Daardoor kan de AI hergebruik alleen raden. Die gegevens staan wel al in de lokale database (tabel `evaluations`, `kind = 'self'`, met de @-vermeldingen in de tekst).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Evaluatieverzoek, zelfevaluatie, bewijsstuk, beoordeling: [begrippen.md](../../docs/begrippen.md)
- Semesterperiode: [voortgangsregels.md](../../docs/voortgangsregels.md) en Instellingen
- Alle vaardigheden (OC … RE); de vergelijking is steeds per vaardigheid.

## Functionele eisen

### Wat er naar de AI gaat

- [x] **F1 – Eerdere evaluaties als geheel.** Per gevraagde vaardigheid gaan de eerdere evaluaties van die vaardigheid uit het **huidige semester** mee (zelfde periode als spec 067, F8), nieuwste eerst. Een eerdere evaluatie is elk ander verzoek met een zelfevaluatie bij die vaardigheid, ook als het is geweigerd of nog niet beoordeeld, en niet van na het huidige verzoek. Per eerdere evaluatie:
  - titel, datum en status van het verzoek (zoals in de export: "beoordeeld", "geweigerd", "nog niet beoordeeld", "open, …");
  - de zelfevaluatie van de student bij die vaardigheid (niveau dat de student vroeg en de tekst);
  - de bewijsstukken die de student toen met @ noemde in de zelfevaluatie van die vaardigheid of in de toelichting en de eigen algemene toelichting van dat verzoek (zoals spec 067, F10), op naam (de inhoud niet; zie F3);
  - de beoordeling(en) bij die vaardigheid: niveau, beoordelaar, rol en tekst (zoals nu).

  Dit vervangt de losse lijst "Eerdere beoordelingen dit semester" van spec 067, F8. Een beoordeling die bij geen verzoek hoort, staat apart als eerdere beoordeling, zoals nu.
  - *Acceptatie:* een student met een PL-evaluatie van 30 dagen geleden (zelfevaluatie met @Retro sprint 3, beoordeeld met niveau 1) en nu een nieuw PL-verzoek: bij PL staat één eerdere evaluatie met de titel, de zelfevaluatietekst, "Retro sprint 3" als genoemd bewijsstuk en de beoordeling met niveau 1. Een geweigerd PL-verzoek van 20 dagen geleden staat er ook bij, met "geweigerd". Een PL-verzoek van na het huidige verzoek staat er niet bij. Een PL-evaluatie van 120 dagen geleden (vóór het semester) staat er niet bij. Zonder eerdere evaluatie staat er "Eerdere evaluaties van deze vaardigheid dit semester: geen."
- [x] **F2 – Eerder genoemd bewijs gemarkeerd door het dashboard.** Het dashboard vergelijkt zelf, op het id van het bewijsstuk, welke bewijsstukken van het huidige verzoek al bij een eerdere evaluatie van **dezelfde vaardigheid** (F1) zijn genoemd. In de lijst met bewijsstukken bij die vaardigheid staat dan achter het bewijsstuk: *"ook genoemd bij evaluatie '‹titel›' van ‹datum›"*. Is het bewijsstuk na die evaluatie nog gewijzigd, dan staat erbij: *"gewijzigd na die evaluatie, op ‹datum›"*.
  - *Acceptatie:* een PL-verzoek dat @Retro sprint 3 noemt, terwijl dat bewijsstuk ook in de PL-zelfevaluatie van 3 oktober stond, geeft "ook genoemd bij evaluatie 'Sprint 3' van 3 okt 2026". Hetzelfde bewijsstuk dat eerder alleen bij KO werd genoemd, krijgt bij PL geen markering. Een bewijsstuk dat op 10 oktober is gewijzigd, krijgt ook "gewijzigd na die evaluatie, op 10 okt 2026".
- [x] **F3 – Geen inhoud van eerdere bewijsstukken.** Van bewijsstukken die alleen bij een eerdere evaluatie zijn genoemd, gaat alleen de naam mee. Wordt een bewijsstuk opnieuw genoemd, dan gaat de inhoud al mee via spec 067, F10–F11.
  - *Acceptatie:* een bewijsstuk dat alleen in de vorige PL-zelfevaluatie werd genoemd, staat alleen met de naam in het materiaal; de bestanden eronder worden niet gelezen.
- [x] **F4 – Inkorten.** Past het materiaal niet in de ruimte (spec 040, F36), dan worden de teksten van eerdere zelfevaluaties en beoordelingen ingekort zoals nu de eerdere beoordelingen: de oudste eerst, tot alleen wie, rol en datum overblijven. De titel, de genoemde bewijsstukken (F1) en de markeringen (F2) blijven altijd staan.
  - *Acceptatie:* bij een kleine ruimte staat bij de oudste eerdere evaluatie "(tekst weggelaten)" in plaats van de zelfevaluatietekst, terwijl de namen van de toen genoemde bewijsstukken en de markering bij het huidige bewijsstuk blijven staan.

### Wat de AI ermee doet

- [x] **F5 – Hoofdstuk "Eerder gebruikt bewijs" in de standaardopdracht.** De standaardopdracht (spec 067, F3) krijgt een vijfde hoofdstuk. De AI:
  - noemt per gemarkeerd bewijsstuk (F2) bij welke eerdere evaluatie het al was genoemd;
  - noemt situaties die in een eerdere zelfevaluatie al beschreven waren, ook als de student er nu een ander bewijsstuk bij noemt, en schrijft daarbij "mogelijk dezelfde situatie";
  - beschrijft wat er sindsdien is veranderd: een gewijzigd bewijsstuk, nieuwe feedback, een andere redenering in de zelfevaluatie, of verbeterpunten uit de eerdere beoordeling die de student nu heeft opgepakt; en zegt het als er niets is veranderd;
  - trekt geen conclusie of het hergebruik terecht is en noemt geen niveau;
  - schrijft "Geen eerder gebruikt bewijs gevonden." als er niets is.
  - *Acceptatie:* zonder eigen opdracht bevat de opdracht vijf hoofdstukken, met "Eerder gebruikt bewijs" als vijfde, en de zin dat hergebruik op zich geen probleem is. Met het materiaal uit het voorbeeld bij F2 noemt het overzicht bij PL "Retro sprint 3" en de evaluatie van 3 oktober.
- [x] **F6 – Uitleg bijgewerkt.** "Wat gaat er naar het model?" (spec 067, F12) noemt de eerdere evaluaties van dit semester met zelfevaluatie, genoemde bewijsstukken en beoordeling, in plaats van alleen de eerdere beoordelingen.
- [x] **F7 – Eigen opdracht aanvullen bij het bijwerken.** Begint de opgeslagen algemene opdracht met de standaardtekst van spec 067 (F3), dan vervangt het dashboard dat deel bij de eerste start van de nieuwe versie door de nieuwe standaardtekst (F5). Wat erachter stond, blijft erachter staan. Dat gebeurt één keer. De oude opdracht komt onder "Je vorige opdracht" (spec 067, F13). Een opdracht die niet met de standaardtekst van 067 begint, blijft staan zoals hij is.
  - *Acceptatie:* een dashboard met de standaardtekst van 067 plus eigen stijlregels gebruikt na het bijwerken de opdracht met vijf hoofdstukken, met de stijlregels erachter; de vorige opdracht staat onder "Je vorige opdracht". Een opdracht "Mijn eigen opdracht." is na het bijwerken onveranderd. Een tweede start verandert niets meer.

### Buiten scope

- De markering van F2 op de evaluatiepagina zelf, buiten de AI (open vraag 2: een aparte stap, met een schets).
- Evaluaties uit een vorig semester (open vraag 3).

- Vergelijken met evaluaties van andere studenten.
- Eerder gebruik bij een andere vaardigheid melden (één bewijsstuk bij meerdere vaardigheden is normaal).
- De inhoud van eerdere bewijsstukken opnieuw lezen of vergelijken (F3).
- Gegevens ophalen uit Portflow: alles staat al lokaal na Verversen.

## Schermen

Geen nieuwe schets. Het tabblad AI-overzicht ([spec 067](../067-ai-overzicht/spec.md)) verandert niet van indeling; er komt alleen een vijfde hoofdstuk in de tekst per vaardigheid. De markering van F2 op de evaluatiepagina zelf is een aparte stap (open vraag 2).

## Data

- **Bron:** geen nieuwe gegevens uit Portflow. Gebruikt worden de lokale tabellen `evaluations` (zelfevaluaties en beoordelingen met tekst, per `review_request_id`), `review_comments` (algemene toelichtingen) en `evidence_items` (naam, `updated_at`).
- **Genoemde bewijsstukken:** uit de @-vermeldingen in de tekst van de eerdere zelfevaluatie, zoals nu voor het huidige verzoek (`mentions_in_order`).
- **Verversen:** zoals nu. Is een student lang niet ververst, dan kunnen de eerdere evaluaties achterlopen; dat geldt nu ook voor de beoordelingen.
- **Privacy:** ongewijzigd (spec 040, F3, F23): namen worden vervangen voordat er iets naar de AI gaat. De titels van eerdere verzoeken gaan ook door het vervangen van namen.

## Technische eisen

- Het vergelijken van F2 gebeurt in de code, niet door de AI, en wordt getest.
- `evaluation_page._skill` levert naast `earlier_in_period` de eerdere evaluaties per verzoek (zelfevaluatie, genoemde bewijsstukken, beoordelingen); `ai_advice.collect` en `_section` bouwen daar de tekst van.
- De nieuwe standaardopdracht komt vanzelf mee voor wie geen eigen opdracht heeft (spec 067, F13: opslaan zonder wijziging telt niet als eigen opdracht). Een eigen opdracht die met de standaardtekst van 067 begint, wordt aangevuld zoals F7 zegt; de huidige standaardtekst (`SYSTEM`) blijft daarvoor in de code bewaard, zoals `OLD_SYSTEM` voor spec 040.

## Open vragen

- [x] **1. Welke eerdere evaluaties?** Alleen beoordeelde (`scored`), of ook geweigerde en nog openstaande verzoeken? *Voorstel:* alle ingediende verzoeken met een zelfevaluatie bij die vaardigheid, met de status erbij ("geweigerd", "nog niet beoordeeld"), omdat ook een geweigerd verzoek al bewijs gebruikte. *Gekozen 2026-12-15: het voorstel (F1).*
- [x] **2. Markering ook op de evaluatiepagina?** De markering van F2 is betrouwbaar en werkt ook zonder AI. Komt ze ook bij de genoemde bewijsstukken op de evaluatiepagina zelf (spec 055, F2), bijvoorbeeld als klein label "eerder genoemd"? *Voorstel:* ja, maar als aparte stap of spec, met een schets. *Gekozen 2026-12-15: het voorstel; buiten deze spec.*
- [x] **3. Alleen dit semester?** Zoals spec 067, F8, of ook het vorige semester? Een herkansing aan het begin van een nieuw semester valt nu buiten de vergelijking. *Voorstel:* dit semester, zoals nu. *Gekozen 2026-12-15: het voorstel.*
- [x] **4. Eigen opdracht.** Wie een eigen algemene opdracht heeft, krijgt het vijfde hoofdstuk niet vanzelf. Vervangen we, zoals bij spec 067, F13, een opdracht die met de huidige standaardtekst begint door de nieuwe? Of laten we die staan en melden we het in de releasenote? *Voorstel:* zoals F13: een opdracht die met de standaardtekst van 067 begint, krijgt het vijfde hoofdstuk erbij, met de eigen aanvullingen erachter. *Gekozen 2026-12-15: het voorstel (F7).*
- [x] **5. Herkansing (issue #22).** Is de aanpak van F5 goed: geen waarschuwing, maar "eerder gebruikt, en dit is er sindsdien veranderd"? *Gekozen 2026-12-15: ja (F5).*

## Logboek

- 2026-12-15 – spec aangemaakt naar aanleiding van issue #22 (Niels); uitgezocht dat eerdere zelfevaluaties en de @-vermeldingen daarin al lokaal staan. Status idee
- 2026-12-15 – vragen 1–5 beantwoord met de voorstellen; F1 aangevuld (ook geweigerde en niet beoordeelde verzoeken, met status), F7 toegevoegd (eigen opdracht aanvullen). Status uitgewerkt
- 2026-12-15 – gebouwd: F1–F7. `evaluation_page._earlier_evaluations` (per verzoek de zelfevaluatie, de toen genoemde bewijsstukken en de beoordelingen; `used_before`/`changed_after` bij de genoemde bewijsstukken), `ai_advice._earlier_text` en `_used_before`, hoofdstuk 5 in `SYSTEM` (de vorige tekst als `SYSTEM_067`), `ai_advice.extend_prompt` bij het openen van de database, uitleg in `_ai_advice.html`. De statusteksten staan nu op één plek (`evaluation_page.STATUS_TEXT`, ook voor de export). Bij het bouwen in de spec verduidelijkt: "geweigerd" in plaats van "afgewezen" (zoals in de docs en de export), de toelichting van een eerder verzoek telt mee voor de genoemde bewijsstukken (zoals spec 067, F10), en evaluaties van na het huidige verzoek tellen niet mee. Tests in `tests/test_earlier_evaluations.py`; alle 1272 tests slagen
- 2026-12-15 – geprobeerd op een kopie van de database van de geïnstalleerde app: 318 verzoeken dit semester, 100 met een eerdere evaluatie van dezelfde vaardigheid, 37 met eerder genoemd bewijs (132 markeringen). Eigen opdracht was leeg, dus de nieuwe standaardopdracht geldt vanzelf. Met gemma4:12b-it-qat op een verzoek met één vaardigheid (47 s) noemde hoofdstuk 5 het eerder genoemde bewijsstuk en het verschil in redenering, maar ook de gevraagde niveaus; daarom zegt hoofdstuk 5 nu ook "niet in niveaus". Daarna zonder niveaus. Wacht op de gebruiker
