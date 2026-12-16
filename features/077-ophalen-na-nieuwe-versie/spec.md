# 077 – Alles ophalen na een nieuwe versie

**Status:** in bouw <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-16

## Doel

Als **coach** of **gildemeester** wil ik dat het dashboard na een nieuwe versie zelf alle studenten volledig ophaalt, zodat wat die versie nieuw uit Portflow leest (bijvoorbeeld de template waarmee een student aan een set wordt gekoppeld, [spec 076](../076-sets-van-vaardigheden/spec.md)) meteen beschikbaar is, zonder dat ik eraan hoef te denken.

Verversen slaat een student over als zijn portfolio niet veranderd is ([spec 047](../047-sneller-verversen/spec.md)). Leest een nieuwe versie meer uit Portflow dan de vorige, dan krijgt een ongewijzigde student die gegevens pas bij Shift+klik. Werken met sets moet voor de gebruiker vanzelf gaan; handmatig ophalen of instellen is de uitzondering.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Voor beide hetzelfde.

## Betrokken begrippen

- Verversen, volledig ophalen (Shift+klik), overslaan van ongewijzigde studenten: [spec 047](../047-sneller-verversen/spec.md)
- Automatisch verversen: [spec 063](../063-live-bijwerken/spec.md)
- Versie van het dashboard: [releases.md](../../docs/releases.md)

## Functionele eisen

- [x] **F1** – Draait het dashboard voor het eerst met een **nieuwe versie** (een ander versienummer dan bij de laatste volledige ophaalronde), dan start het **zelf een volledige ophaalronde** van **alle studenten, ook de verborgen**, zoals Shift+klik op Verversen (dat neemt de verborgen niet mee). Dat gebeurt zodra er een geldige verbinding met Portflow is; zonder verbinding wacht het tot de gebruiker verbonden is. Er komt geen inlogvenster bij.
  - *Acceptatie:* gegeven een dashboard dat met versie 0.25.0 is opgehaald, wanneer versie 0.26.0 start en verbonden is, dan haalt het alle studenten volledig op, ook de verborgen en ook als hun portfolio niet veranderd is.
  - *Acceptatie:* gegeven dezelfde versie als bij de laatste volledige ronde, dan start er bij het opstarten geen extra ronde.
- [x] **F1a** – Een **beta** ([spec 020](../020-installatie/spec.md), B6–B7) telt als nieuwe versie. Een beta houdt het versienummer van de laatste release, dus het dashboard vergelijkt het versienummer samen met de beta-commit ("0.25.0 + beta a1b2c3d"). Na het installeren van een beta, van een andere beta-commit of van een release vanaf een beta volgt dus ook een volledige ronde.
  - *Acceptatie:* gegeven een dashboard dat met versie 0.25.0 is opgehaald, wanneer beta a1b2c3d (na versie 0.25.0) start en verbonden is, dan haalt het alle studenten volledig op; bij de volgende start van dezelfde beta niet.
- [x] **F2** – De ronde is te zien zoals een gewone automatische ronde ("Ophalen… 3 van 51 studenten", spec 063, F11). Loopt er al een ronde, dan wacht hij tot die klaar is.
  - *Acceptatie:* gegeven een lopende ronde, dan start de ronde voor de nieuwe versie daarna.
- [x] **F3** – Het versienummer wordt pas bewaard als de ronde **helemaal is afgerond**. Wordt het dashboard tijdens de ronde gesloten of breekt de ronde af, dan volgt bij de volgende start een nieuwe poging; binnen dezelfde start één poging, zodat er geen lus ontstaat.
  - *Acceptatie:* gegeven een ronde die afbreekt, wanneer het dashboard opnieuw start, dan start de volledige ronde opnieuw.
- [x] **F3a** – Alleen deze ronde bewaart het versienummer; Shift+klik niet, omdat die de verborgen studenten overslaat.
  - *Acceptatie:* gegeven een nieuwe versie, wanneer de gebruiker met Shift+klik ververst, dan volgt de ronde voor de nieuwe versie toch.
- [x] **F4** – Bij een nieuwe installatie start de eerste ronde zoals nu (spec 019, F2); die telt als volledige ronde voor deze versie, dus er volgt geen tweede.
  - *Acceptatie:* gegeven een nieuwe installatie, wanneer de eerste ronde klaar is, dan start er geen tweede ronde voor de versie.

### Buiten scope

- Iets melden of vragen vóór de ronde; de ronde start zonder vraag (de gebruiker kan hem niet stoppen, net als bij automatisch verversen).

## Schermen

Geen nieuw scherm; de knop Verversen toont de voortgang zoals bij een automatische ronde.

## Data

- **Bron:** Portflow API, dezelfde endpoints als Verversen ([architectuur.md](../../docs/architectuur.md#endpoints-die-het-dashboard-gebruikt)).
- **Bewaard:** in de instellingen het versienummer (bij een beta met de commit, F1a) van de laatste volledig afgeronde ronde van alle studenten.
- **Verversen:** eenmaal per nieuwe versie of beta.
- **Privacy:** geen verandering.

## Technische eisen

- De controle draait in de bestaande lus van 30 seconden (spec 063) en na het verbinden (spec 019, F2).

## Open vragen

Geen.

## Logboek

- 2026-12-16 – spec aangemaakt op verzoek van de gebruiker ("zodra er een nieuwe release draait, alle studenten ophalen") en gebouwd. Een melding vooraf bewust buiten scope gelaten.
- 2026-12-16 – op verzoek van de gebruiker ook de verborgen studenten (F1, F3a). Aanleiding: een verborgen afstudeerder kreeg zijn set niet.
- 2026-12-16 – aangevuld door [spec 079](../079-aanvullen-uit-portflow/spec.md): na elke ronde, dus ook deze, vult het dashboard lege velden (semester, coach, gildemeester, gilde) aan uit Portflow.
- 2026-12-16 – F1a op verzoek van de gebruiker en gebouwd: ook na het installeren van een beta een volledige ronde. Aanleiding: na een beta startte er geen ronde, omdat een beta het versienummer van de release houdt. Het bewaarde versienummer heeft nu bij een beta de commit erbij (`updates.build_id`). Tests in `tests/test_fetch_after_update.py`; nog niet geprobeerd op een echte beta-installatie (werkt pas vanaf de beta die deze wijziging zelf bevat).
