"""Embeddings (spec 083, F12): vectors of the local texts, and what is made of them for the user's own
assessments: comparable work and themes.

First made on the branch feature/ai-opmaak-en-embeddings, whose screens are not here yet. A round:
1. read the evidence of the user's own assessments and open requests from Portflow;
2. search_index.sync: every local text in pieces, with its context (needs no model);
3. the missing vectors: `vector` (the text alone, own pieces) and `search_vector` (with context);
4. per own request and skill one profile, the mean of the student's material; then the themes.
Comparable work, themes and "lijkt op" use the plain vector: with the context, different texts of one
request look too much alike (spec 083, Onderzoek). Everything stays on the laptop.
"""

import hashlib
import json
import logging
import math
import random
import sqlite3
import threading
from datetime import date, datetime, timezone

from . import ai_advice, db, evidence, evidence_files, file_text, ollama, search_index
from .evidence import _local_day, _nl, plain_text
from .hide_names import anonymize
from .overview import semester_period
from .portflow_connection import S_USER_NAME
from .progress import default_semester_period, name_key
from .requests_to_review import OPEN_STATUSES
from .skills import NAMES, SKILLS
from .vectors import chunks, mean, pack, unpack, use_vectors

DEFAULT_MODEL = "bge-m3"
S_MODEL = "ai_embedding_model"          # the chosen embedding model
S_UPDATED = "ai_embedding_updated"      # when the last full round finished
THEME_SIGNATURE = "ai_themes_{}"        # what the themes of a skill were made from
THEME_OWN = "ai_themes_own_{}"          # set once the user changed the themes of a skill
# the models offered in the wizard (spec 083).
MODELS = [
    {"name": DEFAULT_MODEL, "size": "1,2 GB", "note": "Aangeraden: meertalig, vindt ook met Engelse woorden Nederlandse tekst."},
    {"name": "qwen3-embedding:0.6b", "size": "0,6 GB", "note": "Kleiner alternatief, om te vergelijken."},
]
NEIGHBOURS = 5          # comparable work per evaluation
LOOKALIKE = 0.90        # cosine similarity from which a piece of evidence "lijkt op" an earlier one
MIN_THEME = 10          # fewer assessments of a skill give no themes
THEME_SIMILARITY = 0.40  # the loose bound for an explanation to fall under a theme
THEME_TOP = 5            # shown before "Toon alle"
BATCH = 8

log = logging.getLogger(__name__)


def is_embedding(name: str) -> bool:
    """Whether a model in Ollama makes vectors; such a model cannot write an answer."""
    base = name.split(":")[0]
    return "embed" in base or base.startswith("bge-") or base in {m["name"].split(":")[0] for m in MODELS}


def model_name(database: str) -> str:
    return db.get_setting(database, S_MODEL) or DEFAULT_MODEL


def query_vector(database: str, text: str, *, embed=ollama.embed) -> tuple[bytes, str] | None:
    """Spec 083, F13: the vector of a search query and its model; None without vectors to compare with or
    without Ollama, then the search goes on with only the words."""
    model = model_name(database)
    conn = db.connect(database)
    try:
        if not conn.execute("SELECT 1 FROM emb_chunks WHERE search_vector IS NOT NULL AND model = ? LIMIT 1", (model,)).fetchone():
            return None
        return pack(embed(ai_advice.settings(database)[0], model, [text], num_thread=ai_advice.laptop(database)["threads"])[0]), model
    except ollama.OllamaError:
        return None
    finally:
        conn.close()


# Text ------------------------------------------------------------------------------------------------

def _day(value: str | None) -> date | None:
    try:
        return date.fromisoformat((value or "")[:10])
    except ValueError:
        return None


def period_for(conn: sqlite3.Connection, day: date | None) -> tuple[date, date]:
    """The semester period of a request: the saved period when the day falls in it, else the
    semester of that day (1 September - 31 January, 1 February - 31 August)."""
    today = date.today()
    start, end, saved = semester_period(conn, today)
    day = day or today
    if saved and start <= day <= end:
        return start, end
    return default_semester_period(day)


def evidence_text(conn: sqlite3.Connection, token: str | None, student_id: int, evidence_id: int, *,
                  detail=evidence.detail, files=evidence_files) -> str | None:
    """The text of one piece of evidence: description, free text and readable files (pdf, Word,
    PowerPoint, Excel); images are not read. None when nothing could be read."""
    details, _ = detail(conn, student_id, evidence_id, token)
    if not details:
        return None
    parts = [plain_text(details.get("description") or ""), plain_text(details.get("text") or "")]
    for f in details.get("files") or []:
        if not file_text.readable(f["mime"]):
            continue
        try:
            raw = files.original_bytes(conn, token, student_id, details["portfolio_id"], f["id"])
        except evidence_files.FileError:
            continue
        text = file_text.text_of(raw, f["mime"])
        if text:
            parts.append(f"[bestand {f['name']}]\n{text}")
    text = "\n\n".join(p for p in parts if p and p.strip())
    return text or None


# What to embed -------------------------------------------------------------------------

def is_me(name: str | None, me: str | None) -> bool:
    return bool(name and me) and name_key(name) == name_key(me)


