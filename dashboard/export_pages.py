"""The pages of the export of one student (spec 054): from what student_export fetched into the
pages of the zip, the names of every file in it, and gegevens.json. No Portflow calls here.

The parts that are also on the student page (progress table, weeks, open and assessed requests,
feedback figures) come from the temporary database with the same functions as the student page
(F11). Labels are Dutch: they are shown to the reader of the zip.
"""

import mimetypes
import re
from datetime import date, datetime
from pathlib import Path
from urllib.parse import quote

from jinja2 import Environment, FileSystemLoader
from markupsafe import Markup

from . import evidence as evidence_data, feedback, markdown_text, notes as note_data, overview, progress, semesters, student_guilds, timeline
from .evaluation_page import STATUS_TEXT, mentioned_ids
from .evaluation_panel import _role as dashboard_role, _staff as dashboard_staff
from .evidence_files import files_of
from .portflow_fetch import parse_feedback_item, request_goal_names
from .version import VERSION

NAME_LIMIT = 60   # technical requirement: short paths (Windows)
_FORBIDDEN = re.compile(r'[<>:"/\\|?*\x00-\x1f]')
_GOAL_CODE = re.compile(r"^([A-Z]{2,5}(?:-[A-Z]{2,5})+)\s+(.+)$")
PORTFLOW_ROLES = {"coach": "coach", "teacher": "docent", "assessor": "beoordelaar", "supervisor": "begeleider",
                  "student": "medestudent", "peer": "medestudent", "self": "zelfevaluatie"}
LEVEL_CLASS = {"n0": "l-0", "n1": "l-1", "n2": "l-2", "grey": "l-grey", "na": "l-grey"}
NOT_LINKED = "Niet gekoppeld aan een doel"
NOTES_PAGE = "notities.html"   # spec 058, F15
TEMPLATES = Path(__file__).resolve().parent / "templates" / "export"


# Names (F5, technical requirement) ---------------------------------------------------------------

def clean(text: str | None, limit: int | None = None) -> str:
    """A name Windows and macOS accept: forbidden characters become '-', no dot or space at the end."""
    text = _FORBIDDEN.sub("-", " ".join(str(text or "").split()))
    if limit and len(text) > limit:
        text = text[:limit]
    return text.strip(" .") or "naamloos"


def zip_name(name: str, number: str, day: date) -> str:
    """F5: 'Voornaam tussenvoegsels Achternaam - studentnummer - export JJJJ-MM-DD' (without .zip)."""
    return clean(f"{name} - {number} - export {day.isoformat()}")


class Names:
    """Unique names in one folder: a second 'x' becomes 'x (2)' (case does not count)."""

    def __init__(self):
        self.used: set[str] = set()

    def take(self, stem: str, suffix: str = "") -> str:
        candidate, number = stem, 2
        while (candidate + suffix).casefold() in self.used:
            candidate, number = f"{stem} ({number})", number + 1
        self.used.add((candidate + suffix).casefold())
        return candidate + suffix


def extension(original: str, mime: str) -> str:
    suffix = Path(original or "").suffix.lower()
    if re.fullmatch(r"\.[a-z0-9]{1,6}", suffix):
        return suffix
    guessed = mimetypes.guess_extension((mime or "").split(";")[0].strip()) if mime else None
    return {".jpe": ".jpg"}.get(guessed, guessed) or ""


def nl(day: date | None) -> str:
    return day.strftime("%d-%m-%Y") if day else ""


def iso_day(value) -> date | None:
    try:
        return date.fromisoformat(str(value or "")[:10])
    except ValueError:
        return None


def local_day(value) -> date | None:
    return evidence_data._local_day(value) if isinstance(value, str) else None


def size_text(size: int | None) -> str:
    if not size:
        return ""
    if size < 1024 * 1024:
        return f"{max(1, round(size / 1024))} kB"
    return f"{size / (1024 * 1024):.1f} MB".replace(".", ",")


def goal_parts(name: str) -> tuple[str | None, str]:
    """'SW-RE Software Realiseren' -> ('SW-RE', 'Software Realiseren'); otherwise (None, name)."""
    match = _GOAL_CODE.match(name or "")
    return (match.group(1), match.group(2)) if match else (None, name or "Doel")


# The model ------------------------------------------------------------------------------------------

