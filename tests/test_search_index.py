"""Tests for searching on words and meaning, with context (spec 083, F12, F13). Invented data
(ask_data.py); the fake embedding model turns words into a vector and counts what it gets."""

import sqlite3
import tempfile
import unittest
from pathlib import Path

from dashboard import ask_tools, db, embeddings, reset, search_index
from tests import ask_data
from tests.test_embeddings import vector


class SearchCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = ask_data.make(Path(folder.name) / "test.sqlite3")
        self.conn = db.connect(self.path)
        self.addCleanup(self.conn.close)
        self.sent: list[str] = []
        self.models = {"bge-m3"}

    def embed(self, url, model, texts, num_thread=None):
        self.sent += texts
        return [vector(t) for t in texts]

    def round(self, token=None, only=None, detail=None):
        """One round; returns what was embedded in it."""
        self.sent.clear()
        indexer = embeddings.Indexer(self.path, lambda: token, embed=self.embed, chat=lambda *a, **k: {"naam": "Thema"},
                                     has_model=lambda url, model: model in self.models, detail=detail,
                                     fetch=lambda *a, **k: None, spawn=lambda target: target())
        indexer.start(only=only)
        self.error = indexer.status()["error"]
        return list(self.sent)

    def chunk(self, item, source=None):
        return self.conn.execute("SELECT * FROM emb_chunks WHERE item = ? AND source = COALESCE(?, source) ORDER BY own DESC, part",
                                 (item, source)).fetchone()

    def ranking(self, query, *sources, meaning=True):
        return search_index.ranking(self.conn, query, embeddings.pack(vector(query)) if meaning else None, "bge-m3", sources)


class ContextCase(SearchCase):
    def test_every_kind_of_text_has_its_context(self):
        self.round()
        self.assertEqual(self.error, "")
        evidence = self.chunk("B1-501")["context"]
        for part in ('Bewijsstuk "Retro sprint 3" (tekst)', "RE (Reflecteren)", 'Genoemd in "Reflectie sprint 3"',
                     'Feedback van coach: "Welk punt raakte jou het meest?'):
            self.assertIn(part, evidence)
        own = self.chunk("E101-RE", "self")["context"]
        self.assertIn('Zelfevaluatie bij "Reflectie sprint 3". Vaardigheid RE (Reflecteren). Bewijsstukken: "Retro sprint 3".', own)
        self.assertIn('Beoordeling: "Ga dieper in', own)
        self.assertIn("De student schreef:", self.chunk("E101-RE", "assessment")["context"])
        self.assertIn('Reactie van coach bij bewijsstuk "Testrapport API"', self.chunk("F302")["context"])
        self.assertIn('Antwoord op: "Zijn mijn tests zo voldoende?"', self.chunk("F302")["context"])

    def test_no_names_and_not_too_long(self):
        with self.conn:
            self.conn.execute("UPDATE evaluations SET text = ?, review_request_title = 'RE Lina Post' WHERE review_request_id = 101",
                              ("<p>Lina Post werkte samen met Noor Bakker. " + "Lang verhaal over de sprint. " * 100 + "</p>",))
        self.round()
        for r in self.conn.execute("SELECT * FROM emb_chunks"):
            self.assertLessEqual(len(r["context"]), search_index.CONTEXT_CHARS + 60)   # replacing a name can lengthen it a little
            for name in ("Lina Post", "Noor Bakker", ask_data.ME, ask_data.COLLEAGUE):
                self.assertNotIn(name, r["context"] + r["text"])

    def test_all_assessors_are_found_but_only_own_ones_count_for_themes(self):
        self.round()
        self.assertEqual(self.chunk("E105-RE", "assessment")["own"], 0)      # assessed by a colleague
        self.assertIsNone(self.chunk("E105-RE", "assessment")["vector"])
        self.assertIsNotNone(self.chunk("E105-RE", "assessment")["search_vector"])
        mine = self.chunk("E101-RE", "assessment")
        self.assertEqual(mine["own"], 1)
        self.assertNotEqual(mine["vector"], mine["search_vector"])           # without and with the context

    def test_two_assessors_of_one_request_stay_apart(self):
        with self.conn:
            self.conn.execute("INSERT INTO evaluations (student_id, skill, kind, level, date, assessor, review_request_id, text) "
                              "VALUES (1, 'RE', 'assessed', '2', '2026-11-03', ?, 101, '<p>Van een collega</p>')", (ask_data.COLLEAGUE,))
        self.round()
        rows = self.conn.execute("SELECT own, text FROM emb_chunks WHERE item = 'E101-RE' AND source = 'assessment' ORDER BY own").fetchall()
        self.assertEqual([(r["own"], r["text"]) for r in rows], [(0, "Van een collega"), (1, "Ga dieper in op wat dit over jou zegt.")])


