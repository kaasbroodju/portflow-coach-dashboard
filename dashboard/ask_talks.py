"""The conversations of the page Vragen (spec 083): keeping them (F11), and what the page shows.

The model only gives numbers and quotes. The cards, the user's own texts (F14) and the conversations
at the evidence (F15) come literally from the database here (F5).
"""

import json
import re
import sqlite3
from datetime import datetime, timezone

from markupsafe import Markup, escape

from . import notes
from .ask import REFERENCE
from .ask_tools import excerpt
from .evaluation_page import mentions_in_order
from .evidence import KINDS, plain_text
from .feedback import _staff, role_of
from .markdown_text import to_html
from .portflow_connection import S_USER_NAME
from .progress import name_key
from .skills import NAMES

TITLE = 70
HISTORY = 4          # earlier questions that go along with a follow-up question (F2)
SHOWN = 320          # characters of a text on a card; the own texts are complete in the fold-out (F14)


def _now() -> str:
    return datetime.now(timezone.utc).isoformat()


# Keeping (F11) --------------------------------------------------------------------------------------------

def ask(conn: sqlite3.Connection, talk_id: int | None, question: str, model: str) -> tuple[int, int]:
    """A new question, in a new conversation when talk_id is None: (talk id, turn id)."""
    with conn:
        if talk_id is None:
            title = " ".join(question.split())
            title = title if len(title) <= TITLE else title[:TITLE].rsplit(" ", 1)[0] + "…"
            talk_id = conn.execute("INSERT INTO ask_talks (title, used_at) VALUES (?, ?)", (title, _now())).lastrowid
        else:
            conn.execute("UPDATE ask_talks SET used_at = ? WHERE id = ?", (_now(), talk_id))
        turn_id = conn.execute("INSERT INTO ask_turns (talk_id, question, state, model, asked_at) VALUES (?, ?, 'running', ?, ?)",
                               (talk_id, question, model, _now())).lastrowid
    return talk_id, turn_id


def save(conn: sqlite3.Connection, turn_id: int, **values) -> None:
    values = {k: json.dumps(v, ensure_ascii=False) if k in ("steps", "items") else v for k, v in values.items()}
    with conn:
        conn.execute(f"UPDATE ask_turns SET {', '.join(f'{k} = :{k}' for k in values)} WHERE id = :id", {**values, "id": turn_id})


def close_unfinished(conn: sqlite3.Connection) -> None:
    """A question that was running when the dashboard closed."""
    with conn:
        conn.execute("UPDATE ask_turns SET state = 'stopped', error = 'Het dashboard is afgesloten terwijl deze vraag liep.' "
                     "WHERE state = 'running'")


def delete(conn: sqlite3.Connection, talk_id: int) -> None:
    with conn:
        conn.execute("DELETE FROM ask_talks WHERE id = ?", (talk_id,))


def find(conn: sqlite3.Connection, talk_id: int) -> sqlite3.Row | None:
    return conn.execute("SELECT * FROM ask_talks WHERE id = ?", (talk_id,)).fetchone()


def talks(conn: sqlite3.Connection, now: datetime | None = None) -> dict[str, list[dict]]:
    """F11: every conversation, the last used first, in Vandaag and Eerder."""
    today = (now or datetime.now()).date()
    groups: dict[str, list[dict]] = {"Vandaag": [], "Eerder": []}
    for r in conn.execute("SELECT * FROM ask_talks ORDER BY used_at DESC, id DESC"):
        moment = datetime.fromisoformat(r["used_at"]).astimezone()
        is_today = moment.date() == today
        groups["Vandaag" if is_today else "Eerder"].append(
            {"id": r["id"], "title": r["title"], "when": f"{moment:%H:%M}" if is_today else f"{moment.day}-{moment.month}-{moment.year}"})
    return {name: rows for name, rows in groups.items() if rows}


def _turn(row: sqlite3.Row) -> dict:
    return {**dict(row), "steps": json.loads(row["steps"]), "items": json.loads(row["items"])}


