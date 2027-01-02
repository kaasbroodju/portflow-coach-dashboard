"""Searching all local texts on words and on meaning (spec 083, F12, F13).

Every self-evaluation, assessment, piece of feedback and piece of evidence is kept in pieces in
emb_chunks. Each piece gets a short context, made from the database, that says where it belongs
("Contextual Retrieval", spec 083, Onderzoek). The word index and `search_vector` cover context and
text; `vector` covers the text alone and is only for comparable work and themes (embeddings.py).

`sync` needs no language model. The outcome of `ranking` is an order, never a filter (F13).
"""

import re
import sqlite3

from . import ai_advice, db, vectors
from .evaluation_page import mentions_in_order
from .evidence import KINDS, plain_text
from .feedback import REQUEST, _staff, role_of
from .hide_names import anonymize, numbers
from .progress import name_key
from .skills import NAMES

CONTEXT_CHARS = 400        # about 100 tokens, so the text itself stays the main thing
MAX_ASSESSMENT_CHARS = 4000
PORTION = 500              # changes written at once, so that the pages can save in between
RRF = 60                   # reciprocal rank fusion: the usual constant
_ENDING = re.compile(r"(?<=[^\W\d_]{4})(en|e|s)$")
# What identifies a chunk: with the same key, only a changed text or context is embedded again.
_KEY = ("item", "source", "own", "part")


def stem(word: str) -> str:
    """Without its ending, so that "testen" also finds "test"."""
    return _ENDING.sub("", word)


# The context --------------------------------------------------------------------------------------------

def _cut(text: str, size: int) -> str:
    text = " ".join((text or "").split())
    return text if len(text) <= size else text[:size].rsplit(" ", 1)[0] + "…"


def _quote(text: str, size: int) -> str:
    return f'"{_cut(text, size)}"'


def _skills(codes: list[str]) -> str:
    codes = [c for c in codes if c in NAMES]
    if not codes:
        return ""
    return ("Vaardigheid " if len(codes) == 1 else "Vaardigheden ") + ", ".join(f"{c} ({NAMES[c]})" for c in codes) + "."


def _joined(*parts: str) -> str:
    return _cut(" ".join(p for p in parts if p), CONTEXT_CHARS)


class _Source:
    """The local data once, so that each text can look up where it belongs."""

    def __init__(self, conn: sqlite3.Connection, me: str | None):
        self.me = name_key(me) if me else None
        self.students = {r["id"]: r for r in conn.execute("SELECT id, name, portflow_user_id FROM students WHERE is_demo = 0")}
        self.evidence = {(r["student_id"], r["evidence_id"]): r for r in conn.execute("SELECT * FROM evidence_items")
                         if r["student_id"] in self.students}
        self.comments = {r["comment_id"]: r for r in conn.execute("SELECT * FROM evidence_comments ORDER BY created_at, comment_id")
                         if r["student_id"] in self.students}
        self.staff = _staff(conn)
        self.evaluations: dict[str, dict] = {}        # per request and skill, as on the page Vragen
        for r in conn.execute("SELECT * FROM evaluations WHERE is_demo = 0 ORDER BY date, id"):
            if r["student_id"] not in self.students:
                continue
            number = f"E{r['review_request_id']}-{r['skill']}" if r["review_request_id"] else f"L{r['id']}"
            e = self.evaluations.setdefault(number, {
                "student_id": r["student_id"], "request_id": r["review_request_id"], "skill": r["skill"],
                "title": r["review_request_title"] or "", "self": "", "mentions": [], "mine": [], "others": []})
            if r["kind"] == "self":
                e["self"] = e["self"] or plain_text(r["text"] or "")
                e["mentions"] = e["mentions"] or mentions_in_order([r["text"]])
            else:
                e["mine" if self.me and name_key(r["assessor"]) == self.me else "others"].append(plain_text(r["text"] or ""))
        self.mentioned: dict[tuple[int, int], list[dict]] = {}   # evidence -> the evaluations that mention it (spec 075)
        for e in self.evaluations.values():
            for evidence_id, _ in e["mentions"]:
                self.mentioned.setdefault((e["student_id"], evidence_id), []).append(e)
        self.replies: dict[tuple[int, int], list] = {}           # evidence -> what others than students wrote, newest first
        for c in reversed(self.comments.values()):
            if self.role(c) not in ("student", "medestudent"):
                self.replies.setdefault((c["student_id"], c["evidence_id"]), []).append(c)

    def role(self, comment) -> str:
        student = self.students[comment["student_id"]]
        role = role_of(comment, student["portflow_user_id"], self.staff)
        if role == "zelf" or name_key(comment["author_name"]) == name_key(student["name"]):
            return "student"
        return "begeleider" if role == "overig" else role

    def evaluation_context(self, e: dict, source: str) -> str:
        about = f"{'Zelfevaluatie' if source == 'self' else 'Beoordeling'} bij {_quote(e['title'] or 'een evaluatie', 60)}."
        if source == "assessment":
            return _joined(about, _skills([e["skill"]]), f"De student schreef: {_quote(e['self'], 160)}" if e["self"] else "")
        names = ", ".join(_quote(label.lstrip("@"), 40) for _, label in e["mentions"][:3])
        assessment = next((t for t in e["mine"] + e["others"] if t), "")
        return _joined(about, _skills([e["skill"]]), f"Bewijsstukken: {names}." if names else "",
                       f"Beoordeling: {_quote(assessment, 120)}" if assessment else "")

    def evidence_context(self, key: tuple[int, int]) -> str:
        item, evaluations = self.evidence[key], self.mentioned.get(key, [])
        titles = ", ".join(_quote(e["title"], 40) for e in evaluations[-2:] if e["title"])
        assessment = next((t for e in reversed(evaluations) for t in e["mine"] + e["others"] if t), "")
        return _joined(f"Bewijsstuk {_quote(item['name'], 60)} ({KINDS.get(item['kind'], 'bewijsstuk')}).",
                       _skills((item["skills"] or "").split(",")),
                       *(f"Feedback van {self.role(c)}: {_quote(plain_text(c['text']), 100)}" for c in self.replies.get(key, [])[:2]),
                       f"Genoemd in {titles}." if titles else "", f"Beoordeling: {_quote(assessment, 80)}" if assessment else "")

    def comment_context(self, c) -> str:
        item, question = self.evidence.get((c["student_id"], c["evidence_id"])), self.comments.get(c["parent_id"])
        what = "Reactie" if c["parent_id"] else "Feedbackvraag" if c["kind"] == REQUEST else "Opmerking"
        return _joined(f"{what} van {self.role(c)} bij bewijsstuk {_quote(item['name'] if item else 'onbekend', 60)}.",
                       _skills((item["skills"] or "").split(",")) if item else "",
                       f"Antwoord op: {_quote(plain_text(question['text']), 160)}" if question else "")