def full_assessments(conn: sqlite3.Connection) -> set[int]:
    """The eindassessments (docs/begrippen.md: a request with all ten skills, the end of a
    semester), which are not embedded: they are no comparable work for one skill. Counted over all
    rows of the request (the student's and every assessor's), so a coach who assesses only some of
    the skills still recognises one."""
    return {r[0] for r in conn.execute(
        f"SELECT review_request_id FROM evaluations WHERE review_request_id IS NOT NULL "
        f"AND skill IN ({', '.join('?' * len(SKILLS))}) GROUP BY review_request_id "
        f"HAVING COUNT(DISTINCT skill) >= ?", (*SKILLS, len(SKILLS)))}


def forget_full_assessments(conn: sqlite3.Connection) -> int:
    """Removes what was embedded of eindassessments before they were left out, also from the
    themes; at the start of every round, also "Opnieuw indelen". Returns how many requests."""
    found = [r[0] for r in conn.execute("SELECT DISTINCT review_request_id FROM emb_evaluations")]
    full = full_assessments(conn) & set(found)
    if not full:
        return 0
    with conn:
        for request_id in full:
            conn.execute("DELETE FROM emb_evaluations WHERE review_request_id = ?", (request_id,))
        for t in conn.execute("SELECT skill, number, members FROM emb_themes").fetchall():
            members = json.loads(t["members"])
            kept = [m for m in members if (m[0] if isinstance(m, list) else m) not in full]
            if len(kept) != len(members):
                conn.execute("UPDATE emb_themes SET members = ? WHERE skill = ? AND number = ?",
                             (json.dumps(kept), t["skill"], t["number"]))
    return len(full)


def targets(conn: sqlite3.Connection, me: str) -> dict[tuple[int, str], dict]:
    """(request id, skill) -> what to embed: the user's own assessments, then the requests to the
    user that are still open; never an eindassessment."""
    result: dict[tuple[int, str], dict] = {}
    full = full_assessments(conn)
    for r in conn.execute("SELECT e.*, s.name AS student_name FROM evaluations e JOIN students s ON s.id = e.student_id "
                          "WHERE e.kind = 'assessed' AND e.review_request_id IS NOT NULL AND e.is_demo = 0 "
                          "ORDER BY e.date, e.id"):
        if not is_me(r["assessor"], me) or r["review_request_id"] in full:
            continue
        result[(r["review_request_id"], r["skill"])] = {
            "request_id": r["review_request_id"], "skill": r["skill"], "student_id": r["student_id"],
            "student": r["student_name"], "assessed": 1, "level": int(r["level"]) if (r["level"] or "").isdigit() else None,
            "date": r["date"] or "", "text": r["text"] or ""}
    open_ids = [r[0] for r in conn.execute(
        f"SELECT review_request_id FROM received_requests WHERE status IN ({', '.join('?' * len(OPEN_STATUSES))})",
        OPEN_STATUSES)]
    for request_id in open_ids:
        if request_id in full:
            continue
        for r in conn.execute("SELECT e.*, s.name AS student_name FROM evaluations e JOIN students s ON s.id = e.student_id "
                              "WHERE e.review_request_id = ? AND e.kind = 'self' AND e.is_demo = 0", (request_id,)):
            key = (request_id, r["skill"])
            if key not in result:
                result[key] = {"request_id": request_id, "skill": r["skill"], "student_id": r["student_id"],
                               "student": r["student_name"], "assessed": 0, "level": None, "date": r["date"] or "", "text": ""}
    return result


def _self_text(conn: sqlite3.Connection, request_id: int, skill: str) -> str:
    row = conn.execute("SELECT text FROM evaluations WHERE review_request_id = ? AND skill = ? AND kind = 'self' "
                       "ORDER BY id LIMIT 1", (request_id, skill)).fetchone()
    return plain_text(row["text"] or "") if row else ""


def _base_signature(model: str, target: dict, self_text: str) -> str:
    raw = json.dumps([model, target["assessed"], target["level"], target["text"], self_text], ensure_ascii=False)
    return hashlib.sha1(raw.encode()).hexdigest()


def _linked_evidence(conn: sqlite3.Connection, student_id: int, skill: str, day: date | None) -> list[sqlite3.Row]:
    """The evidence of this skill added or updated in the semester period of the request (as on the
    evaluation page, spec 039, F8), but not added after the evaluation: that cannot have been part of it."""
    start, end = period_for(conn, day)
    result = []
    for item in conn.execute("SELECT * FROM evidence_items WHERE student_id = ? ORDER BY created_at DESC, evidence_id DESC",
                             (student_id,)):
        if skill not in (item["skills"] or "").split(","):
            continue
        created = _local_day(item["created_at"])
        if day and created and created > day:
            continue
        if any(d and start <= d <= end for d in (created, _local_day(item["updated_at"]))):
            result.append(item)
    return result


# Running in the background --------------------------------------------------------------------

class Stopped(Exception):
    pass


