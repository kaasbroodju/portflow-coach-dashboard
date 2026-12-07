# 064 – Gebruikersmenu rechtsboven met Portflow-foto

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2026-12-07

## Doel

Als **coach** of **gildemeester** wil ik mijn naam en het gebruikersmenu rechtsboven vinden, met mijn eigen Portflow-profielfoto als avatar, zodat het dashboard werkt zoals de meeste webapps en ik mezelf direct herken.

Nu staat de gebruiker met het menu (Namen verbergen, Dashboard afsluiten, versie) onderin de zijbalk ([spec 002](../002-app-schil/spec.md), F6; [spec 020](../020-installatie/spec.md), I5; [spec 033](../033-namen-verbergen/spec.md)). Rechtsboven staat alleen een avatar met initialen, zonder functie ([spec 002](../002-app-schil/spec.md), F7).

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Geen vaardigheden of niveaus.

## Functionele eisen

- [x] **F1 – Weg uit de zijbalk.** Onderin de zijbalk staan geen naam en geen menu meer.
  - *Acceptatie:* gegeven elke pagina, dan staat onderin de zijbalk geen gebruiker en geen menu.
- [x] **F2 – Menu achter de avatar rechtsboven.** Een klik op de avatar rechtsboven in de bovenbalk opent een menu met, van boven naar beneden: de naam van de gebruiker (of "Gebruiker" zolang die onbekend is), de schakelaar **"Namen verbergen"**, **"Dashboard afsluiten"** en het versienummer. Het menu werkt zoals het oude menu, ook zonder JavaScript.
  - *Acceptatie:* gegeven een verbonden gebruiker, wanneer ik op de avatar klik, dan zie ik mijn naam, "Namen verbergen", "Dashboard afsluiten" en "Versie …"; beide knoppen doen hetzelfde als voorheen.
- [x] **F3 – Portflow-foto als avatar.** De avatar toont de profielfoto van de gebruiker uit Portflow. Zonder foto (nog niet verbonden, geen foto in Portflow, ophalen mislukt) blijven de initialen, of het neutrale icoon zolang de naam onbekend is.
  - *Acceptatie:* gegeven een gebruiker met een foto in Portflow, na verbinden staat die foto rond in de bovenbalk; gegeven geen foto, dan staan de initialen er.
- [x] **F4 – Foto bijwerken.** De foto wordt opnieuw opgehaald bij elk (her)verbinden, net als de naam, en bij het opstarten van het dashboard (ook als er niet opnieuw ingelogd hoeft te worden).
  - *Acceptatie:* gegeven een nieuwe foto in Portflow, na opnieuw verbinden staat de nieuwe foto in het dashboard.

### Buiten scope

- Foto's van studenten of collega's.
- Rollen ("Coach · Gildemeester") onder de naam.

## Schermen

Geen eigen ontwerp. Bovenbalk zoals in [`screenshots/kompas-dashboard-ontwerp.png`](../../screenshots/kompas-dashboard-ontwerp.png) (avatar rechtsboven); het menu krijgt de stijl van het huidige zijbalkmenu, maar licht (zoals de bovenbalk) en rechts uitgelijnd onder de avatar.

- Klik buiten het menu of Escape sluit het.
- Hover op de avatar toont de naam.

## Data

- **Bron:** Portflow API – `GET /portfolios/{eigen portfolio-id}` (hetzelfde verzoek dat nu de naam ophaalt), veld `user.profile_picture_url`.
- **Benodigde velden:** `user.profile_picture_url`.
- **Verversen:** bij elk (her)verbinden en bij het opstarten (F4).
- **Privacy:** alleen de foto van de gebruiker zelf, alleen voor hem zichtbaar. De URL is een tijdelijke S3-link ([API-beschrijving](../../docs/portflow-API-reverse-engineer.md), bekende beperking 5); daarom slaat het dashboard de **afbeelding zelf** op in de lokale database en serveert die vanaf de eigen server. De browser laadt niets van buiten.

## Technische eisen

- De afbeelding komt in de tabel `settings` (of een eigen tabel) in de lokale database, niet in git; een reservekopie mag hem bevatten (het is geen geheim).
- Maximaal ~1 MB; groter of geen afbeelding (`image/*`) → niet opslaan, initialen tonen.
- Eén template voor de avatar rechtsboven; `_sidebar_user.html` vervalt.

## Open vragen

- [x] Alleen de foto rechtsboven, of de foto met je naam ernaast? → **Alleen de foto**; de naam staat bovenaan in het menu en bij hover.
- [x] Moet de verbindingsstatus van Portflow ook in het menu? → **Nee**, die blijft een losse knop in de bovenbalk.

## Logboek

- 2026-12-07 – spec aangemaakt op verzoek van de gebruiker
- 2026-12-07 – open vragen beantwoord (alleen foto; status blijft los); status in bouw
- 2026-12-07 – gebouwd: menu van de zijbalk naar de avatar rechtsboven; foto via `user.profile_picture_url` van het eigen portfolio, opgeslagen als `portflow_user_picture` in `settings` en geserveerd op `/portflow/foto`; blijft bij "Alles verwijderen". Getest met tests en het ophalen van de foto met een echt account gecontroleerd; nog niet in de browser bekeken
- 2026-12-07 – op melding van de gebruiker: de foto kwam niet na opnieuw opstarten met een nog geldig token; F4 uitgebreid met ophalen bij het opstarten
