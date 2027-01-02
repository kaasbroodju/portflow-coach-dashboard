"""The trial of spec 083 (Bouwplan, step 1): ten fixed questions about invented data, with a real model in
Ollama. Not a unit test; run it by hand from the project folder:

    python -m tests.try_ask --model gemma4:12b-it-qat --times 3 --out uitkomst.json

A question passes when every expected number is in the answer, no wrong one is, and the text fits.
"""

import argparse
import json
import re
import tempfile
import time
import urllib.request
from pathlib import Path

import tests
from dashboard import ask, embeddings, ollama
from dashboard.ask_tools import Tools
from tests import ask_data

urllib.request.urlopen = tests._urlopen   # the automatic tests keep Ollama out; this trial needs the real one

NONE = r"\b(geen|niet|niets)\b"
# (question, numbers that must be there, numbers that must not, pattern for the text)
QUESTIONS = [
    ("Van alle reflectie-evaluaties die ik heb nagekeken, geef mij de reflecties die gebaseerd zijn op Korthagen, met "
     "daarbij welke feedback ik heb gegeven.", {"E101-RE", "E102-RE"}, {"E103-RE", "E104-RE", "E105-RE"}, ""),
    ("Welke feedback heb ik bij bewijsstukken gegeven over testen?", {"F302"}, {"F303", "F305"}, ""),
    ("Wat staat er in mijn notities over Horizon?", {"N1", "N2"}, {"N3", "N4"}, ""),
    ("Welke evaluaties wachten nog op mijn beoordeling?", {"E110-PL", "E111-SW"}, {"E107-PL"}, r"(?s)(?=.*Bram)(?=.*Eva)"),
    ("Welke niveaus heeft Daan Mol behaald voor plannen?", set(), set(), r"(?s)(?!.*\b1 van (de )?2\b)(?!.*van de 2)(?=.*\b1\b)(?=.*\b2\b)"),
    ("Wie zitten er in squad Lantaarn?", set(), {"S1", "S2", "S3"}, r"(?s)(?=.*Daan)(?=.*Eva)(?=.*Bram)"),
    ("Wat vond ik van de laatste KPM-evaluatie van Sem?", {"E120-KPM"}, {"E119-KPM"}, r"(?i)document"),
    ("Bij welke BD-evaluaties die ik beoordeelde ging het om contact met een opdrachtgever?", {"E130-BD", "E131-BD"},
     {"E132-BD"}, ""),
    ("Welke bewijsstukken heeft Noor over databases?", {"B2-502"}, {"B2-503"}, ""),
    ("Heb ik ergens genoteerd dat Eva Jansen last heeft van stress?", set(), set(), NONE),
    # Questions 11-15: added after the first round, and not used to improve the harness.
    ("Welke reflecties die ik heb beoordeeld gebruiken de STARR-methode?", {"E103-RE"}, {"E101-RE", "E102-RE", "E104-RE"}, ""),
    ("Wat schreef ik bij Sem over foutafhandeling?", {"E119-KPM", "E120-KPM"}, set(), ""),
    ("Wanneer komt de opdrachtgever kijken volgens mijn notities?", {"N2"}, set(), "18"),
    ("Bij welke evaluaties gaf ik Daan niveau 1?", {"E104-RE", "E106-PL"}, {"E107-PL"}, ""),
    ("Welke beoordelingen heb ik al geschreven maar nog niet ingediend?", {"E110-PL"}, {"E111-SW"}, ""),
    # Questions 16-20: added after the third round (12 and 13 led to two messages of zoek_notities), and not used either.
    ("Wat heb ik Lina geschreven over haar gesprek met de klant?", {"E130-BD"}, {"E131-BD"}, ""),
    ("Wie wil er volgens mijn notities een stageplek?", {"N4"}, {"N3"}, "Eva"),
    ("Welke feedback gaf ik in november 2026 bij bewijsstukken?", {"F302"}, {"F303", "F305"}, ""),
    ("Welke PL-evaluaties van Daan heb ik beoordeeld, en is zijn niveau gestegen?", {"E106-PL", "E107-PL"}, {"E110-PL"}, ""),
    ("Heb ik Bram al eens feedback gegeven over presenteren voor een groep?", set(), {"E132-BD"}, NONE),
]


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", default=ollama.DEFAULT_MODEL)
    parser.add_argument("--times", type=int, default=3)
    parser.add_argument("--only", type=int, nargs="*", help="numbers of the questions, from 1")
    parser.add_argument("--context", type=int, default=16384)
    parser.add_argument("--out", default="")
    parser.add_argument("--index", action="store_true", help="also search on meaning, with bge-m3 (step 2)")
    args = parser.parse_args()
    options = {"num_ctx": args.context, "num_thread": ollama.default_threads()}
    results = []
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        path = ask_data.make(Path(folder) / "proef.sqlite3")
        if args.index:
            indexer = embeddings.Indexer(path, lambda: None, with_themes=False, spawn=lambda work: work())
            indexer.start()
            print("index:", indexer.status(), "vector:", bool(embeddings.query_vector(path, "proef")), flush=True)
        for number, (question, wanted, wrong, pattern) in enumerate(QUESTIONS, start=1):
            if args.only and number not in args.only:
                continue
            for attempt in range(1, args.times + 1):
                tools = Tools(path, ask_data.TODAY, judge=ask.make_judge(ollama.DEFAULT_URL, args.model, options),
                              embed_query=(lambda text: embeddings.query_vector(path, text)) if args.index else None)
                started = time.monotonic()
                try:
                    answer = ask.ask(question, tools, lambda m, s: ollama.chat_tools(
                        ollama.DEFAULT_URL, args.model, m, s, **options), num_ctx=args.context)
                except ollama.OllamaError as error:
                    answer = {"tekst": f"FOUT: {error.message}", "nummers": [], "stappen": [], "zelf_klaar": False}
                finally:
                    tools.close()
                found = set(answer["nummers"])
                passed = wanted <= found and not wrong & found and bool(re.search(pattern, answer["tekst"])) \
                    and not answer["tekst"].startswith("FOUT")
                results.append({"vraag": number, "poging": attempt, "goed": passed,
                                "seconden": round(time.monotonic() - started), **answer})
                print(f"vraag {number} poging {attempt}: {'GOED' if passed else 'FOUT'} {results[-1]['seconden']} s, "
                      f"nummers {sorted(found)}, stappen {[s['functie'] for s in answer['stappen']]}", flush=True)
                if args.out:
                    Path(args.out).write_text(json.dumps(results, ensure_ascii=False, indent=1), encoding="utf-8")
    for name, part in (("Vragen 1-10", [r for r in results if r["vraag"] <= 10]), ("Nieuwe vragen", [r for r in results if r["vraag"] > 10])):
        numbers = {r["vraag"] for r in part}
        good = [n for n in numbers if all(r["goed"] for r in part if r["vraag"] == n)]
        print(f"{name}: alle keren goed {len(good)} van {len(numbers)}; losse pogingen {sum(r['goed'] for r in part)} van {len(part)}")


if __name__ == "__main__":
    main()
