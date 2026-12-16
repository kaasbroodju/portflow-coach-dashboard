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

- [x] **F1** – Draait het dashboard voor het eerst met een **nieuwe versie** (een ander versienummer dan bij de laatste volledige ophaalronde), dan start het **zelf een volledige ophaalronde** van alle studenten die niet verborgen zijn, zoals Shift+klik op Verversen. Dat gebeurt zodra er een geldige verbinding met Portflow is; zonder verbinding wacht het tot de gebruiker verbonden is. Er komt geen inlogvenster bij.
  - *Acceptatie:* gegeven een dashboard dat met versie 0.25.0 is opgehaald, wanneer versie 0.26.0 start en verbonden is, dan haalt het alle niet-verborgen studenten volledig op, ook als hun portfolio niet veranderd is.
  - *Acceptatie:* gegeven dezelfde versie als bij de laatste volledige ronde, dan start er bij het opstarten geen extra ronde.
- [x] **F2** – De ronde is te zien zoals een gewone automatische ronde ("Ophalen… 3 van 51 studenten", spec 063, F11). Loopt er al een ronde, dan wacht hij tot die klaar is.
  - *Acceptatie:* gegeven een lopende ronde, dan start de ronde voor de nieuwe versie daarna.
- [x] **F3** – Het versienummer wordt pas bewaard als de ronde **helemaal is afgerond**. Wordt het dashboard tijdens de ronde gesloten of breekt de ronde af, dan volgt bij de volgende start een nieuwe poging; binnen dezelfde start één poging, zodat er geen lus ontstaat.
  - *Acceptatie:* gegeven een ronde die afbreekt, wanneer het dashboard opnieuw start, dan start de volledige ronde opnieuw.
- [x] **F4** – Bij een nieuwe installatie start de eerste ronde zoals nu (spec 019, F2); die telt als volledige ronde voor deze versie, dus er volgt geen tweede.
  - *Acceptatie:* gegeven een nieuwe installatie, wanneer de eerste ronde klaar is, dan start er geen tweede ronde voor de versie.

### Buiten scope

- Verborgen studenten (spec 019, F14): die worden ook nu niet automatisch opgehaald.
- Iets melden of vragen vóór de ronde; de ronde start zonder vraag (de gebruiker kan hem niet stoppen, net als bij automatisch verversen).

## Schermen

Geen nieuw scherm; de knop Verversen toont de voortgang zoals bij een automatische ronde.

## Data

- **Bron:** Portflow API, dezelfde endpoints als Verversen ([architectuur.md](../../docs/architectuur.md#endpoints-die-het-dashboard-gebruikt)).
- **Bewaard:** in de instellingen het versienummer van de laatste volledig afgeronde ronde van alle studenten.
- **Verversen:** eenmaal per nieuwe versie.
- **Privacy:** geen verandering.

## Technische eisen

- De controle draait in de bestaande lus van 30 seconden (spec 063) en na het verbinden (spec 019, F2).

## Open vragen

Geen.

## Logboek

- 2026-12-16 – spec aangemaakt op verzoek van de gebruiker ("zodra er een nieuwe release draait, alle studenten ophalen") en gebouwd. Verborgen studenten en een melding vooraf bewust buiten scope gelaten; aan te passen als de gebruiker dat anders wil.
