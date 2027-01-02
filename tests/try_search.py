"""Trial with a real embedding model (spec 083, Bouwplan step 2): does the context help to find vague
texts? Not an automatic test. Invented texts. `python -m tests.try_search [--model bge-m3]`

Per question the place of the right piece of evidence, among all evidence, in four orders."""

import argparse
import statistics
import tempfile
import time
import urllib.request
from pathlib import Path

import tests
from dashboard import db, embeddings, ollama, search_index, vectors

urllib.request.urlopen = tests._urlopen   # the automatic tests keep Ollama out; this trial needs the real one

# (vague text of the student, feedback of the coach, skill, question that should find it)
CASES = [
    ("Dit heb ik daarna aangepast en opnieuw getest.", "Je tabellen hebben nog dubbele gegevens, splits klant en adres.", "KPM",
     "feedback over databasenormalisatie"),
    ("Hieronder staat de nieuwe versie na het gesprek.", "De knoppen zijn slecht leesbaar voor mensen die kleurenblind zijn.", "KPM",
     "werk over toegankelijkheid van de interface"),
    ("Zo heb ik het uiteindelijk gedaan, zie de bijlage.", "Wat doe je als iemand een script in het invoerveld plakt?", "KO",
     "beveiliging tegen kwaadaardige invoer"),
    ("Het ging beter dan de vorige keer.", "Je keek de zaal in en liet stiltes vallen, dat werkte.", "BD", "presenteren voor publiek"),
    ("Ik heb het verwerkt en met het team besproken.", "Je vroeg iedereen om beurten naar zijn mening, ook de stille mensen.", "SW",
     "iedereen betrekken bij een overleg"),
    ("De planning staat nu in het bord.", "Je taken zijn te groot om in een dag af te maken, knip ze op.", "PL", "taken kleiner maken"),
    ("Zie het verslag, versie drie.", "Je bronnen zijn blogs; zoek ook wetenschappelijke artikelen.", "JKO",
     "kwaliteit van bronnen bij onderzoek"),
    ("Dit is wat we hebben opgeleverd.", "De klant wilde iets anders; vraag eerder door naar het probleem erachter.", "OC",
     "achterhalen wat de opdrachtgever echt nodig heeft"),
]


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", default=embeddings.DEFAULT_MODEL)
    model = parser.parse_args().model
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        path = str(Path(folder) / "try.sqlite3")
        db.init_db(path)
        conn = db.connect(path)
        with conn:
            conn.execute("INSERT INTO students (id, name) VALUES (1, 'Lina Post')")
            for n, (text, feedback, skill, _) in enumerate(CASES, start=1):
                conn.execute("INSERT INTO evidence_items (student_id, evidence_id, name, kind, skills) VALUES (1, ?, ?, 'free_text', ?)",
                             (n, f"Opdracht week {n}", skill))
                conn.execute("INSERT INTO evidence_comments (comment_id, student_id, evidence_id, author_name, author_role, text) "
                             "VALUES (?, 1, ?, 'Joost Hendriks', 'coach', ?)", (n, n, feedback))
                conn.execute("INSERT INTO emb_chunks (student_id, source, evidence_id, text, item, own) VALUES (1, 'evidence', ?, ?, ?, 1)",
                             (n, f"Opdracht week {n}\n\n{text}", f"B1-{n}"))
        search_index.sync(conn, None)
        rows = conn.execute("SELECT * FROM emb_chunks WHERE source = 'evidence' ORDER BY evidence_id").fetchall()
        started = time.monotonic()
        plain = ollama.embed(ollama.DEFAULT_URL, model, [r["text"] for r in rows])
        full = ollama.embed(ollama.DEFAULT_URL, model, [search_index.search_text(r) for r in rows])
        print(f"{len(rows) * 2} teksten omgezet in {time.monotonic() - started:.1f} s")
        questions = ollama.embed(ollama.DEFAULT_URL, model, [c[3] for c in CASES])
        places: dict[str, list[int]] = {"kale tekst": [], "met context": [], "alleen woorden": [], "samen (F13)": []}
        for n, (case, question) in enumerate(zip(CASES, questions), start=1):
            vector, right = vectors.pack(question), f"B1-{n}"

            def order(found, missing=len(CASES) + 1):
                return found.index(right) + 1 if right in found else missing
            for label, stored in (("kale tekst", plain), ("met context", full)):
                with conn:
                    conn.executemany("UPDATE emb_chunks SET search_vector = ?, model = ? WHERE id = ?",
                                     [(vectors.pack(v), model, r["id"]) for v, r in zip(stored, rows)])
                places[label].append(order([i for _, i, s in search_index._by_meaning(conn, vector, model) if s == "evidence"]))
            places["alleen woorden"].append(order(search_index.ranking(conn, case[3], sources=("evidence",))))
            places["samen (F13)"].append(order(search_index.ranking(conn, case[3], vector, model, ("evidence",))))
        for label, found in places.items():
            print(f"{label:15} op plek 1: {found.count(1)} van {len(found)}, gemiddelde plek {statistics.mean(found):.1f}  {found}")
        conn.close()


if __name__ == "__main__":
    try:
        main()
    except ollama.OllamaError as error:
        raise SystemExit(f"{error.message} ({error.detail})") from None
