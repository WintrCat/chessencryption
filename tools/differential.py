"""Cross-check a compiled CLI against the frozen Python implementation."""
import argparse
import random
import subprocess
import tempfile
from pathlib import Path
from oracle import FIX, compare, decoded, encoded

parser = argparse.ArgumentParser()
parser.add_argument("binary")
parser.add_argument("--random", type=int, default=0, help="additional seeded cases")
args = parser.parse_args()


def run(command, data, *flags):
    return subprocess.run([args.binary, command, *flags, "-", "-"], input=data,
                          stdout=subprocess.PIPE, check=True).stdout


def check(path):
    data = path.read_bytes()
    rust = run("encode", data)
    python = encoded(path)
    compare(rust.decode(), python)
    if (decoded(rust.decode()) != data or run("decode", python.encode()) != data
            or run("decode", rust) != data):
        raise ValueError(f"Mismatch: {path}")


for pgn in sorted(FIX.glob("*.pgn")):
    check(pgn.with_suffix(""))
for pgn in sorted((FIX / "pgn").glob("*.pgn")):
    if pgn.stem in ("illegal-move", "truncated"):
        continue
    if run("decode", pgn.read_bytes(), "--strict-v0") != decoded(pgn.read_text()):
        raise ValueError(f"Strict mismatch: {pgn}")
rng = random.Random(1517)
with tempfile.TemporaryDirectory() as tmp:
    for size in [0, 1, 2, 3, 4, 7, 8, 9, 16, 255, 256]:
        for payload in [bytes(size), b"\xff" * size, rng.randbytes(size)]:
            path = Path(tmp) / str(size)
            path.write_bytes(payload)
            check(path)
    for i in range(args.random):
        path = Path(tmp) / str(i)
        path.write_bytes(rng.randbytes(rng.randint(1, 24)))
        check(path)
        if (i + 1) % 500 == 0:
            print(i + 1, "random payloads checked", flush=True)
print("C1-C4 OK")