class Indexer:
    """One round at a time: fetch what is missing, embed it, and make the themes."""

    def __init__(self, database: str, token_source, *, embed=ollama.embed, chat=ollama.chat, has_model=ollama.has_model,
                 detail=evidence.detail, files=evidence_files, fetch=evidence.fetch_for_student, spawn=None, with_themes=True):
        self.database = database
        self.token_source = token_source
        self.embed, self.chat, self.has_model = embed, chat, has_model
        self.detail, self.files, self.fetch = detail, files, fetch
        self.with_themes = with_themes   # naming them asks the language model, which takes time
        self.spawn = spawn or (lambda target: threading.Thread(target=target, daemon=True).start())
        self.lock = threading.Lock()
        self.cancel = threading.Event()
        self.state = {"running": False, "step": "", "done": 0, "total": 0, "error": "", "only": None}

    def status(self) -> dict:
        with self.lock:
            return dict(self.state)

    def start(self, only: list[int] | None = None, regroup: bool = False, again: bool = False) -> bool:
        """What is new or changed (only=None), or only these requests. `again`: everything from scratch, also
        reading the evidence. `regroup`: only group the explanations under the user's own themes again."""
        with self.lock:
            if self.state["running"]:
                return False
            self.cancel.clear()
            self.state = {"running": True, "step": "Starten…", "done": 0, "total": 0, "error": "", "only": only}
        self.spawn(lambda: self._run(only, regroup, again))
        return True

    def stop(self) -> None:
        with self.lock:
            if self.state["running"]:
                self.cancel.set()
                self.state["step"] = "Stoppen…"

    def _set(self, **values) -> None:
        with self.lock:
            self.state.update(values)

    def _step(self, text: str, **values) -> None:
        if self.cancel.is_set():
            raise Stopped
        self._set(step=text, **values)

    def _run(self, only: list[int] | None, regroup: bool = False, again: bool = False) -> None:
        conn = db.connect(self.database)
        try:
            forget_full_assessments(conn)   # also for a round that only regroups the themes
            if regroup:
                self._regroup(conn)
                self._set(step="Klaar")
                return
            self._index(conn, only, again)
            if only is None:
                if self.with_themes:
                    self._themes(conn)
                db.set_setting(self.database, S_UPDATED, datetime.now(timezone.utc).isoformat())
            self._set(step="Klaar")
        except Stopped:
            self._set(step="", error="Gestopt. Wat al klaar was, blijft bewaard; de volgende keer gaat het verder.")
        except ollama.OllamaError as error:
            self._set(step="", error=error.message)
        except Exception:
            log.exception("Embedding round failed")
            self._set(step="", error="Er ging iets mis bij het klaarzetten van de teksten om in te zoeken.")
        finally:
            conn.close()
            with self.lock:
                self.state["running"] = False

    def _index(self, conn: sqlite3.Connection, only: list[int] | None, again: bool = False) -> None:
        me = db.get_setting(self.database, S_USER_NAME)
        if not me:
            search_index.sync(conn, None)   # the word index works without a user and without a model
            raise ollama.OllamaError("Verbind eerst met Portflow; dan weet het dashboard welke beoordelingen van jou zijn.")
        everything = targets(conn, me)
        url, model = ai_advice.settings(self.database)[0], model_name(self.database)
        try:
            missing = "" if self.has_model(url, model) else f"Het embeddingmodel {model} staat niet in Ollama. Download het eerst."
        except ollama.OllamaError as error:
            missing = error.message
        if missing:
            search_index.sync(conn, me, everything)
            raise ollama.OllamaError(missing)
        token = self.token_source()
        if again:   # only now that it can be made again
            if not token:
                raise ollama.OllamaError("Verbind eerst met Portflow; helemaal opnieuw leest ook de bewijsstukken opnieuw.")
            with conn:
                conn.execute("DELETE FROM emb_evaluations")
                conn.execute("UPDATE emb_evidence SET version = '-', vector = NULL")   # read again, the old text stays until then
                conn.execute("UPDATE emb_chunks SET vector = NULL, search_vector = NULL")
        work = self._work(conn, {k: t for k, t in everything.items() if only is None or k[0] in only}, model)
        self._read_evidence(conn, work, token, model)
        if only is None:
            self._forget(conn, everything, work)
        self._step("Teksten bijwerken", done=0, total=0)
        search_index.sync(conn, me, everything)
        self._embed_missing(conn, url, model, only, work)
        self._profiles(conn, work, token, model)

    def _work(self, conn: sqlite3.Connection, todo: dict, model: str) -> list[dict]:
        """The evaluations whose profile must be made (again)."""
        existing = {(r["review_request_id"], r["skill"]): r for r in conn.execute("SELECT * FROM emb_evaluations")}
        work = []
        for key, target in todo.items():
            base, row = _base_signature(model, target, _self_text(conn, *key)), existing.get(key)
            # An assessment does not change any more once it is made: skip it when nothing changed.
            # An open request is checked again every round (its evidence can still change).
            if not (row and target["assessed"] and row["assessed"] and row["model"] == model and row["signature"] == base):
                work.append({**target, "signature": base})
        return work

    def _read_evidence(self, conn: sqlite3.Connection, work: list[dict], token: str | None, model: str) -> None:
        """Step 1: the content of new and changed evidence, as chunks without vectors."""
        fetched: set[int] = set()
        names_of: dict[int, dict] = {}
        current_period = semester_period(conn, date.today())[:2]
        for number, target in enumerate(work, start=1):
            student_id, step = target["student_id"], f"Evaluatie {number} van {len(work)}"
            self._step(f"{step}: bewijsstukken ophalen", done=number - 1, total=len(work))
            if student_id not in fetched and token:
                message = self.fetch(conn, student_id, token, period=current_period)
                if message and "verbind opnieuw" in message:
                    raise ollama.OllamaError(message)
                fetched.add(student_id)
            if student_id not in names_of:
                names_of[student_id] = ai_advice.replacements(conn, target["student"])
            names = names_of[student_id]
            target["items"] = _linked_evidence(conn, student_id, target["skill"], _day(target["date"]))
            for item in target["items"] if token else []:   # not connected: keep what was stored, read it next time
                stored = conn.execute("SELECT version FROM emb_evidence WHERE evidence_id = ?", (item["evidence_id"],)).fetchone()
                if stored and stored["version"] == (item["updated_at"] or ""):
                    continue
                self._step(f"{step}: bewijsstuk lezen")
                text = evidence_text(conn, token, student_id, item["evidence_id"], detail=self.detail, files=self.files)
                name = anonymize(item["name"] or "Bewijsstuk", names)
                parts = chunks(f"{name}\n\n{anonymize(text, names)}") if text else []
                with conn:
                    conn.execute("DELETE FROM emb_chunks WHERE source = 'evidence' AND evidence_id = ?", (item["evidence_id"],))
                    conn.executemany("INSERT INTO emb_chunks (student_id, source, evidence_id, part, text, item, own) "
                                     "VALUES (?, 'evidence', ?, ?, ?, ?, 1)",
                                     [(student_id, item["evidence_id"], i, p, f"B{student_id}-{item['evidence_id']}")
                                      for i, p in enumerate(parts)])
                    conn.execute("INSERT OR REPLACE INTO emb_evidence (evidence_id, student_id, name, version, vector, model) "
                                 "VALUES (?, ?, ?, ?, NULL, ?)",
                                 (item["evidence_id"], student_id, item["name"] or "", item["updated_at"] or "", model))

    def _forget(self, conn: sqlite3.Connection, todo: dict, work: list[dict]) -> None:
        """Requests that are no longer open to the user and not assessed by the user, and the content of
        evidence that no evaluation refers to any more."""
        busy = {(t["request_id"], t["skill"]) for t in work}
        used = {item["evidence_id"] for t in work for item in t["items"]}
        with conn:
            for r in conn.execute("SELECT review_request_id, skill, evidence_ids FROM emb_evaluations").fetchall():
                key = (r["review_request_id"], r["skill"])
                if key not in todo:
                    conn.execute("DELETE FROM emb_evaluations WHERE review_request_id = ? AND skill = ?", key)
                elif key not in busy:
                    used |= {int(i) for i in r["evidence_ids"].split(",") if i}
            for r in conn.execute("SELECT evidence_id FROM emb_evidence").fetchall():
                if r["evidence_id"] not in used:
                    conn.execute("DELETE FROM emb_evidence WHERE evidence_id = ?", (r["evidence_id"],))
                    conn.execute("DELETE FROM emb_chunks WHERE source = 'evidence' AND evidence_id = ?", (r["evidence_id"],))

    def _embed_missing(self, conn: sqlite3.Connection, url: str, model: str, only: list[int] | None, work: list[dict]) -> None:
        """Step 3, saved per batch, so that a stopped round goes on where it was. `only`: just the pieces
        of these requests, because the user is waiting."""
        with conn:   # another embedding model: every vector again, the texts stay
            conn.execute("UPDATE emb_chunks SET vector = NULL, search_vector = NULL, model = NULL WHERE model != ?", (model,))
            conn.execute("UPDATE emb_evidence SET vector = NULL, model = ? WHERE model != ?", (model, model))
        rows = conn.execute("SELECT * FROM emb_chunks WHERE search_vector IS NULL OR (own = 1 AND vector IS NULL) "
                            "ORDER BY own DESC, id").fetchall()
        if only is not None:
            evidence_ids = {item["evidence_id"] for t in work for item in t["items"]}
            rows = [r for r in rows if r["review_request_id"] in only or (r["source"] == "evidence" and r["evidence_id"] in evidence_ids)]
        todo = [(r["id"], "vector", r["text"]) for r in rows if r["own"] and r["vector"] is None]
        todo += [(r["id"], "search_vector", search_index.search_text(r)) for r in rows if r["search_vector"] is None]
        threads = ai_advice.laptop(self.database)["threads"]
        for i in range(0, len(todo), BATCH):
            self._step("Embeddings maken", done=i, total=len(todo))
            batch = todo[i:i + BATCH]
            found = self.embed(url, model, [text for _, _, text in batch], num_thread=threads)
            with conn:
                for (chunk_id, column, text), vector in zip(batch, found):
                    conn.execute(f"UPDATE emb_chunks SET {column} = ?, model = ? WHERE id = ?", (pack(vector), model, chunk_id))
        self._step("Embeddings maken", done=len(todo), total=len(todo))

    def _profiles(self, conn: sqlite3.Connection, work: list[dict], token: str | None, model: str) -> None:
        """Step 4: a vector per piece of evidence and per own request and skill."""
        def mean_of(where: str, values: tuple) -> list[float] | None:
            return mean([unpack(r[0]) for r in conn.execute(
                f"SELECT vector FROM emb_chunks WHERE own = 1 AND vector IS NOT NULL AND {where} ORDER BY part", values)])

        with conn:
            for r in conn.execute("SELECT evidence_id FROM emb_evidence WHERE vector IS NULL").fetchall():
                average = mean_of("source = 'evidence' AND evidence_id = ?", (r["evidence_id"],))
                if average:
                    conn.execute("UPDATE emb_evidence SET vector = ? WHERE evidence_id = ?", (pack(average), r["evidence_id"]))
            for target in work:
                key, ids = (target["request_id"], target["skill"]), [item["evidence_id"] for item in target["items"]]
                material = [unpack(r["vector"]) for r in conn.execute(
                    "SELECT vector FROM emb_chunks WHERE own = 1 AND source = 'self' AND vector IS NOT NULL "
                    "AND review_request_id = ? AND skill = ? ORDER BY part", key)]
                for evidence_id in ids:
                    row = conn.execute("SELECT vector FROM emb_evidence WHERE evidence_id = ?", (evidence_id,)).fetchone()
                    if row and row["vector"] is not None:
                        material.append(unpack(row["vector"]))
                profile = mean(material)
                signature = target["signature"] if token else target["signature"] + "|zonder-portflow"   # again next time
                conn.execute("INSERT OR REPLACE INTO emb_evaluations (review_request_id, skill, student_id, assessed, level, "
                             "date, evidence_ids, profile, signature, model, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                             (*key, target["student_id"], target["assessed"], target["level"], (target["date"] or "")[:10],
                              ",".join(map(str, ids)), pack(profile) if profile else None, signature, model,
                              datetime.now(timezone.utc).isoformat()))

    # Themes ---------------------------------------------------------------------------------------------

    def _themes(self, conn: sqlite3.Connection) -> None:
        url, chat_model = ai_advice.settings(self.database)
        model = model_name(self.database)
        try:
            can_name = self.has_model(url, chat_model)
        except ollama.OllamaError:
            can_name = False
        options = ai_advice.model_options(self.database)
        for code in SKILLS:
            if is_own(self.database, code):   # the user's themes are kept and grouped
                self._assign(conn, code)
                continue
            rows = conn.execute(
                "SELECT c.review_request_id, c.text, c.vector FROM emb_chunks c JOIN emb_evaluations ee "
                "ON ee.review_request_id = c.review_request_id AND ee.skill = c.skill "
                "WHERE c.source = 'assessment' AND c.own = 1 AND c.vector IS NOT NULL AND c.skill = ? AND ee.assessed = 1 AND c.model = ? "
                "ORDER BY c.review_request_id", (code, model)).fetchall()
            signature = hashlib.sha1(json.dumps([model, can_name, [r[0] for r in rows]]).encode()).hexdigest()
            if db.get_setting(self.database, THEME_SIGNATURE.format(code)) == signature:
                continue
            groups = []
            if len(rows) >= MIN_THEME:
                self._step(f"Thema's maken bij {code}")
                vectors = [unpack(r["vector"]) for r in rows]
                k = max(2, min(6, round(math.sqrt(len(rows) / 2))))
                for members, centre in kmeans(vectors, k):
                    closest = sorted(members, key=lambda i: -_dot(vectors[i], centre))[:6]
                    name = ""
                    if can_name:
                        self._step(f"Thema's maken bij {code}: een naam bedenken")
                        name = theme_name(self.chat, url, chat_model, code, [rows[i]["text"] for i in closest], options)
                    best: dict[int, float] = {}
                    for i in members:   # per assessment its most similar chunk
                        rid = rows[i]["review_request_id"]
                        best[rid] = max(best.get(rid, -1.0), _dot(vectors[i], centre))
                    groups.append((name, sorted(([rid, round(sim, 4)] for rid, sim in best.items()), key=lambda m: -m[1])))
            groups.sort(key=lambda g: -len(g[1]))
            with conn:
                conn.execute("DELETE FROM emb_themes WHERE skill = ?", (code,))
                conn.executemany("INSERT INTO emb_themes (skill, number, name, members) VALUES (?, ?, ?, ?)",
                                 [(code, n, name or f"Thema {n}", json.dumps(members))
                                  for n, (name, members) in enumerate(groups, start=1)])
            db.set_setting(self.database, THEME_SIGNATURE.format(code), signature)

    # The user's own themes ---------------------------------------------------------------------------

    def _regroup(self, conn: sqlite3.Connection) -> None:
        """the user's themes get a (new) vector where needed, and their explanations again."""
        codes = [code for code in SKILLS if is_own(self.database, code)]
        url = ai_advice.settings(self.database)[0]
        model = model_name(self.database)
        if codes and not self.has_model(url, model):
            raise ollama.OllamaError(f"Het embeddingmodel {model} staat niet in Ollama. Open AI-overzicht instellen.")
        for number, code in enumerate(codes, start=1):
            self._step(f"Thema's indelen bij {code}", done=number - 1, total=len(codes))
            self._assign(conn, code)
        self._set(done=len(codes), total=len(codes))

    def _assign(self, conn: sqlite3.Connection, code: str) -> None:
        """per theme of this skill the own explanations at least THEME_SIMILARITY alike, most
        alike first; an explanation can fall under more than one theme."""
        url = ai_advice.settings(self.database)[0]
        model = model_name(self.database)
        themes = conn.execute("SELECT number, name, description, vector, model FROM emb_themes WHERE skill = ? "
                              "ORDER BY number", (code,)).fetchall()
        if not themes:
            return
        missing = [t for t in themes if t["vector"] is None or t["model"] != model]
        if missing:
            self._step(f"Thema's indelen bij {code}")
            threads = ai_advice.laptop(self.database)["threads"]
            vectors = self.embed(url, model, [theme_text(t["name"], t["description"]) for t in missing], num_thread=threads)
            with conn:
                conn.executemany("UPDATE emb_themes SET vector = ?, model = ? WHERE skill = ? AND number = ?",
                                 [(pack(v), model, code, t["number"]) for t, v in zip(missing, vectors)])
            themes = conn.execute("SELECT number, name, description, vector, model FROM emb_themes WHERE skill = ? "
                                  "ORDER BY number", (code,)).fetchall()
        chunks = [(r["review_request_id"], unpack(r["vector"])) for r in conn.execute(
            "SELECT c.review_request_id, c.vector FROM emb_chunks c JOIN emb_evaluations ee "
            "ON ee.review_request_id = c.review_request_id AND ee.skill = c.skill "
            "WHERE c.source = 'assessment' AND c.own = 1 AND c.vector IS NOT NULL AND c.skill = ? AND ee.assessed = 1 AND c.model = ?", (code, model))]
        updates = []
        for t in themes:
            centre = unpack(t["vector"])
            best: dict[int, float] = {}
            for rid, vector in chunks:
                best[rid] = max(best.get(rid, -1.0), _dot(vector, centre))
            members = sorted(([rid, round(sim, 4)] for rid, sim in best.items() if sim >= THEME_SIMILARITY),
                             key=lambda m: -m[1])
            updates.append((json.dumps(members), code, t["number"]))
        with conn:
            conn.executemany("UPDATE emb_themes SET members = ? WHERE skill = ? AND number = ?", updates)