def turns(conn: sqlite3.Connection, talk_id: int) -> list[dict]:
    return [_turn(r) for r in conn.execute("SELECT * FROM ask_turns WHERE talk_id = ? ORDER BY id", (talk_id,)).fetchall()]


def turn(conn: sqlite3.Connection, turn_id: int) -> dict | None:
    row = conn.execute("SELECT * FROM ask_turns WHERE id = ?", (turn_id,)).fetchone()
    return _turn(row) if row else None


def history(conn: sqlite3.Connection, talk_id: int, before: int) -> tuple[list[dict], list[str], str]:
    """F2: the earlier questions and answers for the model, the numbers found then, and a short list of them."""
    earlier = [t for t in turns(conn, talk_id) if t["id"] < before and t["state"] != "error"][-HISTORY:]
    messages, numbers = [], []
    for t in earlier:
        messages += [{"role": "user", "content": t["question"]},
                     {"role": "assistant", "content": t["answer"] or "(Deze vraag is gestopt.)"}]
        numbers += [i["nummer"] for i in t["items"] if "nummer" in i and i["nummer"] not in numbers]
    cards = _Cards(conn)
    lines = [f"[{n}] {c['student']} · {c['title']} · {c['date'][:10]}" for n, c in ((n, cards.card(n)) for n in numbers) if not c["gone"]]
    return messages, numbers, "\n".join(lines)


# What was done, in plain words (F3, F6) ----------------------------------------------------------------

_LOOKED = {"zoek_studenten": "Studenten gezocht", "zoek_evaluaties": "Evaluaties gezocht", "beoordeel_teksten": "Zelfevaluaties gelezen",
           "lees_evaluatie": "Evaluatie gelezen", "zoek_feedback": "Feedback gezocht", "zoek_notities": "Notities gezocht",
           "zoek_bewijsstukken": "Bewijsstukken gezocht", "lees_bewijsstuk": "Bewijsstuk gelezen", "lees_voortgang": "Voortgang bekeken",
           "lees_lef": "LEF-tekst gelezen", "zoek_concepten": "Concepten gezocht", "lees_themas": "Thema's gelezen",
           "stel_thema_voor": "Thema voorgesteld"}
_BUSY = {"zoek_studenten": "Studenten zoeken", "zoek_evaluaties": "Evaluaties zoeken", "beoordeel_teksten": "Zelfevaluaties lezen",
         "lees_evaluatie": "Evaluatie lezen", "zoek_feedback": "Feedback zoeken", "zoek_notities": "Notities zoeken",
         "zoek_bewijsstukken": "Bewijsstukken zoeken", "lees_bewijsstuk": "Bewijsstuk lezen", "lees_voortgang": "Voortgang bekijken",
         "lees_lef": "LEF-tekst lezen", "zoek_concepten": "Concepten zoeken", "lees_themas": "Thema's lezen",
         "stel_thema_voor": "Een thema voorstellen"}


def busy_text(name: str) -> str:
    return _BUSY.get(name, "Zoeken")


def step_text(step: dict) -> dict:
    """{'what', 'how', 'count', 'failed'} of one step."""
    how, values = [], step.get("waarden")
    for key, value in (values if isinstance(values, dict) else {}).items():
        mine = str(value).casefold() in ("ik", "mij")
        if key == "beoordelaar":
            how.append(f"beoordeeld door {'jou' if mine else value}")
        elif key == "schrijver":
            how.append(f"geschreven door {'jou' if mine else value}")
        elif key == "coach":
            how.append(f"coach {'ben jij' if mine else value}")
        elif key in ("niveau", "semester", "bladzijde", "vanaf"):
            how.append(f"{key} {value}")
        elif key == "tot_en_met":
            how.append(f"tot en met {value}")
        elif key in ("zoekwoorden", "criterium"):
            how.append(f'"{value}"')
        elif key in ("beschrijving", "verwijderen", "vervangt"):
            continue
        elif isinstance(value, (list, tuple)):
            how.append(", ".join(str(item) for item in value))
        elif key != "nummer":
            how.append(str(value))
    if step.get("fout"):
        count = "niet gelukt"
    elif step.get("gelezen") is not None:
        count = f"{step['gelezen']} van {step.get('totaal') or 0} gelezen"
    elif step.get("totaal") is not None:
        count = f"{step['totaal']} gevonden"
    else:
        count = ""
    return {"what": _LOOKED.get(step["functie"], "Iets gevraagd dat niet kan"), "how": ", ".join(how), "count": count,
            "failed": bool(step.get("fout"))}


