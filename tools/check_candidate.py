"""Exercise a packaged binary against the golden corpus without python-chess."""
import argparse
import hashlib
import json
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

FIX = Path(__file__).resolve().parents[1] / "tests/fixtures"


def run(binary, *args, expected=0):
    result = subprocess.run([binary, *args], capture_output=True, timeout=60)
    if result.returncode != expected:
        raise RuntimeError(f"{args}: exit {result.returncode}, expected {expected}, "
                           f"stderr={result.stderr!r}")
    return result.stdout


def first_byte(binary, action, source, expected):
    samples = []
    for _ in range(10):
        start = time.perf_counter_ns()
        with subprocess.Popen([binary, action, "-q", source, "-"],
                              stdout=subprocess.PIPE) as proc:
            first = proc.stdout.read(1)
            samples.append((time.perf_counter_ns() - start) / 1e6)
            data = first + proc.stdout.read()
        if proc.returncode or data != expected:
            raise RuntimeError(f"{action} stream failed")
    print(f"{action} first byte (ms): median={statistics.median(samples):.2f}, "
          f"max={max(samples):.2f}")


def check(binary, work):
    print(run(binary, "--version").decode().strip())
    files = json.loads((FIX / "manifest.json").read_bytes())["files"]
    payloads = [FIX / name for name in files if not name.endswith(".pgn")]
    for source in payloads:
        payload = source.read_bytes()
        if hashlib.sha256(payload).hexdigest() != files[source.name]["sha256"]:
            raise ValueError(f"Bad fixture: {source}")
        golden = FIX / (source.name + ".pgn")
        if run(binary, "decode", golden, "-") != payload:
            raise ValueError(f"Golden decode failed: {golden}")
        pgn = work / (source.name + ".pgn")
        out = work / source.name
        run(binary, "encode", source, pgn)
        run(binary, "decode", pgn, out)
        if out.read_bytes() != payload:
            raise ValueError(f"Round trip failed: {source}")

    out = work / "krabs.png"
    pgn = work / "krabs.png.pgn"
    original = out.read_bytes()
    run(binary, "decode", pgn, out, expected=1)
    for name, code in [("truncated", 3), ("illegal-move", 4)]:
        run(binary, "decode", "--force", FIX / f"pgn/{name}.pgn", out, expected=code)
        if out.read_bytes() != original:
            raise ValueError("Failed decode replaced an existing file")
    run(binary, "decode", "--force", pgn, out)
    if out.read_bytes() != original:
        raise ValueError("Replacement failed")
    print(f"{len(payloads)} golden files and overwrite checks passed")
    first_byte(binary, "encode", out, pgn.read_bytes())
    first_byte(binary, "decode", pgn, original)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    with tempfile.TemporaryDirectory() as tmp:
        check(parser.parse_args().binary.resolve(), Path(tmp))
