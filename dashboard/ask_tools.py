"""What the AI of the page Vragen can look up (spec 083, F8, F9): a fixed list of read-only functions.

The database connection of these functions cannot write and cannot read the settings (Portflow token,
Claude key) or the attendance. Nothing here knows about a language model, except `beoordeel_teksten`,
that gets a `judge` function. Function names, arguments and results are Dutch: the model reads them.
"""

import json
import re
import sqlite3
from datetime import date
from pathlib import Path

from . import lef, notes, overview, search_index
from .evaluation_page import mentions_in_order
from .evidence import plain_text
from .progress import name_key
from .requests_to_review import OPEN_STATUSES
from .skills import NAMES, SKILLS

BLOCKED_TABLES = {"settings", "meetings", "attendance"}
ALLOWED_ACTIONS = {sqlite3.SQLITE_SELECT, sqlite3.SQLITE_READ, sqlite3.SQLITE_FUNCTION, sqlite3.SQLITE_RECURSIVE}
RELATED = 5            # at most so many results on meaning, next to those with the words in them
PAGE = 15              # results per answer; the total is always given
MANY_TEXTS = 20        # F7: more texts to read one by one than this: the user is asked first
EXCERPT = 280          # characters of a text in a list
MAX_TEXT = 6000        # characters of one text that is read completely
ME = {"ik", "mij", "mijzelf", "me", "jou", "gebruiker", "de gebruiker"}


class ToolError(Exception):
    """A message for the model (Dutch), so it can try again."""


def _guard(action, arg1, arg2, _database, _trigger):
    if action == sqlite3.SQLITE_PRAGMA and arg1 == "data_version" and arg2 is None:
        return sqlite3.SQLITE_OK    # the word index (FTS5) reads this itself to see whether the file changed
    if action not in ALLOWED_ACTIONS or (action == sqlite3.SQLITE_READ and arg1 in BLOCKED_TABLES):
        return sqlite3.SQLITE_DENY
    return sqlite3.SQLITE_OK


def open_read_only(path: str, guarded: bool = True) -> sqlite3.Connection:
    """F9: SQLite itself refuses to write (mode=ro); guarded: also no settings and no attendance."""
    conn = sqlite3.connect(f"{Path(path).resolve().as_uri()}?mode=ro", uri=True, check_same_thread=False)
    conn.row_factory = sqlite3.Row
    if guarded:
        conn.set_authorizer(_guard)
    return conn


# The functions as the model sees them ----------------------------------------------------------------

def _text(description: str = "", **extra) -> dict:
    return {"type": "string", **({"description": description} if description else {}), **extra}


def _number(description: str = "") -> dict:
    return {"type": "integer", **({"description": description} if description else {})}


_STUDENT = _text("(deel van) de naam van de student")
_PERIOD = {"vanaf": _text("datum JJJJ-MM-DD"), "tot_en_met": _text("datum JJJJ-MM-DD")}
_WORDS = _text("zoekwoorden die letterlijk in de tekst staan; meerdere mogelijkheden scheiden met een komma")
_PAGE = _number("volgende bladzijde met resultaten, begint bij 1")
_EVALUATIONS = {"vaardigheid": _text(enum=SKILLS), "student": _STUDENT,
                "beoordelaar": _text("wie beoordeelde: 'ik' voor de gebruiker, of een naam"),
                "niveau": _number("behaald niveau 0-4 (0 = startniveau)"),
                "status": _text(enum=["beoordeeld", "wacht op mij"]), **_PERIOD}


def _spec(name: str, description: str, properties: dict, required: tuple = ()) -> dict:
    return {"type": "function", "function": {"name": name, "description": description, "parameters": {
        "type": "object", "properties": properties, "required": list(required)}}}


