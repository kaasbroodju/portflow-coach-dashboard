"""Vectors and pieces of text, shared by the embeddings (embeddings.py) and searching (search_index.py).

Distances use sqlite-vec's vec_distance_cosine; when the extension is not installed or cannot be
loaded, a Python function with the same name takes over.
"""

import array
import logging
import math
import sqlite3

CHUNK_CHARS = 1600      # about 400 tokens
OVERLAP_CHARS = 200

log = logging.getLogger(__name__)


def pack(vector) -> bytes:
    """A float32 BLOB of the vector, normalized: the cosine similarity is then the dot product."""
    norm = math.sqrt(sum(x * x for x in vector)) or 1.0
    return array.array("f", (x / norm for x in vector)).tobytes()


def unpack(blob: bytes) -> list[float]:
    values = array.array("f")
    values.frombytes(blob)
    return values.tolist()


def mean(vectors: list[list[float]]) -> list[float] | None:
    vectors = [v for v in vectors if v]
    if not vectors:
        return None
    return [sum(column) / len(vectors) for column in zip(*vectors)]


def _py_distance(a: bytes | None, b: bytes | None) -> float | None:
    if a is None or b is None:
        return None
    x, y = unpack(a), unpack(b)
    if len(x) != len(y):
        return None
    return 1.0 - sum(p * q for p, q in zip(x, y))


def use_vectors(conn: sqlite3.Connection) -> None:
    """Make vec_distance_cosine available on this connection: sqlite-vec, or the Python fallback."""
    probe = pack([1.0])
    try:
        conn.execute("SELECT vec_distance_cosine(?, ?)", (probe, probe))
        return
    except sqlite3.OperationalError:
        pass
    try:
        import sqlite_vec
        conn.enable_load_extension(True)
        try:
            sqlite_vec.load(conn)
        finally:
            conn.enable_load_extension(False)
        return
    except Exception:   # no package, or this Python cannot load SQLite extensions
        log.info("sqlite-vec not available; using the Python distance function")
    conn.create_function("vec_distance_cosine", 2, _py_distance, deterministic=True)


# Text ------------------------------------------------------------------------------------------------

def chunks(text: str, size: int = CHUNK_CHARS, overlap: int = OVERLAP_CHARS) -> list[str]:
    """Pieces of about `size` characters, split at paragraphs where possible; a long paragraph is
    cut with some overlap."""
    text = (text or "").strip()
    if not text:
        return []
    result, current = [], ""
    for paragraph in [p.strip() for p in text.split("\n\n") if p.strip()]:
        while len(paragraph) > size:
            if current:
                result.append(current)
                current = ""
            result.append(paragraph[:size])
            paragraph = paragraph[size - overlap:]
        if current and len(current) + len(paragraph) + 2 > size:
            result.append(current)
            current = ""
        current = f"{current}\n\n{paragraph}" if current else paragraph
    if current:
        result.append(current)
    return result