def theme_text(name: str, description: str) -> str:
    """what is embedded of a theme."""
    return f"{name}. {description}".strip() if description else name


def is_own(database: str, code: str) -> bool:
    return bool(db.get_setting(database, THEME_OWN.format(code)))


def _clean(name: str, description: str) -> tuple[str, str] | None:
    name, description = " ".join(name.split())[:80], description.strip()[:1000]
    return (name, description) if name else None


def add_theme(database: str, code: str, name: str, description: str = "") -> bool:
    """a new theme at the end; not grouped until "Opnieuw indelen"."""
    cleaned = _clean(name, description)
    if code not in SKILLS or cleaned is None:
        return False
    conn = db.connect(database)
    try:
        with conn:
            number = conn.execute("SELECT COALESCE(MAX(number), 0) + 1 FROM emb_themes WHERE skill = ?", (code,)).fetchone()[0]
            conn.execute("INSERT INTO emb_themes (skill, number, name, members, description) VALUES (?, ?, ?, '[]', ?)",
                         (code, number, *cleaned))
    finally:
        conn.close()
    db.set_setting(database, THEME_OWN.format(code), "1")
    return True


def save_theme(database: str, code: str, number: int, name: str, description: str = "") -> bool:
    """a new name or description; the theme needs grouping again."""
    cleaned = _clean(name, description)
    if cleaned is None:
        return False
    conn = db.connect(database)
    try:
        with conn:
            changed = conn.execute("UPDATE emb_themes SET name = ?, description = ?, vector = NULL, model = NULL "
                                   "WHERE skill = ? AND number = ?", (*cleaned, code, number)).rowcount
    finally:
        conn.close()
    if changed:
        db.set_setting(database, THEME_OWN.format(code), "1")
    return bool(changed)