def scope(steps: list[dict], state: str) -> list[str]:
    """F6: what was and was not looked at; made by the dashboard, so it does not depend on the model."""
    lines = []
    for s in steps:
        read, total = s.get("gelezen"), s.get("totaal")
        if read is not None and total:
            without = s.get("zonder_tekst") or 0
            if read + without < total:
                start = "Gelezen zijn" if state == "done" else "Gestopt na"
                lines.append(f"{start} {read} van {total - without} teksten; de rest is niet bekeken.")
            else:
                lines.append(f"Alle {read} teksten zijn gelezen." if read != 1 else "De enige tekst is gelezen.")
            if without:
                lines.append(f"{without} evaluatie{'s hebben' if without != 1 else ' heeft'} geen tekst van de student.")
        if s.get("niet_bekeken"):
            lines.append(s["niet_bekeken"])
    return list(dict.fromkeys(lines))


# The cards (F5, F14, F15) --------------------------------------------------------------------------------

def marked(text: str, piece: str | None) -> Markup:
    """The text, with the piece that is on the card marked (spaces may differ)."""
    words = (piece or "").strip("… ").split()
    match = re.search(r"\s+".join(re.escape(w) for w in words), text, re.IGNORECASE) if words else None
    if not match:
        return escape(text)
    return Markup("{}<mark>{}</mark>{}").format(text[:match.start()], match.group(0), text[match.end():])


