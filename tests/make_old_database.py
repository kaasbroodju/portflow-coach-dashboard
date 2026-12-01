"""Save the database of a released version as test data for tests/test_database_upgrade.py.

Usage, in the project folder (with the .venv active):

    python tests/make_old_database.py v0.18.0          # the code of the tag v0.18.0
    python tests/make_old_database.py v0.19.0 HEAD     # while releasing, before the tag exists (docs/releases.md)

Takes the code of that release from git (`git archive`, the last commit: changes that are not
committed are not included), lets it make a new database with the
Open-ICT guilds (in the colours of that time) and the demo set (invented names), and writes it
as SQL to tests/old_databases/<version>.sql. No token, no real student data.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "tests" / "old_databases"

# Runs with the code of the old release: whatever that version had for guilds and demo data.
MAKE = """
import sys
sys.path.insert(0, sys.argv[1])
from dashboard import db, demo, guilds
path = sys.argv[2]
db.init_db(path)
conn = db.connect(path)
try:
    if hasattr(guilds, "add_preset"):
        guilds.add_preset(conn)
    demo.load_demo_data(conn)
finally:
    conn.close()
"""


def main(version: str, ref: str) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        code = Path(tmp) / "code"
        code.mkdir()
        archive = subprocess.run(["git", "archive", ref], cwd=ROOT, check=True, capture_output=True).stdout
        subprocess.run(["tar", "-x", "-C", str(code)], input=archive, check=True)
        database = Path(tmp) / "dashboard.sqlite3"
        subprocess.run([sys.executable, "-I", "-c", MAKE, str(code), str(database)], check=True)
        import sqlite3
        conn = sqlite3.connect(database)
        try:
            if conn.execute("SELECT 1 FROM settings WHERE key LIKE '%token%'").fetchone():
                sys.exit("Er staat een token in de database; niet opgeslagen.")
            dump = "\n".join(conn.iterdump()) + "\n"
        finally:
            conn.close()
    OUT.mkdir(exist_ok=True)
    target = OUT / f"{version}.sql"
    target.write_text(dump, encoding="utf-8")
    print(f"Opgeslagen: {target.relative_to(ROOT)}")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit("Gebruik: python tests/make_old_database.py v0.18.0 [git-ref]")
    main(sys.argv[1], sys.argv[2] if len(sys.argv) == 3 else sys.argv[1])
