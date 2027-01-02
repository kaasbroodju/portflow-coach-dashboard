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

- [x] **F1 – Verbergen.** Een open verzoek aan de gebruiker zonder ingediende zelfevaluatie staat niet in *Te beoordelen door mij* en telt niet mee in de teller in het menu, *Mijn werkvoorraad*, de `?` in de tabellen, *Evaluaties per week* en Vooruit werken ([spec 090](../090-vooruit-werken/spec.md)).
  - *Acceptatie:* gegeven een opgehaalde student met twee open verzoeken, waarvan één met zelfevaluatie, dan is de teller 1 en staat er één in de lijst en in de werkvoorraad.
- [x] **F2 – Wanneer is hij ingediend?** Portflow zegt het: bij elk open verzoek staat de status van de student zelf ([API §4.14](../../docs/portflow-API-reverse-engineer.md)). *Niet begonnen* en *in uitvoering* betekenen: nog niet ingediend. De regels in `evaluations` zeggen het niet, want die maakt Verversen bij een open verzoek ook zonder zelfevaluatie ([spec 046](../046-ingediend-bij-collega/spec.md), F12).
- [x] **F3 – Niets verdwijnt ongemerkt.** Onder de lijst staat hoeveel verzoeken op de zelfevaluatie wachten. Kan het dashboard het niet weten (de student staat niet in het dashboard, is sinds het verzoek nog niet opgehaald, of Portflow noemt de student niet bij de ontvangers), dan blijft het verzoek zichtbaar.
- [x] **F4 – Vanzelf terug.** Verversen neemt studenten met zo'n verzoek altijd mee, ook als ze niet op het scherm staan.
- [x] **F5 – Werkvoorraad.** Een verzoek telt vanaf de dag dat de zelfevaluatie is ingediend, want eerder kon je niet nakijken.
- [x] **F6 – Tonen en verbergen.** Achter de regel van F3 staat een link **Tonen**. Die zet de verborgen verzoeken grijs onder de regel, in dezelfde kaart; de link heet dan **Verbergen** en blijft op dezelfde plek. Ook getoond tellen ze niet mee (F1). Na een herstart zijn ze weer verborgen. *(Gewijzigd op 2027-01-02 op verzoek van de gebruiker; eerst was dit een vinkje in Instellingen › Evaluaties.)*

### Buiten scope

- Verzoeken bij een collega: die ziet het dashboard alleen via de zelfevaluatie.
- De Python-app.

## Schermen

- *Te beoordelen door mij*: onder in de kaart een grijze regel, zoals "2 verzoeken wachten nog op de zelfevaluatie van de student.", met de link van F6.

## Data

- **Bron:** `GET …/requests/{id}/results`, dat Verversen al ophaalt. De verzoeken zonder ingediende zelfevaluatie staan in de tabel `unfinished_requests` (alleen Rust).
- **Privacy:** ongewijzigd.

## Open vragen

Geen.

## Logboek

- 2027-01-02 – spec aangemaakt op verzoek van de gebruiker en akkoord bevonden
- 2027-01-02 – gebouwd in Rust en getest met verzonnen gegevens (F1–F6)
- 2027-01-02 – fout gemeld door de gebruiker: verzoeken zonder zelfevaluatie bleven staan. Het filter keek naar regels die Verversen zelf maakt (046, F12). Nu telt de status van de student in Portflow (F2), ook voor de tabellen en diagrammen (F1). Na het bijwerken haalt de eerste keer Verversen iedereen één keer volledig op
- 2027-01-02 – de instelling is vervangen door de link Tonen/Verbergen (F6)