class UpdateCase(SearchCase):
    def test_nothing_changed_nothing_embedded(self):
        self.assertTrue(self.round())
        self.assertEqual(self.round(), [])

    def test_new_feedback_changes_only_what_belongs_to_it(self):   # F12, acceptatie
        self.round()
        before = {r["id"]: bytes(r["search_vector"]) for r in self.conn.execute("SELECT id, search_vector FROM emb_chunks")}
        with self.conn:
            self.conn.execute("INSERT INTO evidence_comments (comment_id, student_id, evidence_id, created_at, author_name, author_role, text) "
                              "VALUES (399, 2, 502, '2026-12-01', ?, 'coach', 'Normaliseer je tabellen nog verder.')", (ask_data.ME,))
        sent = self.round()
        self.assertEqual(len(sent), 2, sent)          # the reply, and the evidence it is about
        changed = {r["item"] for r in self.conn.execute("SELECT * FROM emb_chunks") if before.get(r["id"]) != bytes(r["search_vector"])}
        self.assertEqual(changed, {"F399", "B2-502"})

    def test_an_assessment_keeps_the_plain_vector_of_the_self_evaluation(self):
        self.round()
        plain = self.chunk("E110-PL", "self")["vector"]
        with self.conn:
            self.conn.execute("INSERT INTO evaluations (student_id, skill, kind, level, date, assessor, review_request_id, "
                              "review_request_title, text) VALUES (6, 'PL', 'assessed', '2', '2026-12-13', ?, 110, 'PL Bram', "
                              "'<p>Helder bord.</p>')", (ask_data.ME,))
        sent = self.round()
        self.assertEqual(self.chunk("E110-PL", "self")["vector"], plain)
        self.assertNotIn(self.chunk("E110-PL", "self")["text"], sent)        # only again with its new context

    def test_another_model_embeds_again_without_portflow(self):
        self.round(token="t", detail=lambda *a: ({"text": "Inhoud van het stuk", "description": "", "files": [], "portfolio_id": 1}, None))
        self.assertIn("Inhoud van het stuk", self.chunk("B1-501")["text"])
        with self.conn:
            self.conn.execute("INSERT INTO settings (key, value) VALUES (?, 'ander')", (embeddings.S_MODEL,))
        self.models = {"ander"}
        self.round()                                                          # no token: the text was kept
        self.assertEqual(self.error, "")
        self.assertEqual({r[0] for r in self.conn.execute("SELECT DISTINCT model FROM emb_chunks")}, {"ander"})
        self.assertIn("Inhoud van het stuk", self.chunk("B1-501")["text"])
        self.assertIsNotNone(self.conn.execute("SELECT vector FROM emb_evidence WHERE evidence_id = 501").fetchone()[0])

    def test_only_one_request_embeds_only_its_texts(self):
        self.round(only=[110])
        done = {r[0] for r in self.conn.execute("SELECT item FROM emb_chunks WHERE search_vector IS NOT NULL")}
        self.assertEqual(done, {"E110-PL"})

    def test_what_is_gone_disappears(self):
        self.round()
        with self.conn:
            self.conn.execute("DELETE FROM evidence_comments WHERE comment_id = 303")
            self.conn.execute("DELETE FROM students WHERE id = 2")
        self.assertNotIn("E102-RE", self.ranking("essentiële aspecten", meaning=False))   # also from the word index, at once
        self.round()
        self.assertIsNone(self.chunk("F303"))


class RankingCase(SearchCase):
    def test_vague_evidence_is_found_by_its_feedback(self):   # F12, acceptatie
        with self.conn:
            self.conn.execute("INSERT INTO evidence_items (student_id, evidence_id, name, kind, skills) "
                              "VALUES (2, 510, 'Dit heb ik daarna aangepast en opnieuw getest', 'free_text', 'KPM')")
            self.conn.execute("INSERT INTO evidence_comments (comment_id, student_id, evidence_id, created_at, author_name, author_role, text) "
                              "VALUES (398, 2, 510, '2026-12-01', ?, 'coach', 'Het normaliseren van je tabellen kan beter.')", (ask_data.ME,))
        self.round()
        self.assertEqual(self.ranking("normaliseren van tabellen", "evidence")[0], "B2-510")
        self.assertEqual(self.ranking("normaliseren van tabellen", "evidence", meaning=False)[0], "B2-510")

    def test_exact_term(self):   # F13
        self.round()
        self.assertEqual(self.ranking("STARR", "self")[0], "E103-RE")

    def test_everything_is_in_the_order(self):   # F13: an order, not a filter
        self.round()
        self.assertEqual(set(self.ranking("Korthagen", "self")), {f"E{e[1]}-{e[3]}" for e in ask_data.EVALUATIONS})

    def test_words_work_without_a_model(self):   # F13
        self.models = set()
        self.assertEqual(self.round(), [])
        self.assertIn("staat niet in Ollama", self.error)
        self.assertEqual(set(self.ranking("Korthagen", "self", meaning=False)), {"E101-RE", "E105-RE"})
        self.assertIsNone(embeddings.query_vector(self.path, "Korthagen", embed=self.embed))

    def test_strange_input(self):
        self.round()
        for query in ("", '"', "* OR (", "NEAR(", "a"):
            self.ranking(query, meaning=False)