def delete_theme(database: str, code: str, number: int) -> bool:
    """only the theme; the assessments stay."""
    conn = db.connect(database)
    try:
        with conn:
            deleted = conn.execute("DELETE FROM emb_themes WHERE skill = ? AND number = ?", (code, number)).rowcount
    finally:
        conn.close()
    if deleted:
        db.set_setting(database, THEME_OWN.format(code), "1")
    return bool(deleted)


def _dot(a: list[float], b: list[float]) -> float:
    return sum(x * y for x, y in zip(a, b))


def _normalized(v: list[float]) -> list[float]:
    norm = math.sqrt(sum(x * x for x in v)) or 1.0
    return [x / norm for x in v]


def kmeans(vectors: list[list[float]], k: int, rounds: int = 15, seed: int = 44) -> list[tuple[list[int], list[float]]]:
    """groups of similar (normalized) vectors: spherical k-means with a fixed start, so the same
    assessments give the same themes. Returns (member indexes, centre) per non-empty group."""
    rng = random.Random(seed)
    centres = [vectors[rng.randrange(len(vectors))]]
    while len(centres) < k:   # k-means++: the next centre far from the ones so far
        distances = [min(1 - _dot(v, c) for c in centres) for v in vectors]
        total = sum(distances)
        if total <= 0:
            break
        pick, acc = rng.random() * total, 0.0
        for i, d in enumerate(distances):
            acc += d
            if acc >= pick:
                centres.append(vectors[i])
                break
    assignment = [-1] * len(vectors)
    for _ in range(rounds):
        changed = False
        for i, v in enumerate(vectors):
            best = max(range(len(centres)), key=lambda c: _dot(v, centres[c]))
            if best != assignment[i]:
                assignment[i], changed = best, True
        for c in range(len(centres)):
            members = [vectors[i] for i, a in enumerate(assignment) if a == c]
            if members:
                centres[c] = _normalized(mean(members))
        if not changed:
            break
    groups = []
    for c, centre in enumerate(centres):
        members = [i for i, a in enumerate(assignment) if a == c]
        if members:
            groups.append((members, centre))
    return groups


