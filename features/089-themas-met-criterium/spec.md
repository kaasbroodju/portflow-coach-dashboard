# 089 – Thema's: signaleren wat ontbreekt

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2027-01-02

Vervangt de automatische thema's en het indelen op gelijkenis uit specs 060 en 062 op de branch `feature/ai-opmaak-en-embeddings` (nooit in main; die nummers zijn daar van andere specs).
## Doel

Als **coach** of **gildemeester** wil ik vastleggen waar ik bij een vaardigheid standaard naar kijk, zodat het dashboard bij een evaluatie aanwijst **wat daarvan ontbreekt** en ik dat sneller zie.

Voorbeelden van de gebruiker (2026-12-17):

| Vaardigheid | Titel | Beschrijving |
|---|---|---|
| RE | *(reflectiemethode)* | Ik wil een reflectiemethode zien. |
| OC, JKO | APA of IEEE | Het document maakt gebruik van proper bronvermelding. Dat is niet alleen een bronnenlijstje onderaan, maar ook in de tekst. Geen willekeurige linkjes in het document. |

Verschil met de oude thema's: die waren **onderwerpen** ("waar gaat deze tekst over?"), ingedeeld op gelijkenis. Dit zijn **vaste aandachtspunten** ("is dit er?"). Het zijn de punten van de gebruiker zelf, geen LEF-eisen.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil. Iedereen beheert zijn eigen thema's.

## Betrokken begrippen

- Bewijsstuk, beoordeling, zelfevaluatie: [begrippen.md](../../docs/begrippen.md)
- Beoordelen per tekst met een letterlijk citaat: [spec 088](../088-vragen-aan-je-gegevens/spec.md), F7

## Functionele eisen

- [x] **F1 – Thema opstellen.** Een thema heeft een titel, een beschrijving in eigen woorden en een of meer vaardigheden. Het geldt bij elk niveau (vraag 5). Handmatig toevoegen, bewerken, uitzetten en verwijderen kan altijd. Het dashboard maakt geen thema's uit zichzelf.
- [ ] **F2 – Signaleren bij een evaluatie.** Bij een evaluatieverzoek toetst het lokale model elk thema dat bij de gevraagde vaardigheden hoort, aan de zelfevaluatie en de genoemde bewijsstukken. **Wat niet gevonden is, staat bovenaan en valt op**; wat er wel is, staat er ingeklapt onder met een letterlijk citaat.
  - *Acceptatie:* gegeven een verzonnen RE-evaluatie zonder reflectiemethode, dan staat het thema bij "Niet gevonden". Gegeven een die de vijf fasen van Korthagen volgt zonder de naam te noemen, dan niet.
  - *Acceptatie:* gegeven drie verzonnen OC-documenten (verwijzingen in de tekst én een bronnenlijst; alleen een bronnenlijst; alleen losse links), dan is "APA of IEEE" alleen bij het eerste in orde.
- [x] **F3 – Eerlijk over "ontbreekt".** Er staat "Niet gevonden in" met de teksten die gelezen zijn. Kon een bewijsstuk niet gelezen worden, dan is de uitkomst "Niet te zeggen", niet "Niet gevonden". Het is een signaal voor de beoordelaar, geen oordeel over de student of het niveau.
- [x] **F4 – Uitkomst bewaren.** Opnieuw toetsen gebeurt alleen als de teksten of het thema veranderen.
- [x] **F5 – Voorstellen door Vragen.** In de chat ([spec 088](../088-vragen-aan-je-gegevens/spec.md)) kun je vragen een thema te maken, te verbeteren, samen te voegen of op te ruimen, bijvoorbeeld "Waar wijs ik bij OC steeds op?". De AI doet een **voorstel** op een kaart, met jouw eerdere feedback als onderbouwing. Pas als jij op **Opslaan** klikt, bewaart het dashboard het.
  - Een van de voorbeeldvragen op de pagina Vragen laat dit zien, zoals "Stel een thema voor op basis van mijn feedback bij OC".
  - De AI zelf kan nog steeds alleen lezen (spec 088, F9): hij krijgt geen functie die schrijft, en zijn databaseverbinding blijft alleen-lezen.
  - *Acceptatie:* na een voorstel zonder klik op Opslaan is er niets veranderd in de database.

### Buiten scope

- Een oordeel over het niveau van de student.
- Iets naar Portflow schrijven.

## Schermen

- **Instellingen › Thema's** (bij de groep AI; in de Python-versie een eigen pagina `/themas`): uitleg, de thema's met Bewerken en Verwijderen, en een formulier Thema toevoegen (titel, waar je naar kijkt, vaardigheden, aan/uit).
- **Evaluatiepagina, tab Thema's:** per gevraagde vaardigheid eerst wat niet gevonden is (oranje), dan "niet te zeggen" (grijs), dan ingeklapt wat gevonden is met het citaat. Knop Toetsen of Opnieuw toetsen.
- **Vragen:** een voorstel staat op een kaart met titel, beschrijving, vaardigheden en de knop Opslaan; bij een vervanging of verwijdering staat erbij welk thema het betreft.