class _Names:
    """hide_names.anonymize for many texts: only with the names whose first word is in the text."""

    def __init__(self, names: dict[str, str]):
        self.by_word: dict[str, dict[str, str]] = {}
        for name, label in names.items():
            words = re.findall(r"\w+", name.casefold())
            if words:
                self.by_word.setdefault(words[0], {})[name] = label

    def __call__(self, text: str) -> str:
        names: dict[str, str] = {}
        for word in self.by_word.keys() & set(re.findall(r"\w+", text.casefold())):
            names.update(self.by_word[word])
        return anonymize(text, names)


# Keeping it up to date ----------------------------------------------------------------------------------

def _wanted(conn: sqlite3.Connection, me: str | None, own: dict) -> list[dict]:
    """Every chunk there should be, with its context; names are replaced, as in the AI overview."""
    data, names, rows, known = _Source(conn, me), {}, [], numbers(conn)

    def add(student_id: int, item: str, source: str, parts: list[str], context: str, *, own=0, **ids) -> None:
        if student_id not in names:
            names[student_id] = _Names(ai_advice.replacements(conn, data.students[student_id]["name"], known))
        replaced = names[student_id]
        context = replaced(context)
        rows.extend({"student_id": student_id, "item": item, "source": source, "own": own, "part": n, "text": text, "context": context,
                     "evidence_id": None, "review_request_id": None, "skill": None, **ids}
                    for n, text in enumerate(p if source == "evidence" and own else replaced(p) for p in parts))

    for number, e in data.evaluations.items():
        target = own.get((e["request_id"], e["skill"]))
        ids = {"review_request_id": e["request_id"], "skill": e["skill"]}
        add(e["student_id"], number, "self", vectors.chunks(e["self"]), data.evaluation_context(e, "self"), own=int(target is not None), **ids)
        context = data.evaluation_context(e, "assessment")
        mine = bool(target and target["assessed"])
        for texts, counts in ((e["mine"], int(mine)), (e["others"], 0)) if mine else ((e["mine"] + e["others"], 0),):
            parts = [p for t in texts for p in vectors.chunks(t, size=MAX_ASSESSMENT_CHARS)]
            add(e["student_id"], number, "assessment", parts, context, own=counts, **ids)

    read: dict[tuple[int, int], list[str]] = {}   # the content that embeddings.py read from Portflow stays
    for r in conn.execute("SELECT student_id, evidence_id, text FROM emb_chunks WHERE source = 'evidence' AND own = 1 ORDER BY part"):
        read.setdefault((r["student_id"], r["evidence_id"]), []).append(r["text"])
    for (student_id, evidence_id), item in data.evidence.items():
        content = read.get((student_id, evidence_id))
        add(student_id, f"B{student_id}-{evidence_id}", "evidence", content or vectors.chunks(item["name"]),
            data.evidence_context((student_id, evidence_id)), own=int(content is not None), evidence_id=evidence_id)
    for c in data.comments.values():
        add(c["student_id"], f"F{c['comment_id']}", "feedback", vectors.chunks(plain_text(c["text"])), data.comment_context(c),
            evidence_id=c["evidence_id"])
    return rows