THEME_SYSTEM = ("Je krijgt een aantal toelichtingen van een coach of gildemeester bij beoordelingen van de vaardigheid {skill}. "
                "Geef in het Nederlands een korte naam, hoogstens zes woorden, voor wat deze toelichtingen gemeen hebben. "
                "Ontwikkelingsgericht en niet beoordelend; geen namen van personen.")


def theme_name(chat, url: str, model: str, code: str, texts: list[str], options: dict) -> str:
    """a short name for a group, from the local language model; '' when it does not work."""
    question = "\n\n".join(f"Toelichting {i}:\n{t[:1500]}" for i, t in enumerate(texts, start=1))
    try:
        answer = chat(url, model, THEME_SYSTEM.format(skill=f"{code} ({NAMES[code]})"), question,
                      {"type": "object", "required": ["naam"], "properties": {"naam": {"type": "string"}}},
                      num_ctx=8192, num_thread=options.get("num_thread"), keep_alive=options.get("keep_alive"), timeout=600)
    except ollama.OllamaError:
        return ""
    name = str(answer.get("naam") or "").strip().strip(".") if isinstance(answer, dict) else ""
    return name[:80]


# For the pages ---------------------------------------------------------------------------

def available(conn: sqlite3.Connection) -> bool:
    """whether there are embeddings of own assessments at all."""
    return conn.execute("SELECT 1 FROM emb_evaluations WHERE assessed = 1 LIMIT 1").fetchone() is not None


