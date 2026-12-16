# Sets van vaardigheden (meegeleverd)

De sets die het dashboard bij een nieuwe gebruiker aanmaakt ([spec 076](../features/076-sets-van-vaardigheden/spec.md)). Daarna zijn ze per gebruiker aan te passen op Beheer › Sets; dit bestand verandert dan niet mee. Een set die de gebruiker verwijderde, komt terug met de knop "Meegeleverde sets toevoegen".

Het dashboard leest de drie tabellen hieronder. Houd hun vorm gelijk: één set of één vaardigheid per regel, namen tussen backticks, gescheiden door `;`.

## Sets

- **Vaardigheden** `LEF`: de tien vaardigheden met codes, namen en categorieën uit [vaardigheden-openict.md](vaardigheden-openict.md). `Afstuderen`: de vijf vermogens uit [leeruitkomsten-afstuderen.md](leeruitkomsten-afstuderen.md#overzicht). `Eigen`: de vaardigheden uit de tabel [Eigen vaardigheden](#eigen-vaardigheden).
- **Weergave** `niveaus`: alle niveaus achter elkaar, zoals `1/2` ([voortgangsregels.md](voortgangsregels.md#weergave-per-vaardigheid)). `peilmomenten`: een plek per peilmoment ([voortgangsregels.md](voortgangsregels.md#afstuderen)).
- **Niveaus** van laag naar hoog, als `naam in Portflow = afkorting`. Leeg: startniveau en 1–4, weergegeven als `0`–`4`.
- **Toetsprogramma** `ja`: het toetsprogramma, *semester behaald* en de signalen gelden ([voortgangsregels.md](voortgangsregels.md#toetsprogramma-eisen-per-semester)). Alleen bij Open-ICT.
- **Templates**: de Portflow-templates waaraan het dashboard de set van een student herkent ([API §4.8](portflow-API-reverse-engineer.md#48-get-portfoliosportfolio_idcollections--collecties-gevonden-2026-11-18)). De templates van HU Duaal en de master HCAI zijn nog niet bekend; die studenten krijgen de standaardset, tenzij de gebruiker een set kiest.

De eerste set is de standaardset.

| Set | Vaardigheden | Weergave | Niveaus | Toetsprogramma | Templates |
|---|---|---|---|---|---|
| **Open-ICT** | LEF | niveaus | | ja | `1. Semester 1 Open Propedeuse`; `2. Semester 2 Open Propedeuse`; `3. Semester 1 Open Projecten`; `3. Semester 1 Open Projecten (2e ronde)`; `4. Semester 2 Open Projecten`; `4. Semester 2 Open Projecten (2e ronde)`; `5. Semester 1 Open Innovatie`; `6. Semester 2 Open Innovatie`; `7. Semester 3 Open Innovatie`; `7. Semester 3 Open Innovatie (2e ronde)` |
| **HU Duaal** | LEF | niveaus | | nee | |
| **Master HCAI** | LEF | niveaus | | nee | |
| **Software Development** | Eigen | niveaus | | nee | `SD Semester 3 (2026)`; `SD Semester 4 (2026 sept)` |
| **Afstuderen Open-ICT** | Afstuderen | peilmomenten | `Gestart = G`; `In ontwikkeling = IO`; `Nog niet op niveau = NON`; `Op niveau = ON`; `Boven niveau = BN` | nee | `Afstuderen 25-26`; `Afstuderen - 4e jaar IICT` |

<a id="eigen-vaardigheden"></a>
## Eigen vaardigheden

De vaardigheden van een set met `Eigen` in de kolom Vaardigheden, in hun volgorde. Software Development werkt in semester 3 en 4 met zeven doelen: vier vermogens en drie beroepstaken (opgegeven door de gebruiker, 2026-12-16). De codes `LU1`–`LU7` zijn de bijnamen van de doelen in Portflow (besluit van de gebruiker, 2026-12-16). Bij Afstuderen Open-ICT betekenen `LU1`–`LU5` iets anders; dat botst niet, omdat een student één set heeft en elke set een eigen tabelblok.

| Set | Code | Naam | Categorie |
|---|---|---|---|
| Software Development | LU1 | Onderzoekend vermogen | |
| Software Development | LU2 | Organiserend vermogen | |
| Software Development | LU3 | Interactief vermogen | |
| Software Development | LU4 | Zelflerend vermogen | |
| Software Development | LU5 | Analyseren, ontwerpen en adviseren | |
| Software Development | LU6 | Realiseren | |
| Software Development | LU7 | Manage & control | |

## Doelnamen

Naast de naam van een vaardigheid herkent het dashboard ook deze doelnamen in Portflow. Het begin van een doelnaam is genoeg, als heel woord ([architectuur.md](architectuur.md#endpoints-die-het-dashboard-gebruikt)).

| Set | Code | Doelnamen |
|---|---|---|
| Afstuderen Open-ICT | LU1 | `LU1 - Onderzoekend vermogen`; `Afstuderen S8 LU1` |
| Afstuderen Open-ICT | LU2 | `LU2 - Organiserend vermogen`; `Afstuderen S8 LU2` |
| Afstuderen Open-ICT | LU3 | `LU3 - Interactief vermogen`; `Afstuderen S8 LU3` |
| Afstuderen Open-ICT | LU4 | `LU4 - Zelflerend vermogen`; `LU4 - (Zelf)lerend vermogen`; `Afstuderen S8 LU4` |
| Afstuderen Open-ICT | LU5 | `LU5 - Vakbekwaamheid`; `Afstuderen S8 LU5` |
| Software Development | LU1 | `SD S3 - Onderzoekend Vermogen`; `SD S4 - 1. Onderzoekend vermogen` |
| Software Development | LU2 | `SD S3 - Organiserend Vermogen`; `SD S4 - 2. Organiserend vermogen` |
| Software Development | LU3 | `SD S3 - Interactief Vermogen`; `SD S4 - 3. Interactief vermogen` |
| Software Development | LU4 | `SD S3 - Zelflerend Vermogen`; `SD S4 - 4. Zelflerend vermogen` |
| Software Development | LU5 | `SD S3 - Analyseren, Ontwerpen en Adviseren`; `SD S4 - 5. Analyseren, Ontwerpen & Adviseren` |
| Software Development | LU6 | `SD S3 - Realiseren`; `SD S4 - 6. Realiseren` |
| Software Development | LU7 | `SD S3 - Manage & Control`; `SD S4 - 7. Manage & Control` |