class _Cards:
    """Makes the card of a result number; the same number always gives the text as it is now."""

    def __init__(self, conn: sqlite3.Connection):
        self.conn = conn
        row = conn.execute("SELECT value FROM settings WHERE key = ?", (S_USER_NAME,)).fetchone()
        self.me = name_key(row[0]) if row and row[0] else None
        self.staff = _staff(conn)

    def is_me(self, name: str | None) -> bool:
        return bool(self.me) and name_key(name) == self.me

    def card(self, number: str) -> dict:
        kind, rest = number[0], number[1:]
        make = {"E": self._evaluation, "L": self._evaluation, "B": self._evidence, "F": self._feedback, "N": self._note,
                "S": self._student}[kind]
        found = make(number, rest)
        return {"gone": False, "number": number, **found} if found else {"gone": True, "number": number, "kind": kind}

    def _student_name(self, student_id: int) -> str:
        row = self.conn.execute("SELECT name FROM students WHERE id = ?", (student_id,)).fetchone()
        return row["name"] if row else "onbekend"

    def _evaluation(self, number: str, rest: str) -> dict | None:
        if number[0] == "L":
            rows = self.conn.execute("SELECT * FROM evaluations WHERE id = ?", (rest,)).fetchall()
        else:
            request_id, _, skill = rest.partition("-")
            rows = self.conn.execute("SELECT * FROM evaluations WHERE review_request_id = ? AND skill = ? ORDER BY date, id",
                                     (request_id, skill)).fetchall()
        if not rows:
            return None
        own, assessed = next((r for r in rows if r["kind"] == "self"), None), [r for r in rows if r["kind"] != "self"]
        mine = [r for r in assessed if self.is_me(r["assessor"])]
        first, shown = rows[0], (mine or assessed or [None])[-1]
        evidence = mentions_in_order([own["text"]]) if own else []
        texts = [{"label": f"Beoordeling {r['skill']}" + (f" · niveau {r['level']}" if r["level"] else ""), "date": r["date"],
                  "text": plain_text(r["text"])} for r in mine if plain_text(r["text"] or "")]
        if first["review_request_id"]:
            texts += [{"label": "Algemene toelichting bij de evaluatie", "date": r["date"], "text": plain_text(r["text"])}
                      for r in self.conn.execute("SELECT * FROM review_comments WHERE review_request_id = ? ORDER BY date, review_id",
                                                 (first["review_request_id"],)) if r["role"] != "self" and self.is_me(r["author"])]
        talks = [t for t in (self.conversation(first["student_id"], i) for i, _ in evidence) if any(m["me"] for m in t["messages"])]
        every = [t["text"] for t in texts] + [m["text"] for t in talks for m in t["messages"] if m["me"]]
        return {"kind": "evaluation", "student_id": first["student_id"], "student": self._student_name(first["student_id"]),
                "request_id": first["review_request_id"], "skill": first["skill"], "level": shown["level"] if shown else None,
                "title": first["review_request_title"] or "Evaluatie", "date": (shown or first)["date"] or "",
                "evidence": [label.lstrip("@") for _, label in evidence], "self_text": plain_text(own["text"] or "") if own else "",
                "feedback": plain_text(shown["text"] or "") if shown else "", "assessor": (shown["assessor"] or "een ander") if shown else "",
                "mine": bool(mine), "own_texts": texts, "own_talks": talks, "own_count": len(every),
                "own_words": sum(len(t.split()) for t in every)}

    def conversation(self, student_id: int, evidence_id: int) -> dict:
        """F14, F15: every message at one piece of evidence, each question with its replies, oldest first."""
        item = self.conn.execute("SELECT * FROM evidence_items WHERE student_id = ? AND evidence_id = ?", (student_id, evidence_id)).fetchone()
        student = self.conn.execute("SELECT name, portflow_user_id FROM students WHERE id = ?", (student_id,)).fetchone()
        rows = self.conn.execute("SELECT * FROM evidence_comments WHERE student_id = ? AND evidence_id = ? ORDER BY created_at, comment_id",
                                 (student_id, evidence_id)).fetchall()
        place = {r["comment_id"]: i for i, r in enumerate(rows)}
        rows.sort(key=lambda r: (place.get(r["parent_id"], place[r["comment_id"]]), place[r["comment_id"]]))
        messages = []
        for r in rows:
            by_student = bool(student) and name_key(r["author_name"]) == name_key(student["name"])
            role = "" if by_student else role_of(r, student["portflow_user_id"] if student else None, self.staff)
            messages.append({"id": r["comment_id"], "me": self.is_me(r["author_name"]), "author": r["author_name"] or "Onbekend",
                             "role": "" if role in ("zelf", "overig") else role, "date": r["created_at"], "text": plain_text(r["text"])})
        return {"name": item["name"] if item else "Bewijsstuk", "messages": messages, "item": item}

    def _evidence(self, number: str, rest: str) -> dict | None:
        student_id, _, evidence_id = rest.partition("-")
        talk = self.conversation(int(student_id), int(evidence_id))
        item = talk["item"]
        if item is None and not talk["messages"]:
            return None
        return {"kind": "evidence", "student_id": int(student_id), "student": self._student_name(int(student_id)),
                "evidence_id": int(evidence_id), "title": talk["name"] or "Bewijsstuk", "date": item["created_at"] if item else "",
                "what": KINDS.get(item["kind"], "bewijsstuk") if item else "bewijsstuk",
                "skills": [s for s in (item["skills"] or "").split(",") if s in NAMES] if item else [],
                "messages": talk["messages"], "about": set()}

    def _feedback(self, number: str, rest: str) -> dict | None:
        row = self.conn.execute("SELECT student_id, evidence_id FROM evidence_comments WHERE comment_id = ?", (rest,)).fetchone()
        if row is None:
            return None
        key = f"{row['student_id']}-{row['evidence_id']}"
        return {**self._evidence(f"B{key}", key), "number": f"B{key}", "about": {int(rest)}}

    def _note(self, number: str, rest: str) -> dict | None:
        if not notes.enabled(self.conn):   # spec 058, F17
            return {"kind": "notes_off"}
        row = self.conn.execute("SELECT n.*, s.name AS student, COALESCE(NULLIF(q.display_name, ''), q.full_name) AS squad FROM notes n "
                                "LEFT JOIN students s ON s.id = n.student_id LEFT JOIN squads q ON q.id = n.squad_id WHERE n.id = ?",
                                (rest,)).fetchone()
        return row and {"kind": "note", "student": row["student"] or row["squad"], "title": "Notitie", "date": row["created_at"],
                        "text": row["text"], "key": f"student-{row['student_id']}" if row["student_id"] else f"project-{row['squad_id']}"}

    def _student(self, number: str, rest: str) -> dict | None:
        row = self.conn.execute("SELECT s.id, s.name, s.semester, q.full_name AS squad, c.name AS coach FROM students s LEFT JOIN squads q "
                                "ON q.id = s.squad_id LEFT JOIN staff c ON c.id = s.coach_id WHERE s.id = ?", (rest,)).fetchone()
        if row is None:
            return None
        about = [f"semester {row['semester']}" if row["semester"] else "", row["squad"] or "", f"coach {row['coach']}" if row["coach"] else ""]
        return {"kind": "student", "student_id": row["id"], "student": row["name"], "title": " · ".join(a for a in about if a), "date": ""}


