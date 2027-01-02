# 084 – Sankey: gevraagde en toegekende niveaus

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-23

## Doel

Als **coach** of **gildemeester** wil ik in een **sankeydiagram** zien voor welke vaardigheden studenten bij mij een evaluatie aanvragen, welk niveau ze zelf vragen en welk niveau ik toeken, zodat ik zicht krijg op mijn eigen beoordelen. Ook weigeringen zijn zichtbaar.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil: het diagram gaat over de verzoeken aan de gebruiker zelf.

## Betrokken begrippen

- Vaardigheden, codes en volgorde: [vaardigheden-openict.md](../../docs/vaardigheden-openict.md)
- Niveaus, startniveau, zelfevaluatie, semesterperiode, zelfassessment: [voortgangsregels.md](../../docs/voortgangsregels.md)
- **Geen niveau** (beoordeeld zonder niveau) is iets anders dan startniveau (`0`).

## Functionele eisen

- [x] **F1 – Vier stappen.** Elke vaardigheid splitst in eigen blokken voor het gevraagde niveau. De uitkomst is per vaardigheid **één blok per uitkomst**: stromen van verschillende gevraagde niveaus komen daar samen en mogen elkaar kruisen (gevraagd 2 en gegeven 1 loopt door naar "gegeven 1").
  - *Acceptatie:* een verzoek met PL op 1 en FO op 2, waarop ik PL 1 en FO 1 geef, geeft twee stromen: PL → gevraagd 1 → gegeven 1, en FO → gevraagd 2 → gegeven 1.
- [x] **F2 – Gevraagd niveau.** `0` … `4`, of **Geen niveau gevraagd** als de student er geen koos.
- [x] **F3 – Uitkomst.** `0` … `4` of **Geweigerd** (door mij; geldt voor alle vaardigheden van het verzoek). Openstaande verzoeken en beoordelingen **zonder niveau** staan niet op de pagina, niet in het diagram en niet in de statistieken (besluit 2026-12-23).
  - *Acceptatie:* gegeven niveau `0` staat erin; een beoordeling zonder niveau niet.
- [x] **F4 – Alleen mijn beoordeling.** Bij een verzoek met meer beoordelaars telt alleen wat ik zelf gaf.
- [x] **F5 – Periode: Huidig of Alles.** Een schakelaar op de pagina. **Huidig** (standaard): de semesterperiode uit Instellingen; heeft de student een eigen startdatum, dan geldt die als begin. **Alles**: alle opgehaalde verzoeken, zonder datumgrens. De keuze wordt onthouden. De datum van een eenheid is die van mijn beoordeling, anders die van het verzoek.
  - *Acceptatie:* een beoordeling van vorig semester staat niet bij Huidig en wel bij Alles.