class Model:
    """Everything in the zip: goals, requests, evaluations, evidence and files, with their paths."""

    def __init__(self, snapshot: dict):
        self.s = snapshot
        self.conn = conn = snapshot["conn"]
        self.start, self.end = snapshot["period"]["start"], snapshot["period"]["end"]
        sid = snapshot["student_id"]
        student = conn.execute("SELECT * FROM students WHERE id = ?", (sid,)).fetchone()
        self.root = zip_name(student["name"], (student["student_number"] or "").strip(), snapshot["today"])
        self.excluded = {progress.normalize_name(r[0]) for r in conn.execute("SELECT name_key FROM excluded_assessors")}
        self.staff = dashboard_staff(conn)
        self.row = next(r for r in overview.student_rows(conn, snapshot["today"]) if r["id"] == sid)
        self.skill_set = self.row["skill_set"]   # spec 076, F9: the skills of the student's set
        self.codes = list(self.skill_set.codes)
        self.names = {c: self.skill_set.names.get(c, c) for c in self.codes}
        self.categories = {c: self.skill_set.categories.get(c, "") for c in self.codes}
        self.student = self._student(student)
        # Spec 058, F15: the notes made in the period, if the user chose to take them along.
        self.notes = note_data.in_period(conn, sid, self.start, self.end) if snapshot.get("notes") else None
        self._goals()
        self._requests()
        self._entries()
        self._evidence()
        self._finish()

    # Building ---------------------------------------------------------------------------------

    def _student(self, student) -> dict:
        number = student["semester"]
        semester = self.conn.execute("SELECT * FROM semesters WHERE number = ?", (number,)).fetchone() if number else None
        semester_text = ""
        if number:
            phase, _ = semesters.phase(number)
            semester_text = f"{number} · {phase}"
            if semester and semester["osiris_code"]:
                semester_text += f" ({semester['osiris_code']})"
        guilds = student_guilds.of_student(self.conn, student["id"])
        return {"id": student["id"], "name": student["name"], "number": (student["student_number"] or "").strip(),
                "semester": number, "semester_text": semester_text, "semester_row": dict(semester) if semester else None,
                "project": self.row["squad_full_name"] or "", "track": self.row["track"] or "",
                "coach": self.row["coach_full"] or "",
                "guilds": [{"code": g["code"], "name": g["guild_name"], "master": g["guild_master"] or ""} for g in guilds],
                "portflow_user_id": student["portflow_user_id"]}

    def _goals(self) -> None:
        """F13: the skills of the student's set always, in their order (spec 076); other goals after them
        (kept or not in _finish)."""
        self.goals: dict[str, dict] = {}
        self.goal_of: dict[tuple[int, int], str] = {}
        for code in self.codes:
            self.goals[code] = {"key": code, "code": code, "name": self.names[code], "skill": True,
                                "category": self.categories[code], "entries": [], "evidence": []}
        for p in self.s["portfolios"]:
            for g in p["goals"]:
                name = " ".join(str(g.get("name") or "").split())
                code = self.skill_set.match(name)
                key = code or "goal:" + name.casefold()
                if key not in self.goals:
                    short, rest = goal_parts(name)
                    self.goals[key] = {"key": key, "code": short, "name": rest if short else name, "skill": False,
                                       "category": "", "entries": [], "evidence": [], "portflow_name": name}
                self.goal_of[(p["portfolio_id"], g["id"])] = key

    def _requests(self) -> None:
        self.requests: dict[int, dict] = {}
        for p in self.s["portfolios"]:
            for r in p["requests"]:
                rid = r.get("id")
                if rid not in self.s["wanted"] or rid in self.requests:
                    continue
                results = p["results"].get(rid) or {}
                self.requests[rid] = {
                    "id": rid, "portfolio_id": p["portfolio_id"], "title": str(r.get("title") or "Evaluatieverzoek"),
                    "note": r.get("note") if isinstance(r.get("note"), str) else "",
                    "created": local_day(r.get("created_at")), "status": self.s["statuses"].get(rid),
                    "results": results, "open_reviewers": self._open_reviewers(results),
                    "reviews": [], "goals": [], "full": False, "entries": []}
            for review in p["reviews"]:
                invitation = review.get("invitation") if isinstance(review.get("invitation"), dict) else {}
                rid = invitation.get("review_request_id")
                if rid not in self.requests:
                    continue
                reviewer = review.get("reviewer") if isinstance(review.get("reviewer"), dict) else {}
                role = str(review.get("role") or "")
                self.requests[rid]["reviews"].append({
                    "id": review.get("id"), "self": role == "self", "portflow_role": role,
                    "author": " ".join(str(reviewer.get("name") or "").split()) or "Onbekend",
                    "date": local_day(invitation.get("submitted_at") or review.get("created_at")),
                    "comment": review.get("comment") if isinstance(review.get("comment"), str) else ""})
        for r in self.requests.values():
            r["reviews"].sort(key=lambda v: (not v["self"], v["date"] or date.max, v["id"] or 0))

    @staticmethod
    def _open_reviewers(results: dict) -> list[str]:
        from .portflow_fetch import open_reviewers
        return open_reviewers(results)

    def _entries(self) -> None:
        """F14, F16: every self-evaluation and assessment of the export, on every goal."""
        self.entries: list[dict] = []
        for p in self.s["portfolios"]:
            for g in p["goals"]:
                key = self.goal_of[(p["portfolio_id"], g["id"])]
                goal = self.goals[key]
                for item in p["items"].get(g["id"], []):
                    row = parse_feedback_item(item, key if goal["skill"] else goal.get("portflow_name", key),
                                              self.s["statuses"])
                    if row is None:
                        continue
                    rid = row["review_request_id"]
                    day = iso_day(row["date"])
                    if rid not in self.requests and not (rid is None and day and self.start <= day <= self.end):
                        continue
                    reason = progress.not_counted_reason(row, self.excluded, self.start, self.end) \
                        if row["kind"] == "assessed" else None
                    entry = dict(row, goal=key, day=day, counts=row["kind"] == "assessed" and reason is None,
                                 reason=reason, role=self._role(row, goal, rid) if row["kind"] == "assessed" else "")
                    self.entries.append(entry)
                    goal["entries"].append(entry)
                    if rid in self.requests:
                        self.requests[rid]["entries"].append(entry)
        for goal in self.goals.values():
            goal["entries"].sort(key=lambda e: (e["day"] or date.min, e["kind"] != "self"))
        for r in self.requests.values():
            skills = {e["goal"] for e in r["entries"] if e["kind"] == "self"} | set(self._request_codes(r["results"]))
            # F18: as the dashboard recognises a full assessment (spec 076, F8: not per peilmoment)
            r["full"] = not self.skill_set.per_moment and set(self.codes) <= skills
            if r["full"]:   # spec 059, F2: the final levels of a self-assessment do not count as evaluations
                for e in r["entries"]:
                    if e["counts"]:
                        e["counts"], e["reason"] = False, "zelfassessment"
            keys = {e["goal"] for e in r["entries"]} | set(self._request_codes(r["results"]))
            for c in (r["results"] or {}).get("criteria") or []:
                if isinstance(c, dict) and c.get("excluded") is not True and not self.skill_set.match(c.get("name")):
                    keys.add("goal:" + " ".join(str(c.get("name") or "").split()).casefold())
            r["goals"] = [k for k in self.goals if k in keys]

    def _request_codes(self, results) -> list[str]:
        """The skills of the student's set that an open request asks about (its criteria)."""
        return [code for code in (self.skill_set.match(n) for n in request_goal_names(results)) if code]

    def _role(self, row: dict, goal: dict, rid: int | None) -> str:
        """The role of an assessor: Coaches and Gildemeesters first, then the role in Portflow."""
        if goal["skill"]:
            role = dashboard_role(row["assessor"], goal["key"], self.staff)
        else:
            coach, master = self.staff.get(progress.name_key(row["assessor"]), (False, False))
            role = "gildemeester" if master else "coach" if coach else "overig"
        if role != "overig":
            return role
        for review in (self.requests.get(rid) or {}).get("reviews", []):
            if progress.normalize_name(review["author"]) == progress.normalize_name(row["assessor"]):
                return PORTFLOW_ROLES.get(review["portflow_role"], review["portflow_role"] or "")
        return ""

    def _evidence(self) -> None:
        """F22-F25: the evidence of the export, oldest first, with its page and files."""
        threads: dict[int, list[dict]] = {}
        for t in feedback._threads(self.conn, self.student["id"], feedback.REQUEST) + \
                feedback._threads(self.conn, self.student["id"], feedback.REMARK):
            threads.setdefault(t["evidence_id"], []).append(feedback._thread(t) | {"day": t["day"]})
        self.evidence: dict[int, dict] = {}
        self.files: list[dict] = []
        names, file_names = Names(), Names()
        items = sorted(self.s["evidence"].values(), key=lambda i: (local_day(i["created_at"]) or date.min, i["evidence_id"]))
        for item in items:
            eid = item["evidence_id"]
            detail = self.s["details"].get(eid)
            version = detail.get("latest_version") if detail and isinstance(detail.get("latest_version"), dict) else {}
            created = local_day(item["created_at"])
            base = names.take(clean(f"{created.isoformat() if created else 'zonder datum'} {item['name'] or 'Bewijsstuk'}",
                                    NAME_LIMIT))
            raw_kind = item["kind"] or (detail or {}).get("latest_version_type") or ""
            ev = {"id": eid, "portfolio_id": item["portfolio_id"], "name": item["name"] or "Bewijsstuk",
                  "raw_kind": raw_kind, "kind": evidence_data.KINDS.get(raw_kind, raw_kind or "onbekend"),
                  "created": created, "updated": local_day(item["updated_at"]),
                  "versions": (detail or {}).get("versions_count") or 1, "collections": list(item["collections"]),
                  "goals": self._evidence_goals(item), "description": str((detail or {}).get("description") or ""),
                  "text": "", "url": "", "files": [], "threads": [], "mentioned_in": [],
                  "path": f"bewijsstukken/{base}.html", "base": base, "no_detail": detail is None,
                  "feedback_requests": 0, "remarks": 0}
            images = []
            for f in version.get("files") or []:
                if not isinstance(f, dict):
                    continue
                if isinstance(f.get("free_text"), dict):
                    ev["text"] += str(f["free_text"].get("free_text") or "")
                    images += [i for i in f["free_text"].get("images") or []]
                for key in ("url", "link"):
                    value = f.get(key) if isinstance(f.get(key), str) else (f.get(key) or {}).get("url") \
                        if isinstance(f.get(key), dict) else None
                    if value and value.startswith(("http://", "https://")):
                        ev["url"] = value
            originals = files_of(version)
            for f in originals:
                ext = extension(f["name"], f["mime"])
                stem = base if len(originals) == 1 else clean(f"{base} - {Path(f['name']).stem}", NAME_LIMIT)
                if ext and stem.lower().endswith(ext.lower()) and len(stem) > len(ext):
                    stem = stem[:-len(ext)].rstrip(" .") or stem  # title "Plan.docx" → "Plan.docx", not "Plan.docx.docx"
                record = {"evidence_id": eid, "evidence_name": ev["name"], "portfolio_id": item["portfolio_id"],
                          "file_id": f["id"], "url": None, "original": f["name"], "mime": f["mime"],
                          "path": "bestanden/" + file_names.take(stem, ext), "size": None, "sha256": "", "missing": ""}
                ev["files"].append(record)
            for number, image in enumerate(images, start=1):
                record = self._image(image, ev, item["portfolio_id"], number, file_names)
                ev["files"].append(record)
            self.files.extend(f for f in ev["files"] if not f["missing"])
            ev["threads"] = sorted(threads.get(eid, []), key=lambda t: t["day"] or date.min)
            ev["feedback_requests"] = sum(1 for t in ev["threads"] if t["is_request"])
            ev["remarks"] = len(ev["threads"]) - ev["feedback_requests"]
            self.evidence[eid] = ev
            for key in ev["goals"]:
                self.goals[key]["evidence"].append(ev)

    def _image(self, image, ev: dict, portfolio_id: int, number: int, file_names: Names) -> dict:
        """F23: an image in a text: '… - afbeelding 1.png'. Portflow's form of `images` is not known
        for certain (API §4.7); a signed link or a version file id are used, otherwise it is missing."""
        url, file_id, original, mime = None, None, "", ""
        if isinstance(image, str):
            url = image
        elif isinstance(image, dict):
            for key in ("download_url", "url", "object_url", "src"):
                if isinstance(image.get(key), str):
                    url = image[key]
                    break
            if url is None and str(image.get("id") or "").isdigit():
                file_id = int(image["id"])
            original = str(image.get("file_name") or image.get("filename") or image.get("name") or "")
            mime = str(image.get("content_type") or image.get("type") or "")
        from .evidence_files import is_portflow_storage
        if url is not None and not is_portflow_storage(url):
            url = None
        ext = extension(original, mime) or ".png"
        record = {"evidence_id": ev["id"], "evidence_name": ev["name"], "portfolio_id": portfolio_id,
                  "file_id": file_id, "url": url, "original": original or f"afbeelding {number}{ext}", "mime": mime,
                  "path": "bestanden/" + file_names.take(clean(f"{ev['base']} - afbeelding {number}", NAME_LIMIT + 14), ext),
                  "size": None, "sha256": "", "missing": "" if (url or file_id) else
                  "de afbeelding in de tekst kon niet worden herkend."}
        return record

    def _evidence_goals(self, item: dict) -> list[str]:
        keys = []
        for goal in item.get("goals") or []:
            key = self.goal_of.get((item["portfolio_id"], goal.get("id")))
            if key is None:
                code = self.skill_set.match(goal.get("name"))
                key = code or "goal:" + " ".join(str(goal.get("name") or "").split()).casefold()
                if key not in self.goals:
                    short, rest = goal_parts(goal.get("name") or "")
                    self.goals[key] = {"key": key, "code": short, "name": rest if short else goal.get("name") or "Doel",
                                       "skill": False, "category": "", "entries": [], "evidence": []}
            if key not in keys:
                keys.append(key)
        return keys

    def _finish(self) -> None:
        """Paths of the goals and requests, and the links from evidence to the requests that mention it."""
        kept = [g for g in self.goals.values() if g["skill"] or g["entries"] or g["evidence"]]
        for number, goal in enumerate(kept, start=1):
            label = f"{goal['code']} {goal['name']}" if goal["code"] else goal["name"]
            goal["number"] = number
            goal["label"] = label
            goal["path"] = f"doelen/{clean(f'{number:02d} {label}', NAME_LIMIT + 3)}.html"
        self.goal_list = kept
        self.loose = [ev for ev in self.evidence.values() if not ev["goals"]]
        self.loose_path = f"doelen/00 {NOT_LINKED}.html"
        names = {"evaluaties": Names(), "assessment": Names()}
        for r in sorted(self.requests.values(), key=lambda r: (r["created"] or date.min, r["id"])):
            folder = "assessment" if r["full"] else "evaluaties"
            day = r["created"] or min((e["day"] for e in r["entries"] if e["day"]), default=None)
            r["day"] = day
            r["path"] = f"{folder}/" + names[folder].take(
                clean(f"{day.isoformat() if day else 'zonder datum'} {r['title']}", NAME_LIMIT), ".html")
            texts = [r["note"]] + [v["comment"] for v in r["reviews"]] + [e["text"] for e in r["entries"]]
            for eid in set().union(*(mentioned_ids(t) for t in texts)):
                if eid in self.evidence:
                    self.evidence[eid]["mentioned_in"].append(r)
        for e in self.entries:
            r = self.requests.get(e["review_request_id"])
            e["request"] = r
        self.assessments = sorted((r for r in self.requests.values() if r["full"]),
                                  key=lambda r: (r["day"] or date.min, r["id"]), reverse=True)
        self.evaluations = sorted((r for r in self.requests.values() if not r["full"]),
                                  key=lambda r: (r["day"] or date.min, r["id"]))

    # What pages need ------------------------------------------------------------------------------

    def goal_assessment(self, goal: dict) -> dict | None:
        """F14 (4), F20: the newest self-assessment with this goal: the chosen and the given level."""
        for r in self.assessments:
            mine = [e for e in r["entries"] if e["goal"] == goal["key"]]
            if mine or goal["key"] in r["goals"]:
                chosen = next((e for e in mine if e["kind"] == "self"), None)
                given = [e for e in mine if e["kind"] == "assessed"]
                return {"request": r, "chosen": chosen, "given": given,
                        "differs": bool(chosen and chosen["level"] and any(
                            g["level"] and g["level"] != chosen["level"] for g in given))}
        return None

    def assessor_reviews(self, r: dict) -> list[dict]:
        """F19: every review that is not the student's own counts as an assessment."""
        return [v for v in r["reviews"] if not v["self"]]

    def student_reviews(self, r: dict) -> list[dict]:
        return [v for v in r["reviews"] if v["self"]]

    def check(self) -> dict | None:
        """F12: the assessment programme of the student's semester, computed like the dashboard."""
        row = self.student["semester_row"]
        if not row or not self.skill_set.program:   # spec 076, F8: only the toetsprogramma of Open-ICT
            return None
        result = progress.semester_check(self.row["progress"].cells, row["min_level"], row["kpm_level"])
        return dict(result, min_level=row["min_level"], kpm_level=row["kpm_level"]) if result else None

    def summary(self) -> str:
        every = [f for ev in self.evidence.values() for f in ev["files"]]
        fetched = sum(1 for f in every if f.get("size") is not None)
        size = sum(f.get("size") or 0 for f in every)
        parts = [f"{fetched} van {len(every)} bestanden" + (f", {size_text(size)}" if size else ""),
                 f"{len(self.evidence)} bewijsstuk{'ken' if len(self.evidence) != 1 else ''}",
                 f"{len(self.evaluations)} evaluatie{'s' if len(self.evaluations) != 1 else ''}",
                 f"{len(self.assessments)} zelfassessment{'s' if len(self.assessments) != 1 else ''}"]
        return " · ".join(parts)

    def missing_files(self) -> list[dict]:
        return [f for ev in self.evidence.values() for f in ev["files"] if f.get("missing")]

    # Pages ------------------------------------------------------------------------------------------

    def pages(self):
        """(path in the zip, HTML) for every page (F9-F22, F28)."""
        env = environment()
        common = {"m": self, "s": self.student, "version": VERSION, "made": self.s["made_at"],
                  "made_by": self.s["made_by"], "period": self.period_text(), "nl": nl, "size_text": size_text,
                  "skill_names": self.names, "category": self.categories, "skills": self.codes, "status_text": STATUS_TEXT,
                  "level_class": LEVEL_CLASS}
        yield "index.html", env.get_template("index.html").render(common, **self._page(""), **self._index())
        loose = {"key": "", "code": None, "name": NOT_LINKED, "label": NOT_LINKED, "skill": False, "entries": [],
                 "evidence": self.loose, "path": self.loose_path, "number": 0}
        for goal in [loose] + self.goal_list:
            yield goal["path"], env.get_template("goal.html").render(
                common, **self._page("../", "Doelen"), goal=goal, cell=self.row["progress"].cells.get(goal["key"]),
                assessment=self.goal_assessment(goal) if goal["key"] else None)
        for r in self.evaluations:
            yield r["path"], env.get_template("evaluation.html").render(common, **self._page("../", "Evaluaties"), r=r)
        for r in self.assessments:
            yield r["path"], env.get_template("assessment.html").render(common, **self._page("../", "Assessment"), r=r,
                                                                        check=self.check())
        for ev in self.evidence.values():
            yield ev["path"], env.get_template("evidence.html").render(common, **self._page("../", "Bewijsstukken"), ev=ev)
        if self.notes:   # spec 058, F15
            yield NOTES_PAGE, env.get_template("notes.html").render(
                common, **self._page(""), notes=self.notes,
                markdown=lambda text: markdown_text.to_html(text, line_breaks=True, heading="h4"))

    def _page(self, root: str, section: str = "") -> dict:
        """What every page needs: the way back, links relative to the page, and texts from Portflow
        made safe with every '@bewijsstuk' as a link (F17)."""
        def href(path: str) -> str:
            return root + quote(path)

        def mention(evidence_id: int, label: str) -> str | None:
            ev = self.evidence.get(evidence_id)
            return href(ev["path"]) if ev else None

        def rich(text: str | None) -> Markup:
            return Markup(evidence_data.safe_html(text or "", mention))

        def mentions(text: str | None) -> list[dict]:
            return [self.evidence[i] for i in sorted(mentioned_ids(text)) if i in self.evidence]

        return {"root": root, "section": section, "href": href, "rich": rich, "mentions": mentions,
                "plain": evidence_data.plain_text, "has_text": lambda t: bool(re.sub(r"<[^>]+>|&nbsp;|\s", "", t or ""))}

    def period_text(self) -> str:
        return f"{timeline.long_date(self.start)} – {timeline.long_date(self.end)} ({self.s['period']['source']})"

    def _index(self) -> dict:
        """F9-F12 and F11: the parts of the student page, written out."""
        conn, sid, today = self.conn, self.student["id"], self.s["today"]
        weeks = timeline.student_weeks(self.row, self.start, self.end)
        requests_open = timeline.student_open_requests(conn, self.row, today)
        assessed = timeline.student_assessed_requests(conn, sid, self.start, self.end)
        in_period = [ev for ev in self.evidence.values() if ev["created"] and self.start <= ev["created"] <= self.end]
        asked = feedback._requests(conn, sid, self.start, self.end)
        return {"notes_page": NOTES_PAGE if self.notes else None, "row": self.row, "weeks": [w for w in weeks if w["blocks"]], "requests_open": requests_open,
                "assessed": assessed, "evidence_in_period": in_period, "feedback_stats": feedback.summary(conn, sid, self.start, self.end),
                "asked": asked, "check": self.check(), "missing": self.missing_files(),
                "request_path": {r["id"]: r["path"] for r in self.requests.values()}}

    # gegevens.json (F27) ------------------------------------------------------------------------------

    def data(self) -> dict:
        def entry(e):
            return {k: e[k] for k in ("goal", "kind", "level", "date", "assessor", "role", "review_request_id",
                                      "review_request_title", "review_request_status", "text", "counts", "reason")}
        result = {
            "student": {k: v for k, v in self.student.items() if k not in ("semester_row",)},
            "periode": {"van": self.start.isoformat(), "tot_en_met": self.end.isoformat(), "bron": self.s["period"]["source"]},
            "gemaakt": self.s["made_at"].isoformat(timespec="seconds"), "door": self.s["made_by"],
            "dashboard_versie": VERSION,
            "doelen": [{"sleutel": g["key"], "code": g["code"], "naam": g["name"], "vaardigheid": g["skill"],
                        "pagina": g["path"]} for g in self.goal_list],
            "verzoeken": [{"id": r["id"], "portfolio_id": r["portfolio_id"], "titel": r["title"], "toelichting": r["note"],
                           "ingediend": r["created"], "status": r["status"], "zelfassessment": r["full"],
                           "nog_bij": r["open_reviewers"], "doelen": r["goals"], "pagina": r["path"],
                           "reviews": r["reviews"]} for r in sorted(self.requests.values(), key=lambda r: r["id"])],
            "evaluaties": [entry(e) for e in self.entries],
            "bewijsstukken": [{"id": ev["id"], "portfolio_id": ev["portfolio_id"], "naam": ev["name"], "soort": ev["raw_kind"],
                               "toegevoegd": ev["created"], "laatste_versie": ev["updated"], "versies": ev["versions"],
                               "collecties": ev["collections"], "doelen": ev["goals"], "beschrijving": ev["description"],
                               "tekst": ev["text"], "link": ev["url"], "pagina": ev["path"],
                               "genoemd_in": [r["id"] for r in ev["mentioned_in"]],
                               "bestanden": [{"pad": f["path"], "oorspronkelijke_naam": f["original"], "type": f["mime"],
                                              "grootte": f["size"], "sha256": f["sha256"], "ontbreekt": f["missing"]}
                                             for f in ev["files"]],
                               "gesprekken": [{k: v for k, v in t.items() if k != "day"} for t in ev["threads"]]}
                              for ev in self.evidence.values()],
        }
        if self.notes:   # spec 058, F15
            def notes_of(part):
                return [{"tekst": n["text"], "gemaakt": n["created_at"], "aangepast": n["updated_at"]} for n in part["notes"]]
            result["notities"] = {"student": notes_of(self.notes), "pagina": NOTES_PAGE}
            if self.notes["project"]:
                result["notities"]["project"] = {"naam": self.notes["project"]["label"],
                                                 "notities": notes_of(self.notes["project"])}
        return scrub(result)


SECRET_KEYS = {"download_url", "preview_url", "object_url", "signed_id", "token", "authorization"}


def scrub(value):
    """F27: no signed links or tokens in gegevens.json, whatever Portflow sends."""
    if isinstance(value, dict):
        return {k: scrub(v) for k, v in value.items() if str(k).casefold() not in SECRET_KEYS}
    if isinstance(value, (list, tuple)):
        return [scrub(v) for v in value]
    if isinstance(value, str) and ("X-Amz-" in value or value.lower().startswith("bearer ")):
        return ""
    if isinstance(value, (date, datetime)):
        return value.isoformat()
    return value


_ENV: Environment | None = None


def environment() -> Environment:
    global _ENV
    if _ENV is None:
        _ENV = Environment(loader=FileSystemLoader(str(TEMPLATES)), autoescape=True, trim_blocks=True,
                           lstrip_blocks=True)
    return _ENV