def _own_text(conn: sqlite3.Connection, request_id: int, skill: str, me: str | None) -> str:
    for r in conn.execute("SELECT assessor, text FROM evaluations WHERE review_request_id = ? AND skill = ? "
                          "AND kind = 'assessed'", (request_id, skill)):
        if is_me(r["assessor"], me):
            return plain_text(r["text"] or "")
    return ""


def _me(conn: sqlite3.Connection) -> str | None:
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (S_USER_NAME,)).fetchone()
    return row[0] if row else None


def _item(conn, row, skill: str, me: str | None, similarity: float | None = None) -> dict:
    return {"request_id": row["review_request_id"], "student": row["student"], "level": row["level"],
            "date": _nl(_day(row["date"])), "text": _own_text(conn, row["review_request_id"], skill, me),
            "similarity": round(similarity * 100) if similarity is not None else None}


def similar(conn: sqlite3.Connection, request_id: int, skill: str, k: int = NEIGHBOURS) -> dict | None:
    """the k own assessments of this skill most like this request, with the spread of their
    levels. None when this request has no profile yet."""
    use_vectors(conn)
    row = conn.execute("SELECT profile, model FROM emb_evaluations WHERE review_request_id = ? AND skill = ?",
                       (request_id, skill)).fetchone()
    if row is None or row["profile"] is None:
        return None
    me = _me(conn)
    rows = conn.execute(
        "SELECT ee.review_request_id, ee.level, ee.date, s.name AS student, vec_distance_cosine(ee.profile, ?) AS distance "
        "FROM emb_evaluations ee JOIN students s ON s.id = ee.student_id "
        "WHERE ee.skill = ? AND ee.assessed = 1 AND ee.profile IS NOT NULL AND ee.model = ? AND ee.review_request_id != ? "
        "ORDER BY distance LIMIT ?", (row["profile"], skill, row["model"], request_id, k)).fetchall()
    full = full_assessments(conn)   # embedded before this rule; the next full round removes them
    items = [_item(conn, r, skill, me, 1 - r["distance"]) for r in rows
             if r["distance"] is not None and r["review_request_id"] not in full]
    levels: dict[int, int] = {}
    for i in items:
        if i["level"] is not None:
            levels[i["level"]] = levels.get(i["level"], 0) + 1
    return {"items": items, "levels": sorted(levels.items())}


def history(conn: sqlite3.Connection, request_id: int, skill: str, student_id: int) -> list[dict]:
    """the user's earlier assessments of this student for this skill, oldest first."""
    me = _me(conn)
    result = []
    for r in conn.execute("SELECT review_request_id, level, date, assessor, text FROM evaluations WHERE student_id = ? "
                          "AND skill = ? AND kind = 'assessed' AND review_request_id IS NOT NULL AND review_request_id != ? "
                          "ORDER BY date, id", (student_id, skill, request_id)):
        if is_me(r["assessor"], me):
            result.append({"request_id": r["review_request_id"], "level": r["level"], "date": _nl(_day(r["date"])),
                           "text": plain_text(r["text"] or "")})
    return result