SPECS = [
    _spec("zoek_studenten", "Zoek studenten op naam, project (squad), semester, gilde of coach.",
          {"naam": _STUDENT, "squad": _text(), "semester": _number(), "gilde": _text("code of naam"),
           "coach": _text("'ik' of een naam")}),
    _spec("zoek_evaluaties", "Zoek evaluaties. Geeft per vaardigheid een stukje van de zelfevaluatie van de student en "
          "van de beoordeling. Voor een kenmerk dat niet letterlijk in de tekst hoeft te staan (een model, aanpak of "
          "onderwerp): gebruik beoordeel_teksten.", {**_EVALUATIONS, "zoekwoorden": _WORDS, "bladzijde": _PAGE}),
    _spec("beoordeel_teksten", "Leest zelfevaluaties van studenten één voor één en bepaalt welke aan een criterium "
          "voldoen, ook als het woord er niet letterlijk staat. Geeft ook de beoordeling van de gebruiker.",
          {"criterium": _text("waar de tekst aan moet voldoen, in de eigen woorden van de gebruiker; leg begrippen niet "
                              "uit en voeg niets toe"), **_EVALUATIONS}, ("criterium",)),
    _spec("lees_evaluatie", "Lees één evaluatie volledig: toelichting, zelfevaluatie en beoordelingen.",
          {"nummer": _text("het nummer uit een zoekresultaat, zoals E12-RE")}, ("nummer",)),
    _spec("zoek_feedback", "Zoek feedbackvragen, opmerkingen en reacties bij bewijsstukken.",
          {"student": _STUDENT, "schrijver": _text("'ik' of een naam"), "zoekwoorden": _WORDS, **_PERIOD, "bladzijde": _PAGE}),
    _spec("zoek_notities", "Zoek de notities van de gebruiker over een student of project (squad).",
          {"over": _text("(deel van) de naam van de student of het project"), "zoekwoorden": _WORDS, **_PERIOD,
           "bladzijde": _PAGE}),
    _spec("zoek_bewijsstukken", "Zoek bewijsstukken in het portfolio van studenten, op naam van het bewijsstuk.",
          {"student": _STUDENT, "vaardigheid": _text(enum=SKILLS), "zoekwoorden": _WORDS, "bladzijde": _PAGE}),
    _spec("lees_bewijsstuk", "Lees de inhoud van één bewijsstuk uit Portflow.",
          {"nummer": _text("het nummer uit zoek_bewijsstukken, zoals B3-45")}, ("nummer",)),
    _spec("lees_voortgang", "De behaalde niveaus per vaardigheid en de open evaluaties van een student.",
          {"student": _STUDENT}, ("student",)),
    _spec("lees_lef", "De letterlijke LEF-tekst (de maatstaf) van een vaardigheid op een niveau.",
          {"vaardigheid": _text(enum=SKILLS), "niveau": _number("1-4")}, ("vaardigheid", "niveau")),
    _spec("zoek_concepten", "De eigen beoordelingen van de gebruiker die nog niet ingediend zijn.", {"student": _STUDENT}),
    _spec("lees_themas", "De thema's van de gebruiker: waar die bij een vaardigheid altijd naar kijkt.", {}),
    _spec("stel_thema_voor", "Doe de gebruiker een voorstel voor een thema: een nieuw thema, een verbeterd thema (vervangt) of "
          "een thema om te verwijderen. Er wordt niets bewaard; de gebruiker beslist. Onderbouw het voorstel in je antwoord "
          "met de feedback van de gebruiker die je hebt gevonden.",
          {"titel": _text("kort"), "beschrijving": _text("waar de gebruiker naar kijkt, in diens eigen woorden"),
           "vaardigheden": _text("codes gescheiden door een komma, zoals OC,JKO"),
           "vervangt": _number("het nummer van een bestaand thema dat dit voorstel vervangt"),
           "verwijderen": _text("'ja' als het voorstel is om het thema bij vervangt te verwijderen", enum=["ja", "nee"])},
          ("titel", "beschrijving", "vaardigheden")),
]
PARAMETERS = {s["function"]["name"]: s["function"]["parameters"] for s in SPECS}


def words_of(value: str | None) -> list[str]:
    """Alternatives, separated by commas. A single word loses its ending, so "testen" also finds "test"."""
    words = [w for w in (name_key(part) for part in (value or "").split(",")) if w]
    return [w if " " in w else search_index.stem(w) for w in words]