def sync(conn: sqlite3.Connection, me: str | None, own: dict | None = None) -> dict[str, int]:
    """Make emb_chunks equal to the local data. `own`: (request id, skill) -> target, the evaluations that
    count for comparable work (embeddings.targets). A chunk keeps the vectors that are still right."""
    wanted = {tuple(r[k] for k in _KEY): r for r in _wanted(conn, me, own or {})}
    existing = {tuple(r[k] for k in _KEY): r for r in conn.execute("SELECT * FROM emb_chunks")}
    plain = {(r["model"], r["text"]): r["vector"] for r in existing.values() if r["vector"] is not None}
    search = {(r["model"], r["context"], r["text"]): r["search_vector"] for r in existing.values() if r["search_vector"] is not None}
    models = [m for m in {r["model"] for r in existing.values()} if m]
    counts = {"new": 0, "changed": 0, "gone": 0}
    gone = [(row["id"],) for key, row in existing.items() if key not in wanted]
    counts["gone"] = len(gone)
    different = [(existing.get(key), row) for key, row in wanted.items()
                 if key not in existing or (existing[key]["text"], existing[key]["context"]) != (row["text"], row["context"])]
    for start in range(0, len(gone), PORTION):
        with conn:
            conn.executemany("DELETE FROM emb_chunks WHERE id = ?", gone[start:start + PORTION])
    for start in range(0, len(different), PORTION):
        with conn:
            _write(conn, different[start:start + PORTION], plain, search, models, counts)
    with conn:
        conn.execute("DELETE FROM emb_evidence WHERE NOT EXISTS (SELECT 1 FROM evidence_items i WHERE i.student_id = "
                     "emb_evidence.student_id AND i.evidence_id = emb_evidence.evidence_id)")   # read again when it comes back
    return counts


def _write(conn: sqlite3.Connection, rows: list, plain: dict, search: dict, models: list[str], counts: dict) -> None:
    """(old row or None, new values) per chunk, with the vectors that are still right."""
    for old, row in rows:
        model = old["model"] if old is not None and old["model"] else models[0] if len(models) == 1 else None
        values = {**row, "model": model, "vector": plain.get((model, row["text"])) if row["own"] else None,
                  "search_vector": search.get((model, row["context"], row["text"]))}
        counts["new" if old is None else "changed"] += 1
        if old is None:
            conn.execute(f"INSERT INTO emb_chunks ({', '.join(values)}) VALUES ({', '.join(':' + k for k in values)})", values)
        else:
            conn.execute("UPDATE emb_chunks SET text = :text, context = :context, vector = :vector, search_vector = :search_vector, "
                         "model = :model WHERE id = :id", {**values, "id": old["id"]})


def search_text(row) -> str:
    """What is embedded for searching."""
    return f"{row['context']}\n\n{row['text']}" if row["context"] else row["text"]


# Searching ----------------------------------------------------------------------------------------------

def _by_words(conn: sqlite3.Connection, query: str) -> list[tuple[int, str, str]]:
    words = list(dict.fromkeys(stem(w) for w in re.findall(r"\w+", query.casefold()) if len(w) > 1))
    if not words or not db._table_exists(conn, db.WORD_INDEX):
        return []
    match = " OR ".join(f'"{w}"*' for w in words)
    return [tuple(r) for r in conn.execute(
        f"SELECT c.id, c.item, c.source FROM {db.WORD_INDEX} w JOIN emb_chunks c ON c.id = w.rowid "
        f"WHERE {db.WORD_INDEX} MATCH ? ORDER BY bm25({db.WORD_INDEX}), c.id", (match,))]


def _by_meaning(conn: sqlite3.Connection, vector: bytes, model: str) -> list[tuple[int, str, str]]:
    vectors.use_vectors(conn)
    rows = conn.execute("SELECT id, item, source, vec_distance_cosine(search_vector, ?) AS distance FROM emb_chunks "
                        "WHERE search_vector IS NOT NULL AND model = ?", (vector, model)).fetchall()
    return [(r[0], r[1], r[2]) for r in sorted((r for r in rows if r[3] is not None), key=lambda r: (r[3], r[0]))]


def ranking(conn: sqlite3.Connection, query: str, vector: bytes | None = None, model: str | None = None,
            sources: tuple[str, ...] = ()) -> list[str]:
    """F13: the item numbers, best first: the word list and the meaning list joined with reciprocal rank
    fusion. Without a vector only the words count. What is not in it is unknown here, not unfit."""
    scores: dict[str, float] = {}
    for found in (_by_words(conn, query), _by_meaning(conn, vector, model) if vector and model else []):
        place, seen = 0, set()
        for _, item, source in found:
            if item in seen or (sources and source not in sources):
                continue
            seen.add(item)        # an item counts with its best chunk
            place += 1
            scores[item] = scores.get(item, 0.0) + 1 / (RRF + place)
    return sorted(scores, key=lambda item: -scores[item])