class ToolsCase(SearchCase):
    def tools(self, **kwargs):
        tools = ask_tools.Tools(self.path, ask_data.TODAY, **kwargs)
        self.addCleanup(tools.close)
        return tools

    def query(self, text):
        return embeddings.query_vector(self.path, text, embed=self.embed)

    def test_the_word_index_can_be_read_but_not_the_settings(self):   # F9
        self.round()
        tools = self.tools()
        self.assertTrue(search_index.ranking(tools.conn, "Korthagen"))
        for sql in ("SELECT * FROM settings", "PRAGMA query_only = 0", "PRAGMA table_info(settings)", "DELETE FROM emb_chunks",
                    "INSERT INTO emb_words (emb_words) VALUES ('rebuild')"):
            with self.assertRaises(sqlite3.DatabaseError, msg=sql):
                tools.conn.execute(sql)

    def test_best_candidates_are_read_first_and_none_is_skipped(self):   # F13, acceptatie
        self.round()
        read = []

        def judge(criterion, text):
            read.append(text)
            return {"uitkomst": "nee"}
        result = self.tools(judge=judge, embed_query=self.query).call("beoordeel_teksten", {"criterium": "STARR-methode", "vaardigheid": "RE"})
        self.assertIn("STARR", read[0])
        self.assertEqual((result["gelezen"], result["totaal"]), (5, 5))

    def test_related_results_are_marked(self):
        self.round()
        result = self.tools(embed_query=self.query).call("zoek_feedback", {"zoekwoorden": "foute invoer van de gebruiker testen"})
        self.assertEqual(result["totaal"], 0)
        self.assertEqual(result["verwant"][0]["nummer"], "F302")
        self.assertIn("niet letterlijk", result["let_op"])

    def test_related_results_respect_the_filters(self):
        self.round()
        result = self.tools(embed_query=self.query).call("zoek_feedback", {"zoekwoorden": "snelheid", "schrijver": "ik"})
        self.assertNotIn("F303", [r["nummer"] for r in result["verwant"]])    # written by a colleague

    def test_without_vectors_nothing_changes(self):
        self.assertNotIn("verwant", self.tools(embed_query=self.query).call("zoek_feedback", {"zoekwoorden": "bestaat niet"}))


class DatabaseCase(SearchCase):
    def test_chunks_of_the_earlier_branch_are_kept(self):
        self.conn.executescript("""
            DROP TABLE emb_words; DROP TABLE emb_chunks;
            CREATE TABLE emb_chunks (id INTEGER PRIMARY KEY, student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                source TEXT NOT NULL, evidence_id INTEGER, review_request_id INTEGER, skill TEXT, part INTEGER NOT NULL DEFAULT 0,
                text TEXT NOT NULL, vector BLOB NOT NULL, model TEXT NOT NULL);
            CREATE INDEX idx_emb_chunks_evidence ON emb_chunks (evidence_id);
            CREATE INDEX idx_emb_chunks_request ON emb_chunks (review_request_id, skill);""")
        plain = embeddings.pack(vector("Retro"))
        with self.conn:
            self.conn.execute("INSERT INTO emb_chunks (student_id, source, evidence_id, text, vector, model) "
                              "VALUES (1, 'evidence', 501, 'Retro met inhoud', ?, 'bge-m3')", (plain,))
            self.conn.execute("INSERT INTO emb_evidence (evidence_id, student_id, version, vector, model) VALUES (501, 1, '', ?, 'bge-m3')", (plain,))
        for _ in range(2):
            db.init_db(self.path)
        self.assertEqual(self.ranking("inhoud", meaning=False), ["B1-501"])
        self.round()
        row = self.chunk("B1-501")
        self.assertEqual((row["text"], row["vector"], row["own"]), ("Retro met inhoud", plain, 1))
        self.assertIn("Bewijsstuk", row["context"])
        self.assertIsNotNone(row["search_vector"])

    def test_reset_empties_the_word_index_and_leaves_it_working(self):
        self.round()
        reset._empty_database(self.path)
        self.assertEqual(self.ranking("Korthagen", meaning=False), [])
        self.assertNotIn(b"korthagen", Path(self.path).read_bytes().lower())
        with self.conn:
            self.conn.execute("INSERT INTO students (id, name) VALUES (1, 'Lina Post')")
            self.conn.execute("INSERT INTO emb_chunks (student_id, source, text, item) VALUES (1, 'self', 'Korthagen', 'E1-RE')")
        self.assertEqual(self.ranking("Korthagen", meaning=False), ["E1-RE"])
        self.conn.execute("INSERT INTO emb_words (emb_words) VALUES ('integrity-check')")


if __name__ == "__main__":
    unittest.main()