def excerpt(text: str, words: list[str] = (), size: int = EXCERPT) -> str:
    """The beginning of a text, or the part around the first search word."""
    text = " ".join((text or "").split())
    if len(text) <= size:
        return text
    at = min((i for i in (text.casefold().find(w) for w in words) if i >= 0), default=0)
    start = max(0, min(at - size // 3, len(text) - size))
    return ("…" if start else "") + text[start:start + size].strip() + ("…" if start + size < len(text) else "")


def _cut(text: str) -> str:
    return text if len(text) <= MAX_TEXT else text[:MAX_TEXT] + "… (ingekort)"


def _outside(day: str, start: str | None, end: str | None) -> bool:
    return bool((start and day < start) or (end and day > end))


class Tools:
    """The functions for one question. `seen` has every result number that was really found (F5)."""

    def __init__(self, database: str, today: date | None = None, *, read_evidence=None, judge=None, stopped=None,
                 embed_query=None, confirm=None, on_text=None):
        self.database, self.today = database, today or date.today()
        self.read_evidence = read_evidence    # (student_id, evidence_id) -> text, live from Portflow
        self.judge = judge                    # (criterion, text) -> {"uitkomst", "citaat"}
        self.stopped = stopped or (lambda: False)
        self.embed_query = embed_query        # text -> (vector, model) or None: then only the words count (F13)
        self.confirm = confirm                # F7: number of texts -> how many to read (the best candidates first)
        self.on_text = on_text or (lambda read, total: None)
        self.conn = open_read_only(database)
        own = open_read_only(database, guarded=False)   # the dashboard itself looks up who "ik" is
        try:
            row = own.execute("SELECT value FROM settings WHERE key = 'portflow_user_name'").fetchone()
            self.notes_on = notes.enabled(own)
            self.semester = overview.semester_period(own, self.today)[:2]
        finally:
            own.close()
        self.me = row["value"] if row else None
        self.seen: dict[str, dict] = {}
        self.matches: dict[str, dict] = {}    # F7: number -> outcome, for the cards
        self.proposals: list[dict] = []        # spec 084, F5: not saved; the user decides

    def close(self) -> None:
        self.conn.close()

    # Calling ---------------------------------------------------------------------------------------

    def call(self, name: str, arguments) -> dict:
        """Run one function. A mistake of the model comes back as {"fout": ...}."""
        if name not in PARAMETERS:
            return {"fout": f"De functie {name} bestaat niet. Kies uit: {', '.join(PARAMETERS)}."}
        try:
            return getattr(self, name)(**self._check(name, arguments))
        except ToolError as error:
            return {"fout": str(error)}

    def _check(self, name: str, arguments) -> dict:
        if not isinstance(arguments, dict):
            raise ToolError("De waarden moeten een object zijn.")
        known, result = PARAMETERS[name]["properties"], {}
        for key, value in arguments.items():
            if key not in known:
                raise ToolError(f"{name} kent '{key}' niet. Wel: {', '.join(known)}.")
            if value is None or value == "":
                continue
            rule = known[key]
            if rule["type"] == "integer":
                try:
                    value = int(value)
                except (TypeError, ValueError):
                    raise ToolError(f"'{key}' moet een getal zijn.") from None
            else:
                value = str(value).strip()
                if "enum" in rule and value not in rule["enum"]:
                    raise ToolError(f"'{key}' moet een van deze zijn: {', '.join(rule['enum'])}.")
                if key in _PERIOD:
                    try:
                        value = date.fromisoformat(value).isoformat()
                    except ValueError:
                        raise ToolError(f"'{key}' moet een datum zijn als JJJJ-MM-DD.") from None
            result[key] = value
        missing = [k for k in PARAMETERS[name]["required"] if k not in result]
        if missing:
            raise ToolError(f"{name} heeft nog nodig: {', '.join(missing)}.")
        return result

    # Shared ----------------------------------------------------------------------------------------

    def _person(self, value: str | None):
        """A check on a name; "ik" is the user."""
        if not value:
            return lambda name: True
        if name_key(value) in ME:
            if not self.me:
                raise ToolError("Het dashboard weet nog niet wie de gebruiker is: verbind eerst met Portflow.")
            mine = name_key(self.me)
            return lambda name: name_key(name) == mine
        key = name_key(value)
        return lambda name: key in name_key(name)

    def _students(self, value: str | None) -> dict[int, str] | None:
        """Student ids with their name, or None for everyone. Unknown: an error, not an empty result."""
        if not value:
            return None
        key = name_key(value)
        found = {r["id"]: r["name"] for r in self.conn.execute("SELECT id, name FROM students") if key in name_key(r["name"])}
        if not found:
            raise ToolError(f"Geen student gevonden met de naam '{value}'.")
        return found

    def _order(self, query: str, *sources: str) -> dict[str, int]:
        """F13: the place of every number that the search index knows for this query, best first."""
        vector, model = (self.embed_query(query) if self.embed_query else None) or (None, None)
        return {number: place for place, number in
                enumerate(search_index.ranking(self.conn, query, vector, model, sources))}

    def _with_related(self, result: dict, rows: list[dict], listed: list[dict], query: str | None, page: int, *sources: str) -> dict:
        """Few results with the words in them: also the nearest others, marked as such."""
        if not query or page > 1 or len(listed) >= RELATED or not self.embed_query:
            return result
        order, known = self._order(query, *sources), {row["nummer"] for row in listed}
        related = sorted((r for r in rows if r["nummer"] in order and r["nummer"] not in known), key=lambda r: order[r["nummer"]])
        if related:
            result["verwant"] = related[:RELATED]
            result["let_op"] = ("De zoekwoorden staan niet letterlijk in de teksten onder 'verwant'; die lijken er qua betekenis "
                                "op. Controleer of ze echt passen.")
            self.seen.update({row["nummer"]: row for row in related[:RELATED]})
        return result

    def _listed(self, rows: list[dict], page: int = 1) -> dict:
        page = max(1, page)
        shown = rows[(page - 1) * PAGE:page * PAGE]
        self.seen.update({row["nummer"]: row for row in shown})
        result = {"totaal": len(rows), "resultaten": shown}
        if len(rows) > page * PAGE:
            result["let_op"] = f"Er zijn meer resultaten; vraag bladzijde {page + 1}."
        if not rows:
            result["let_op"] = "Niets gevonden. Probeer andere woorden of minder voorwaarden voordat je zegt dat het er niet is."
        return result

    def _author(self, name: str | None) -> str:
        return "ik (de gebruiker)" if self.me and name_key(name) == name_key(self.me) else (name or "onbekend")

    # Evaluations -----------------------------------------------------------------------------------

    def _evaluations(self, vaardigheid=None, student=None, beoordelaar=None, niveau=None, status=None, vanaf=None,
                     tot_en_met=None) -> list[dict]:
        """One item per request and skill, newest first, with the complete texts."""
        if status == "wacht op mij":   # not assessed yet, so an assessor (often "ik") would exclude everything
            beoordelaar = niveau = None
        students, by = self._students(student), self._person(beoordelaar)
        waiting = {r[0] for r in self.conn.execute(
            f"SELECT review_request_id FROM received_requests WHERE status IN ({', '.join('?' * len(OPEN_STATUSES))})",
            OPEN_STATUSES)}
        groups: dict[str, dict] = {}
        for r in self.conn.execute("SELECT e.*, s.name AS student FROM evaluations e JOIN students s ON s.id = e.student_id "
                                   "ORDER BY e.date, e.id"):
            if (vaardigheid and r["skill"] != vaardigheid) or (students is not None and r["student_id"] not in students):
                continue
            number = f"E{r['review_request_id']}-{r['skill']}" if r["review_request_id"] else f"L{r['id']}"
            item = groups.setdefault(number, {
                "nummer": number, "student": r["student"], "student_id": r["student_id"], "vaardigheid": r["skill"],
                "titel": r["review_request_title"] or "", "datum": "", "zelf": "", "self_html": "", "beoordelingen": [],
                "request_id": r["review_request_id"]})
            if r["kind"] == "self":
                item["zelf"], item["self_html"] = plain_text(r["text"] or ""), r["text"] or ""
                item["datum"] = item["datum"] or r["date"][:10]
            else:
                item["beoordelingen"].append({"door": self._author(r["assessor"]), "naam": r["assessor"], "niveau": r["level"],
                                              "datum": r["date"][:10], "tekst": plain_text(r["text"] or "")})
                item["datum"] = r["date"][:10]
        result = []
        for item in groups.values():
            own = [b for b in item["beoordelingen"] if by(b["naam"])]
            if (beoordelaar or status == "beoordeeld") and not own:
                continue
            if niveau is not None and not any(str(b["niveau"]) == str(niveau) for b in own):
                continue
            if status == "wacht op mij" and item["request_id"] not in waiting:
                continue
            if not _outside(item["datum"], vanaf, tot_en_met):
                result.append(item)
        return sorted(result, key=lambda i: i["datum"], reverse=True)

    def _short(self, item: dict, words: list[str] = ()) -> dict:
        return {"nummer": item["nummer"], "student": item["student"], "vaardigheid": item["vaardigheid"],
                "titel": item["titel"], "datum": item["datum"], "zelfevaluatie": excerpt(item["zelf"], words),
                "beoordelingen": [{"door": b["door"], "niveau": b["niveau"], "tekst": excerpt(b["tekst"], words)}
                                  for b in item["beoordelingen"]]}

    def zoek_evaluaties(self, zoekwoorden=None, bladzijde=1, **filters) -> dict:
        words, every = words_of(zoekwoorden), self._evaluations(**filters)
        found = [i for i in every if not words or any(w in name_key(" ".join(
            [i["zelf"], i["titel"], *(b["tekst"] for b in i["beoordelingen"])])) for w in words)]
        result = self._listed([self._short(i, words) for i in found], bladzijde)
        return self._with_related(result, [self._short(i) for i in every], found, zoekwoorden, bladzijde, "self", "assessment")

    def beoordeel_teksten(self, criterium, **filters) -> dict:
        """F7: every text apart. A quote that is not in the text turns "ja" into "mogelijk"."""
        if self.judge is None:
            raise ToolError("Teksten beoordelen kan nu niet.")
        items = self._evaluations(**filters)
        order = self._order(criterium, "self")   # the best candidates first; the others still get their turn (F13)
        texts = sorted((i for i in items if i["zelf"]), key=lambda i: order.get(i["nummer"], len(order)))
        every = len(texts)
        if every > MANY_TEXTS and self.confirm:
            texts = texts[:self.confirm(every)]
        found, read = {"ja": [], "mogelijk": []}, 0
        self.on_text(0, len(texts))
        for item in texts:
            if self.stopped():
                break
            outcome = self.judge(criterium, item["zelf"])
            read += 1
            verdict, quote = outcome.get("uitkomst"), " ".join(str(outcome.get("citaat") or "").strip(' "“”').split())
            literal = bool(quote) and quote.casefold() in " ".join(item["zelf"].split()).casefold()
            if verdict == "ja" and not literal:
                verdict = "mogelijk"
            if verdict in found:
                row = {**self._short(item), "uitkomst": verdict, "citaat": quote if literal else ""}
                found[verdict].append(row)
                self.seen[row["nummer"]] = row
                self.matches[row["nummer"]] = {**row, "criterium": criterium}
            self.on_text(read, len(texts))
        result = {"gelezen": read, "totaal": len(items), "voldoet": found["ja"], "mogelijk": found["mogelijk"]}
        if len(items) > every:
            result["zonder_tekst"] = len(items) - every
        if read < len(texts):
            result["let_op"] = f"Gestopt na {read} van {len(texts)}."
        elif len(texts) < every:
            result["let_op"] = f"Alleen de {read} beste kandidaten van de {every} teksten zijn gelezen."
        return result

    def lees_evaluatie(self, nummer) -> dict:
        item = next((i for i in self._evaluations() if i["nummer"].casefold() == nummer.casefold()), None)
        if item is None:
            raise ToolError(f"Evaluatie {nummer} bestaat niet. Gebruik een nummer uit zoek_evaluaties.")
        self.seen[item["nummer"]] = self._short(item)
        request = (item["request_id"],)
        note = self.conn.execute("SELECT note FROM request_notes WHERE review_request_id = ?", request).fetchone()
        general = self.conn.execute("SELECT * FROM review_comments WHERE review_request_id = ? ORDER BY date", request)
        return {"nummer": item["nummer"], "student": item["student"], "vaardigheid": item["vaardigheid"],
                "titel": item["titel"], "datum": item["datum"],
                "toelichting_bij_verzoek": _cut(plain_text(note["note"])) if note else "",
                "algemene_toelichtingen": [{"door": self._author(r["author"]), "datum": r["date"][:10],
                                            "tekst": _cut(plain_text(r["text"]))} for r in general],
                "zelfevaluatie": _cut(item["zelf"]),
                "genoemde_bewijsstukken": [{"nummer": f"B{item['student_id']}-{i}", "naam": label}
                                           for i, label in mentions_in_order([item["self_html"]])],
                "beoordelingen": [{"door": b["door"], "niveau": b["niveau"], "datum": b["datum"], "tekst": _cut(b["tekst"])}
                                  for b in item["beoordelingen"]]}

    # Feedback, notes, evidence ------------------------------------------------------------------------

    def zoek_feedback(self, student=None, schrijver=None, zoekwoorden=None, vanaf=None, tot_en_met=None, bladzijde=1) -> dict:
        students, by, words, every = self._students(student), self._person(schrijver), words_of(zoekwoorden), []
        for r in self.conn.execute(
                "SELECT c.*, s.name AS student, i.name AS evidence, p.text AS question FROM evidence_comments c "
                "JOIN students s ON s.id = c.student_id "
                "LEFT JOIN evidence_items i ON i.student_id = c.student_id AND i.evidence_id = c.evidence_id "
                "LEFT JOIN evidence_comments p ON p.comment_id = c.parent_id ORDER BY c.created_at DESC"):
            text, day = plain_text(r["text"]), r["created_at"][:10]
            if (students is not None and r["student_id"] not in students) or not by(r["author_name"]) \
                    or _outside(day, vanaf, tot_en_met):
                continue
            row = {"nummer": f"F{r['comment_id']}", "student": r["student"], "bewijsstuk": r["evidence"] or "", "datum": day,
                   "door": self._author(r["author_name"]), "tekst": excerpt(text, words, 600)}
            if r["question"]:
                row["reactie_op"] = excerpt(plain_text(r["question"]))
            every.append((row, name_key(text)))
        found = [row for row, text in every if not words or any(w in text for w in words)]
        result = self._with_related(self._listed(found, bladzijde), [row for row, _ in every], found, zoekwoorden, bladzijde, "feedback")
        if not found:
            result["let_op"] = result.get("let_op", "") + (" Dit is alleen de feedback bij bewijsstukken. Wat iemand bij een evaluatie "
                                                           "schreef, staat in zoek_evaluaties.")
        return result

    def zoek_notities(self, over=None, zoekwoorden=None, vanaf=None, tot_en_met=None, bladzijde=1) -> dict:
        if not self.notes_on:   # spec 058, F17
            raise ToolError("De gebruiker heeft notities uitgezet in Instellingen. Zeg dat, en zoek verder in iets anders.")
        key, words, found = name_key(over), words_of(zoekwoorden), []
        if key and not any(key in name_key(" ".join(v or "" for v in r)) for r in self.conn.execute(
                "SELECT name, '' FROM students UNION ALL SELECT full_name, display_name FROM squads")):
            raise ToolError(f"Er is geen student of project dat '{over}' heet. Is het een onderwerp, zoek dan met zoekwoorden, "
                            "zonder 'over'.")
        for r in self.conn.execute(
                "SELECT n.*, s.name AS student, q.full_name AS squad, q.display_name AS shown FROM notes n "
                "LEFT JOIN students s ON s.id = n.student_id LEFT JOIN squads q ON q.id = n.squad_id ORDER BY n.created_at DESC"):
            day = r["created_at"][:10]
            if (key and key not in name_key(f"{r['student'] or ''} {r['squad'] or ''} {r['shown'] or ''}")) \
                    or (words and not any(w in name_key(r["text"]) for w in words)) or _outside(day, vanaf, tot_en_met):
                continue
            found.append({"nummer": f"N{r['id']}", "over": r["student"] or r["shown"] or r["squad"], "datum": day,
                          "tekst": excerpt(r["text"], words, 1200)})
        result = self._listed(found, bladzijde)
        if not found:
            result["let_op"] += (" Dit zijn alleen de losse notities. Wat de gebruiker bij een evaluatie schreef, staat in "
                                 "zoek_evaluaties, en bij een bewijsstuk in zoek_feedback.")
        return result

    def zoek_bewijsstukken(self, student=None, vaardigheid=None, zoekwoorden=None, bladzijde=1) -> dict:
        students, words, every = self._students(student), words_of(zoekwoorden), []
        for r in self.conn.execute("SELECT i.*, s.name AS student FROM evidence_items i JOIN students s ON s.id = i.student_id "
                                   "ORDER BY i.created_at DESC"):
            if (students is not None and r["student_id"] not in students) \
                    or (vaardigheid and vaardigheid not in r["skills"].split(",")):
                continue
            every.append(({"nummer": f"B{r['student_id']}-{r['evidence_id']}", "student": r["student"], "naam": r["name"],
                           "soort": r["kind"], "vaardigheden": r["skills"], "toegevoegd": r["created_at"][:10]},
                          name_key(f"{r['name']} {r['collections']}")))
        found = [row for row, text in every if not words or any(w in text for w in words)]
        result = self._with_related(self._listed(found, bladzijde), [row for row, _ in every], found, zoekwoorden, bladzijde, "evidence")
        # F6: the evidence of a student is only known after his page was opened once.
        fetched = {r[0] for r in self.conn.execute("SELECT student_id FROM evidence_fetches")}
        wanted = students or {r["id"]: r["name"] for r in self.conn.execute("SELECT id, name FROM students")}
        missing = [i for i in wanted if i not in fetched]
        if missing:
            result["niet_bekeken"] = f"Van {len(missing)} van de {len(wanted)} studenten zijn de bewijsstukken nog nooit opgehaald."
        return result

    def lees_bewijsstuk(self, nummer) -> dict:
        match = re.fullmatch(r"B(\d+)-(\d+)", nummer.upper())
        ids = (int(match.group(1)), int(match.group(2))) if match else (0, 0)
        row = self.conn.execute("SELECT i.name, s.name AS student FROM evidence_items i JOIN students s ON s.id = i.student_id "
                                "WHERE i.student_id = ? AND i.evidence_id = ?", ids).fetchone()
        if not row:
            raise ToolError(f"Bewijsstuk {nummer} bestaat niet. Gebruik een nummer uit zoek_bewijsstukken.")
        text = self.read_evidence(*ids) if self.read_evidence else None
        if not text:
            raise ToolError("De inhoud van dit bewijsstuk kan niet worden gelezen.")
        found = {"nummer": nummer.upper(), "student": row["student"], "naam": row["name"]}
        self.seen[found["nummer"]] = found
        return {**found, "tekst": _cut(text)}

    # Students and levels ------------------------------------------------------------------------------

    def _rows(self) -> list[dict]:
        """The rows of Overzicht, made by the dashboard itself (the progress rules stay in one place)."""
        own = open_read_only(self.database, guarded=False)
        try:
            return overview.student_rows(own, self.today)
        finally:
            own.close()

    def zoek_studenten(self, naam=None, squad=None, semester=None, gilde=None, coach=None) -> dict:
        by, found = self._person(coach), []
        for r in self._rows():
            squads = name_key(f"{r['squad_full_name'] or ''} {r['squad_name'] or ''}")
            if (naam and name_key(naam) not in name_key(r["name"])) or (squad and name_key(squad) not in squads) \
                    or (semester is not None and r["semester"] != semester) or (coach and not by(r["coach_full"])) \
                    or (gilde and name_key(gilde) not in [name_key(g["code"]) for g in r["guilds"]]
                        and name_key(gilde) not in name_key(r["guild_names"])):
                continue
            found.append({"nummer": f"S{r['id']}", "naam": r["name"], "squad": r["squad_full_name"], "semester": r["semester"],
                          "gildes": r["guild_codes"], "coach": r["coach_full"]})
        self.seen.update({f["nummer"]: f for f in found[:60]})
        return {"totaal": len(found), "resultaten": found[:60]}

    def lees_voortgang(self, student) -> dict:
        wanted, found = self._students(student), []
        if len(wanted) > 10:
            raise ToolError("Dat zijn te veel studenten tegelijk; geef een volledige naam.")
        for r in self._rows():
            if r["id"] not in wanted:
                continue
            cells = r["progress"].cells
            found.append({"nummer": f"S{r['id']}", "naam": r["name"], "semester": r["semester"],
                          "behaald": {c: ", daarna ".join(f"niveau {e.level}" for e in cells[c].evaluations)   # "1/2" was read as "1 van 2"
                                      or "nog geen" for c in SKILLS},
                          "open": [f"{c}: {cells[c].pending.submitted_to}" for c in SKILLS if cells[c].pending]})
        self.seen.update({f["nummer"]: f for f in found})
        return {"totaal": len(found), "resultaten": found}

    def lees_lef(self, vaardigheid, niveau) -> dict:
        text = lef.level_text(vaardigheid, niveau)
        if not text:
            raise ToolError("Er zijn alleen LEF-teksten voor niveau 1 tot en met 4.")
        return {"vaardigheid": f"{vaardigheid} ({NAMES[vaardigheid]})", "niveau": niveau,
                "tekst": _cut("\n".join(plain_text(v) for v in text.values() if isinstance(v, str)))}

    def zoek_concepten(self, student=None) -> dict:
        students, found = self._students(student), []
        for r in self.conn.execute(
                "SELECT d.*, s.id AS student_id, s.name AS student FROM review_drafts d "
                "LEFT JOIN students s ON s.id = (SELECT e.student_id FROM evaluations e "
                "WHERE e.review_request_id = d.review_request_id LIMIT 1) "
                "LEFT JOIN review_draft_extras x ON x.review_request_id = d.review_request_id "
                "WHERE x.submitted_at IS NULL ORDER BY d.updated_at DESC"):
            if students is None or r["student_id"] in students:
                found.append({"nummer": f"E{r['review_request_id']}-{r['skill']}", "student": r["student"] or "onbekend",
                              "vaardigheid": r["skill"], "niveau": r["level"], "tekst": excerpt(r["text"], (), 600)})
        return self._listed(found)


    # Themes (spec 084, F5): read, and propose without saving ------------------------------------------------

    def lees_themas(self) -> dict:
        found = [{"nummer": r["id"], "titel": r["title"], "beschrijving": r["description"], "vaardigheden": r["skills"],
                  "aan": bool(r["active"])} for r in self.conn.execute("SELECT * FROM themes ORDER BY id")]
        return {"totaal": len(found), "resultaten": found}

    def stel_thema_voor(self, titel, beschrijving, vaardigheden, vervangt=None, verwijderen=None) -> dict:
        codes = [c for c in re.split(r"[\s,;]+", vaardigheden.upper()) if c]
        wrong = [c for c in codes if c not in SKILLS]
        if wrong or not codes:
            raise ToolError(f"Onbekende vaardigheden: {', '.join(wrong) or 'geen'}. Kies uit {', '.join(SKILLS)}.")
        if vervangt is not None and not self.conn.execute("SELECT 1 FROM themes WHERE id = ?", (vervangt,)).fetchone():
            raise ToolError(f"Er is geen thema met nummer {vervangt}. Gebruik een nummer uit lees_themas.")
        if verwijderen == "ja" and vervangt is None:
            raise ToolError("Geef bij verwijderen het nummer van het thema (vervangt).")
        self.proposals.append({"titel": titel[:120], "beschrijving": beschrijving[:2000], "vaardigheden": codes,
                               "vervangt": vervangt, "verwijderen": verwijderen == "ja"})
        return {"voorstel": len(self.proposals), "let_op": "Het voorstel staat op een kaart onder je antwoord. Het is nog niet "
                "bewaard: de gebruiker klikt zelf op Opslaan."}


def as_text(result: dict, limit: int) -> str:
    """The result for the model as JSON of at most `limit` characters: the last items are left out first."""
    lists = [k for k in ("verwant", "mogelijk", "resultaten", "voldoet") if result.get(k)]
    result = {**result, **{k: list(result[k]) for k in lists}}
    text, dropped = json.dumps(result, ensure_ascii=False), 0
    while len(text) > limit and any(result[k] for k in lists):
        next(result[k] for k in lists if result[k]).pop()
        dropped += 1
        result["ingekort"] = f"{dropped} resultaten weggelaten omdat ze niet pasten; zoek gerichter."
        text = json.dumps(result, ensure_ascii=False)
    return text if len(text) <= limit else text[:limit] + "… (ingekort)"