- [x] **F6 – Aantallen.** Bij elk blok staat het aantal; hover of focus op een stroom toont de route en het aantal.
- [x] **F7 – Lege toestand.** Zonder verzoeken in de periode: een korte uitleg in plaats van het diagram.
- [x] **F8 – Kleur per groep.** Blokken en stromen van een vaardigheid hebben de LEF-kleur van de groep ([design-system.md](../../docs/design-system.md#vaardigheidscategorieën-uit-lef)): OC, KO, JKO en KPM dezelfde (blauwe) productkleur, en zo ook sociaal en persoonsvormend. De volgorde is OC … RE.
- [x] **F9 – Eigen pagina.** Een nieuw menu-item direct na Evaluaties (voorstel voor de naam: **Mijn beoordelingen**), met de statistieken boven het diagram.
- [x] **F10 – Statistieken** (voorstel), over dezelfde eenheden als het diagram:
  - totalen: totaal, niveau toegekend, geweigerd;
  - van de toegekende niveaus: gelijk aan, lager dan en hoger dan gevraagd (aantal en percentage; zonder gevraagd niveau telt niet mee);
  - een tabel per vaardigheid met dezelfde aantallen.
  - *Acceptatie:* gevraagd 2 en gegeven 1 telt als lager; "geweigerd" telt niet als lager.
- [x] **F11 – Alleen gevraagd en gegeven in het diagram** *(Rust; 2027-01-02, op verzoek van de gebruiker)*. Weigeringen en vaardigheden zonder gevraagd niveau staan niet in het diagram; dit vervangt daar "Geen niveau gevraagd" (F2) en "Geweigerd" (F3). De regel met aantallen erboven noemt ze nog wel.
  - *Acceptatie:* gegeven drie gevraagde en gegeven niveaus en één weigering, dan staat er "aanvragen · 3".

Gewijzigd in de Rust-versie op 2027-01-02, op verzoek van de gebruiker:

- **F9:** de pagina heet **Statistieken** en staat in het menu onder de profielfoto, niet in de zijbalk.
- **F10:** "Anders dan gevraagd" heeft één regel per verschil ("gevraagd 2, gegeven 1"), met de vaardigheden erachter en het aantal keer.

### Buiten scope

- Beroepstaken.
- Zelfassessments (alle tien vaardigheden in één verzoek): tellen nooit mee, ook niet in de statistieken.
- Vergelijken met andere beoordelaars.

## Schermen

Geen eigen ontwerp. Schets van het diagram:

```
 Aanvragen ──┬── PL ──┬── gevraagd 1 ──┬──── gegeven 1
             │        │                │ ╱── gegeven 1
             │        └── gevraagd 2 ──┼╯
             │                         └──── gegeven 2
             └── FO ──── gevraagd 2 ───┬──── gegeven 2
                                       └──── geweigerd
```

## Data

- **Bron:** de lokale database: `evaluations` (zelfevaluatie en beoordelingen), `received_requests` (verzoeken aan mij) en `denied_requests` (mijn weigeringen).
- **Weigeringen:** `invitations/received` laat geweigerde uitnodigingen weg (live nagekeken 2026-12-23, alleen lezen). Ze zijn te vinden met `denied_invitations_count` van de verzoeken per portfolio ([API §4.12](../../docs/portflow-API-reverse-engineer.md)) en daarna de ontvangers en vaardigheden per verzoek (§4.14). "Verversen" vraagt §4.14 alleen op voor nieuwe of veranderde verzoeken met een weigering.
- **Beperking:** weigeringen zijn alleen bekend van studenten in het dashboard. De pagina meldt hoeveel verzoeken aan mij niet te tonen zijn.
- **Privacy:** alleen aantallen; geen namen van studenten.

## Technische eisen

- Geen grafiekbibliotheek: inline SVG, posities op de server berekend (zoals [spec 056](../056-beeswarm-evaluaties/spec.md)).
- Tests met verzonnen namen.

## Open vragen

- [x] Vorm? Per vaardigheid eigen blokken, in de kleur van de groep (F1, F8); de uitkomsten per vaardigheid samengevoegd.
- [x] Plek? Een eigen pagina, met statistieken (F9).
- [x] Zelfassessments? Nooit.
- [x] Weigeren? De gebruiker gebruikt de weigerknop in Portflow en heeft dat dit semester gedaan. Bij het bouwen alleen lezend uitzoeken hoe het dashboard dat kan zien (zie Data).
- [x] Statistieken (F10), naam van de pagina (F9) en "Nog open" (F3)? Zo gebouwd; aanpassen kan na bekijken.

## Logboek

- 2026-12-23 – spec aangemaakt op verzoek van de gebruiker
- 2026-12-23 – vorm, plek, zelfassessments en weigeren beantwoord door de gebruiker; F8–F10 toegevoegd (F10 en de naam als voorstel)
- 2026-12-23 – periodeschakelaar Huidig/Alles (F5); weigeringen gevonden in de API, dus niet uitgesteld. Status in bouw
- 2026-12-23 – gebouwd (`my_assessments.py`, `denied_requests` bij Verversen, `my_assessments.html`); tests in `tests/test_my_assessments.py`; nagekeken op een kopie van echte gegevens (alleen lezen). Status in bouw tot de gebruiker het heeft bekeken
- 2026-12-23 – na bekijken: de laatste stap was te versplinterd; uitkomsten per vaardigheid samengevoegd (F1)
- 2026-12-23 – "nog open" en "geen niveau" van de pagina gehaald: voor de gebruiker zonder waarde in dit overzicht
- 2027-01-02 – aangepast door [spec 087](../087-ux-review/spec.md), R10 (Rust-versie): de afwijkingen van het gevraagde niveau in plaats van de totalen en de tabel (F10)
- 2027-01-02 – op verzoek van de gebruiker (Rust-versie): de pagina heet Statistieken en staat in het gebruikersmenu (F9), afwijkingen gegroepeerd per verschil (F10), en alleen gevraagde én gegeven niveaus in het diagram (F11)
