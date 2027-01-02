# 087 – UX-review van alle schermen

**Status:** in bouw (ronde 1 gebouwd, nog te bekijken door de gebruiker)
**Laatst bijgewerkt:** 2027-01-02

## Doel

Als **coach** wil ik dat elk scherm alleen toont wat ik nodig heb, zodat ik sneller zie wat ik moet doen.

Op verzoek van de gebruiker zijn alle schermen van de Rust-app ([spec 085](../085-rust-gpui/spec.md)) één keer beoordeeld met de skill `ux-laws`. Aanleiding: informatie staat er vaak dubbel of is overbodig.

## Uitgevoerde reviews

| Datum | Wat | Rapport |
|---|---|---|
| 2027-01-02 | Alle schermen van de Rust-app, met verzonnen gegevens | [rapport-2027-01-02.md](rapport-2027-01-02.md) (met wat niet bekeken is) |

Het rapport is een advies. Een voorstel geldt pas als het hieronder als besluit staat.

## Besluiten

- **LEF-tekst pas na het kiezen van een niveau: blijft zo** (gebruiker, 2027-01-02). Het voorstel om de tekst al vóór het kiezen te tonen (rapport, "Eén evaluatie" punt 2 en top tien punt 7) gaat niet door. Coaches zijn dit gewend van de vorige applicatie, en LEF is een losstaande applicatie die vaak al openstaat. Zie [spec 055](../055-evaluatie-invullen/spec.md), F5.
- **Wachttijd in plaats van datum** (gebruiker, 2027-01-02): op Evaluaties heeft "hoeveel dagen geleden" de voorkeur boven de dag van indienen. Gebouwd als R2.
- **Ronde 1** (R1–R6): akkoord van de gebruiker, 2027-01-02.

## Functionele eisen

Alleen in de Rust-app; de Python-app blijft zoals hij is.

- [x] **R1 – Zelfassessment onder de juiste vaardigheid.** Op de studentpagina staat elk niveau in de regel *Assessment* recht onder de kolom van zijn vaardigheid, ook als er kolommen na de vaardigheden komen.
- [x] **R2 – Eén tijd per regel.** In lijsten met verzoeken staat één tijd; de datums staan in de tooltip.
  - Evaluaties en de studentpagina: "vandaag", "gisteren", "32 dagen geleden". Bij een beoordeelde evaluatie telt de dag van de beoordeling.
  - Feedback: met een voorgestelde datum telt die: "nog 6 dagen", "uiterlijk vandaag", "3 dagen over de datum" (vet). Zonder die datum, of als het verzoek is afgerond: hoe lang geleden het is gevraagd (grijs).
- [x] **R3 – Eerst wat op je wacht.** *Te beoordelen door mij* staat standaard bovenaan Evaluaties; een eigen volgorde ([spec 082](../082-onderdelen-volgorde-en-een-kolomrij/spec.md)) blijft gelden. De periode en de keuzelijst "wie" staan boven het eerste onderdeel waarvoor ze gelden. Op de studentpagina staan openstaande evaluaties bovenaan als ze er zijn; zonder blijft de kaart onder Voortgang.
- [x] **R4 – Geen dubbele kolommen.** In de voortgangstabellen staan Semester en Rol standaard uit: ze staan al bij de naam, of op de studentpagina boven de tabel. Project heeft standaard geen kolom als de tabel op project gegroepeerd is en op de studentpagina. Wat de gebruiker zelf koos, blijft gelden.
- [x] **R5 – Verwijderen valt op als verwijderen.** *Definitief verwijderen* heeft de waarschuwingsstijl in plaats van die van de hoofdknop.
- [x] **R6 – Minder uitleg, één datumnotatie.** Uitlegzinnen vervallen bij Jouw beoordeling, Jouw antwoord, Feedbackverzoeken, Projecten en Kolommen. Waar je iets in Portflow vindt, staat in de tooltip van de knop. Tooltips die alleen herhalen wat er staat, vervallen (badge bij Feedback, de Portflow-knop, tabbladen met een korte naam). Een datum is overal "1-9-2026"; "01-09-2026" typen mag ook.

Gecontroleerd en niet aangepast: het rapport noemt de datum "2026-12-30" in het AI-gesprek (P7). Die kwam uit de verzonnen testgegevens; de app schrijft zelf "30-12-2026".

## Open vragen

- [ ] Ronde 2, per stuk voor te leggen: versturen van een evaluatie met minder knoppen, een rustigere bovenbalk, en Mijn beoordelingen rond de afwijkingen.
- [ ] Mag het label "gevraagd" wel bij het gevraagde niveau staan? Dat zat in hetzelfde voorstel als de LEF-tekst, maar staat er los van.

## Logboek

- 2027-01-02 – review uitgevoerd, rapport bewaard en spec aangemaakt op verzoek van de gebruiker; besluit over de LEF-tekst vastgelegd
- 2027-01-02 – ronde 1 (R1–R6) gebouwd, met tests; bekeken met verzonnen gegevens
