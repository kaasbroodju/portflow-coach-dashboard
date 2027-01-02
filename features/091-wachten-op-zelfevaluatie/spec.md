# 091 – Verzoeken zonder zelfevaluatie verbergen

**Status:** klaar <!-- idee | uitgewerkt | in bouw | klaar -->
**Laatst bijgewerkt:** 2027-01-02

## Doel

Als **coach** of **gildemeester** wil ik dat een evaluatieverzoek waarvan de student de zelfevaluatie nog niet heeft ingevuld, verborgen blijft, zodat ik alleen zie wat ik ook echt kan nakijken.

In Portflow kan een student een verzoek versturen vóór de zelfevaluatie is ingevuld.

## Gebruikers

- [x] Coach
- [x] Gildemeester
- Geen verschil.

## Betrokken begrippen

- Zelfevaluatie, evaluatieverzoek: [begrippen.md](../../docs/begrippen.md)

## Functionele eisen

- [x] **F1 – Verbergen.** Een open verzoek aan de gebruiker zonder ingediende zelfevaluatie staat niet in *Te beoordelen door mij* en telt niet mee in de teller in het menu, *Mijn werkvoorraad* en Vooruit werken ([spec 090](../090-vooruit-werken/spec.md)).
  - *Acceptatie:* gegeven een opgehaalde student met twee open verzoeken, waarvan één met zelfevaluatie, dan is de teller 1 en staat er één in de lijst en in de werkvoorraad.
- [x] **F2 – Wanneer is hij ingediend?** Als er bij het verzoek een zelfevaluatie op een vaardigheid is, of een algemene toelichting van de student.
- [x] **F3 – Niets verdwijnt ongemerkt.** Onder de lijst staat hoeveel verzoeken op de zelfevaluatie wachten. Kan het dashboard het niet weten (de student staat niet in het dashboard, of is sinds het verzoek nog niet opgehaald), dan blijft het verzoek zichtbaar.
- [x] **F4 – Vanzelf terug.** Verversen neemt studenten met zo'n verzoek altijd mee, ook als ze niet op het scherm staan.
- [x] **F5 – Werkvoorraad.** Een verzoek telt vanaf de dag dat de zelfevaluatie is ingediend, want eerder kon je niet nakijken.
- [x] **F6 – Instelling.** In Instellingen › Evaluaties staat de keuze, standaard aan. Uitgezet is alles zoals voorheen.

### Buiten scope

- Verzoeken bij een collega: die ziet het dashboard alleen via de zelfevaluatie.
- De Python-app.

## Schermen

- *Te beoordelen door mij*: onder de kaart een grijze regel, zoals "2 verzoeken wachten nog op de zelfevaluatie van de student.", met een link naar de instelling.
- Instellingen › Evaluaties: een vinkje "Verzoeken zonder zelfevaluatie verbergen".

## Data

- **Bron:** wat Verversen al bewaart: `received_requests`, `evaluations` (soort `self`) en `review_comments` (rol `self`). Geen nieuwe gegevens uit Portflow.
- **Privacy:** ongewijzigd.

## Open vragen

Geen.

## Logboek

- 2027-01-02 – spec aangemaakt op verzoek van de gebruiker en akkoord bevonden
- 2027-01-02 – gebouwd in Rust en getest met verzonnen gegevens (F1–F6)
