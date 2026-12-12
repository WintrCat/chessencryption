"""Measure standalone payload throughput and verify recovered bytes on Linux."""
import argparse
import hashlib
import random
import resource
import subprocess
import tempfile
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("binary")
parser.add_argument("--mib", type=int, default=1)
args = parser.parse_args()


def measure(command, src, dst):
    start = time.perf_counter()
    subprocess.run([args.binary, command, "-q", src, dst], check=True)
    elapsed = time.perf_counter() - start
    rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    print(command, round(args.mib * 1024 / elapsed, 2), "KiB/s",
          rss, "KiB cumulative child peak RSS", flush=True)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").digest()


with tempfile.TemporaryDirectory() as tmp:
    source, games, recovered = (Path(tmp) / s for s in ("input", "games", "output"))
    rng = random.Random(1517)
    with source.open("wb") as stream:
        for _ in range(args.mib):
            stream.write(rng.randbytes(1 << 20))
    measure("encode", source, games)
    measure("decode", games, recovered)
    if digest(source) != digest(recovered):
        raise ValueError("SHA-256 mismatch")
    print("SHA-256 OK")