def lookalikes(conn: sqlite3.Connection, request_id: int, skill: str) -> dict[int, dict]:
    """per piece of evidence of this request, an earlier, different piece of evidence of the same
    student (in an assessment of the user) that is very much like it."""
    use_vectors(conn)
    row = conn.execute("SELECT student_id, evidence_ids FROM emb_evaluations WHERE review_request_id = ? AND skill = ?",
                       (request_id, skill)).fetchone()
    if row is None or not row["evidence_ids"]:
        return {}
    earlier: dict[int, tuple[int, str]] = {}   # evidence id -> (request id, date) of the latest assessment it was in
    for r in conn.execute("SELECT review_request_id, date, evidence_ids FROM emb_evaluations WHERE student_id = ? "
                          "AND assessed = 1 AND review_request_id != ? ORDER BY date", (row["student_id"], request_id)):
        for i in r["evidence_ids"].split(","):
            if i:
                earlier[int(i)] = (r["review_request_id"], r["date"])
    own = [int(i) for i in row["evidence_ids"].split(",") if i]
    result = {}
    for evidence_id in own:
        candidates = [i for i in earlier if i != evidence_id]
        mine = conn.execute("SELECT vector FROM emb_evidence WHERE evidence_id = ?", (evidence_id,)).fetchone()
        if not candidates or mine is None or mine["vector"] is None:
            continue
        marks = ", ".join("?" * len(candidates))
        best = conn.execute(f"SELECT evidence_id, name, vec_distance_cosine(vector, ?) AS distance FROM emb_evidence "
                            f"WHERE vector IS NOT NULL AND evidence_id IN ({marks}) ORDER BY distance LIMIT 1",
                            (mine["vector"], *candidates)).fetchone()
        if best and best["distance"] is not None and 1 - best["distance"] >= LOOKALIKE:
            other_request, day = earlier[best["evidence_id"]]
            result[evidence_id] = {"name": best["name"] or "Bewijsstuk", "date": _nl(_day(day)), "request_id": other_request}
    return result


def themes(conn: sqlite3.Connection, skill: str) -> dict:
    """the themes of this skill, largest first (automatic) or in the user's order, each
    with its assessments, most like the theme first; 'enough' False when there are
    fewer than MIN_THEME own assessments."""
    me = _me(conn)
    full = full_assessments(conn)   # embedded before this rule; the next round removes them
    count = sum(1 for r in conn.execute("SELECT review_request_id FROM emb_evaluations WHERE skill = ? AND assessed = 1",
                                        (skill,)) if r[0] not in full)
    own = bool(conn.execute("SELECT 1 FROM settings WHERE key = ? AND value != ''", (THEME_OWN.format(skill),)).fetchone())
    result = []
    for t in conn.execute("SELECT * FROM emb_themes WHERE skill = ? ORDER BY number", (skill,)):
        scores: dict[int, float | None] = {}
        for m in json.loads(t["members"]):   # [id, similarity]; before ranked members only ids
            rid, sim = (m[0], m[1]) if isinstance(m, list) else (m, None)
            if rid not in full:
                scores.setdefault(rid, sim)
        rows = conn.execute(
            f"SELECT ee.review_request_id, ee.level, ee.date, s.name AS student FROM emb_evaluations ee "
            f"JOIN students s ON s.id = ee.student_id WHERE ee.skill = ? AND ee.review_request_id IN "
            f"({', '.join('?' * len(scores))}) ORDER BY ee.date DESC", (skill, *scores)).fetchall() if scores else []
        items = [_item(conn, r, skill, me, scores[r["review_request_id"]]) for r in rows]
        items.sort(key=lambda i: -(i["similarity"] if i["similarity"] is not None else -1))
        result.append({"number": t["number"], "name": t["name"], "description": t["description"], "items": items,
                       "pending": own and t["vector"] is None})
    return {"enough": count >= MIN_THEME, "count": count, "themes": result, "own": own, "top": THEME_TOP}


def page(conn: sqlite3.Connection, request_id: int, codes: list[str], student_id: int | None) -> dict | None:
    """Comparable work for the evaluation page, per skill; None for an eindassessment (not
    embedded, so nothing to compare)."""
    if request_id in full_assessments(conn):
        return None
    if not available(conn) or not student_id:
        return {"available": False, "skills": {}}
    skills = {}
    for code in codes:
        skills[code] = {"similar": similar(conn, request_id, code), "history": history(conn, request_id, code, student_id),
                        "lookalikes": lookalikes(conn, request_id, code), "themes": themes(conn, code)}
    return {"available": True, "skills": skills}


def counts(conn: sqlite3.Connection) -> dict:
    """what has been embedded."""
    def one(sql: str) -> int:
        return conn.execute(sql).fetchone()[0]
    return {"assessments": one("SELECT COUNT(*) FROM emb_evaluations WHERE assessed = 1"),
            "open": one("SELECT COUNT(*) FROM emb_evaluations WHERE assessed = 0"),
            "evidence": one("SELECT COUNT(*) FROM emb_evidence"),
            "chunks": one("SELECT COUNT(*) FROM emb_chunks")}