def view(conn: sqlite3.Connection, turn: dict) -> dict:
    """Everything the page needs of one question: the steps, the cards and the answer with links to them."""
    cards, by_number, groups = _Cards(conn), {}, {"ja": [], "": [], "mogelijk": []}
    proposals = []
    for item in turn["items"]:
        if "voorstel" in item:   # spec 084, F5
            existing = cards.conn.execute("SELECT title FROM themes WHERE id = ?", (item["voorstel"].get("vervangt") or 0,)).fetchone()
            proposals.append({**item["voorstel"], "number": len(proposals) + 1, "saved": item.get("opgeslagen"),
                              "replaces_title": existing[0] if existing else ""})
            continue
        card = cards.card(item["nummer"])
        earlier = by_number.get(card["number"])
        if earlier is not None:                     # two remarks at one piece of evidence: one card
            earlier.setdefault("about", set()).update(card.get("about", ()))
            by_number[item["nummer"]] = earlier
            continue
        if not card["gone"] and card["kind"] == "evaluation":
            quote = item.get("citaat") or ""
            around = excerpt(card["self_text"], [quote.casefold()] if quote else [], max(SHOWN, 2 * len(quote)))
            short = excerpt(card["feedback"], (), SHOWN)
            card.update(quote=marked(around, quote), feedback_short=short, criterion=item.get("criterium", ""),
                        outcome=item.get("uitkomst", ""), own_texts=[
                {**t, "html": marked(t["text"], short if t["text"] == card["feedback"] else None)} for t in card["own_texts"]])
        groups[item.get("uitkomst", "")].append(card)
        by_number[item["nummer"]] = by_number[card["number"]] = card
    for index, card in enumerate([*groups["ja"], *groups[""], *groups["mogelijk"]], start=1):
        card["index"] = index
    return {**turn, "step_texts": [step_text(s) for s in turn["steps"]], "answer_html": _answer(turn, by_number),
            "criterion": next((i["criterium"] for i in turn["items"] if i.get("criterium")), ""),
            "yes": groups["ja"], "found": groups[""], "maybe": groups["mogelijk"], "proposals": proposals,
            "scope": scope(turn["steps"], turn["state"]) if turn["state"] != "running" else []}


def _answer(turn: dict, cards: dict[str, dict]) -> Markup:
    """The text of the model as safe HTML (F10: no links or images of its own); each number becomes a small
    link to its card, a number without a card disappears (F5)."""
    def link(match):
        card = cards.get(match.group(0))
        return f'<a class="ask-ref" href="#kaart-{turn["id"]}-{card["index"]}" title="Naar de kaart">{card["index"]}</a>' if card else ""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", turn["answer"])
    html = REFERENCE.sub(link, str(to_html(text, line_breaks=True, heading="h4")))
    html = re.sub(r"[\[(]((?:\s|,|\ben\b|<a class=\"ask-ref\"[^>]*>\d+</a>)*)[\])]", r"\1", html)
    return Markup(re.sub(r" +(?=[.,;)])", "", html))