## Data

- **Bron:** de zelfevaluatie en de inhoud van de genoemde bewijsstukken (`dashboard/file_text.py`), live gelezen bij het toetsen.
- **Opslag:** tabellen `themes` (de thema's) en `theme_checks` (uitkomst per thema, verzoek en vaardigheid, met citaat en de versie van het thema en van de gelezen teksten; in de Python-versie `theme_results`).
- **Privacy:** alles blijft op de laptop, zoals bij spec 088.

## Technische eisen

- Gelijkenis van vectoren mag hooguit bepalen welke delen het **eerst** gelezen worden, niet de uitkomst. Een vector ziet dat een tekst over bronnen gaat, maar niet of de verwijzingen in de lopende tekst staan, en kan niet omgaan met "niet alleen" en "geen".
- De beoordeling per tekst van spec 088 (F7) hergebruiken. Die is gebouwd voor zelfevaluaties; documenten zijn langer en moeten dus in delen. Een bronnenlijst en de verwijzingen ernaar staan vaak in verschillende delen.
- Nagaan of links in pdf en Word bewaard blijven bij het lezen van de tekst; zo niet, dan ziet het model een link achter een woord niet.

## Open vragen

- [x] **1. Wat wordt beoordeeld?** *Afgeleid uit de uitleg van 2026-12-17: wat de student bij een evaluatie inlevert, dus zelfevaluatie en bewijsstukken, niet de eigen toelichtingen.*
- [x] **2. Per vaardigheid?** *2026-12-17: een of meer vaardigheden per thema (OC en JKO), eventueel met een niveau (RE 2).*
- [x] **3. Waar en wanneer?** *Beslist 2026-12-17: niet vanzelf, omdat het rekenkracht kost. Met een knop op de evaluatiepagina, en mee met Vooruit werken ([spec 090](../090-vooruit-werken/spec.md)).*
- [x] **4. Mag de AI voorstellen doen?** *Beslist 2026-12-17: ja, en de gebruiker keurt elk voorstel goed.*
- [x] **5. Welk niveau telt bij "RE niveau 2"?** *Beslist 2026-12-17: geen niveau. Een thema wordt gesignaleerd ongeacht het niveau van de student.*

## Logboek

- 2026-12-17 – spec aangemaakt naar aanleiding van het voorbeeld "APA of IEEE"; status idee, vragen 1–3 open
- 2026-12-17 – doel bijgesteld na uitleg van de gebruiker: signaleren wat ontbreekt, per vaardigheid en niveau; F5 (voorstellen door Vragen) toegevoegd; vragen 3–5 open
- 2026-12-17 – vragen 3 en 4 beslist; voorbeeldvraag toegevoegd aan F5; vraag 5 open
- 2026-12-17 – vraag 5 beslist (geen niveau); gebouwd: tabellen `themes` en `theme_results`, pagina Thema's, tab Thema's op de evaluatiepagina, `lees_themas` en `stel_thema_voor` in Vragen met Opslaan-kaart. F1 en F5 nagelopen met een nepmodel; F2–F4 nog toetsen met het echte model. Bekende beperking: lange documenten worden in delen gelezen, dus een bronnenlijst en verwijzingen in verschillende delen kunnen gemist worden; links in pdf/Word nog niet nagegaan. F4: opnieuw toetsen gebeurt nu bij een gewijzigd thema of met de knop, nog niet vanzelf bij gewijzigde teksten
- 2027-01-02 – spec overgenomen van de branch `feature/agentic` (daar nummer 084) om de functie mee te nemen naar de Rust-versie ([spec 085](../085-rust-gpui/spec.md))
- 2027-01-02 – gebouwd in Rust: het onderdeel Thema's in Instellingen, de tab Thema's op de evaluatiepagina, en voorstellen in Vragen met een knop Opslaan. Getest met een nepmodel en verzonnen gegevens; F2 blijft open tot de twee voorbeelden met het echte model zijn geprobeerd. Verschillen met de Python-versie:
  - thema's beheer je in een onderdeel van Instellingen, niet op een eigen pagina;
  - F4: ook een gewijzigde zelfevaluatie of een gewijzigd bewijsstuk telt als "nog niet getoetst". Daarvoor is er een eigen tabel `theme_checks`; uitkomsten uit de Python-versie worden niet overgenomen, de thema's zelf wel (als de Rust-database voor het eerst wordt gemaakt);
  - een uitkomst "gevonden" telt alleen als het citaat letterlijk in de gelezen tekst staat.
  - Ongewijzigd: lange documenten worden in delen gelezen, dus een bronnenlijst en de verwijzingen ernaar in verschillende delen kunnen gemist worden
