"""Development oracle for Shachofen v0. Run with --help for commands."""
import argparse
import hashlib
import io
import json
import logging
import platform
import sys
import tempfile
from contextlib import redirect_stdout
from pathlib import Path

import chess

ROOT = Path(__file__).resolve().parents[1]
SAMPLES = ROOT / "legacy/test"
FIX = ROOT / "tests/fixtures"
MANIFEST = FIX / "manifest.json"
sys.path.insert(0, str(ROOT / "legacy"))
from encode import encode
from decode import decode
from util import get_pgn_games


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sequences(text):
    games = get_pgn_games(text)
    if not games or any(game.errors for game in games):
        raise ValueError("Missing or invalid PGN game")
    return [[move.uci() for move in game.mainline_moves()] for game in games]


def compare(left, right):
    a, b = sequences(left), sequences(right)
    if len(a) != len(b):
        raise ValueError(f"Game counts differ: {len(a)} vs {len(b)}")
    for number, (x, y) in enumerate(zip(a, b), 1):
        if x != y:
            raise ValueError(f"Different moves in game {number}")


def encoded(path):
    with redirect_stdout(io.StringIO()):
        return encode(str(path))


def decoded(text):
    with tempfile.TemporaryDirectory() as tmp, redirect_stdout(io.StringIO()):
        out = Path(tmp) / "decoded"
        decode(text, str(out))
        return out.read_bytes()


def roundtrip(path):
    text = encoded(path)
    if decoded(text) != path.read_bytes():
        raise ValueError(f"Round trip failed: {path}")
    return text


def records():
    result = {}
    for path in sorted(FIX.rglob("*")):
        if path == MANIFEST or not path.is_file():
            continue
        entry = {"sha256": digest(path.read_bytes())}
        result[path.relative_to(FIX).as_posix()] = entry
        if path.suffix == ".pgn":
            # Record even the permissive legacy decoder's partial output.
            logger = logging.getLogger("chess.pgn")
            previous = logger.disabled
            try:
                logger.disabled = path.name == "illegal-move.pgn"
                entry["decoded_sha256"] = digest(decoded(path.read_text("utf8")))
            finally:
                logger.disabled = previous
    return result


def generate():
    data = {
        "empty.bin": b"", "one-byte-00.bin": b"\x00",
        "one-byte-ff.bin": b"\xff", "one-byte-a5.bin": b"\xa5",
        "two-bytes-crossing.bin": b"\x00\xff", "three-bytes.bin": b"abc",
        "all-zero-64.bin": bytes(64), "all-ff-64.bin": b"\xff" * 64,
        "random-256.bin": hashlib.shake_256(b"shachofen-v0").digest(256),
        "krabs.png": (SAMPLES / "krabs.png").read_bytes(),
        "test.txt": (SAMPLES / "test.txt").read_bytes(),
    }
    for name, payload in data.items():
        path = FIX / name
        path.write_bytes(payload)
        (FIX / (name + ".pgn")).write_bytes(roundtrip(path).encode())
    for name, source in [("empty-game", "empty.bin"), ("multi-game", "krabs.png")]:
        (FIX / f"pgn/{name}.pgn").write_bytes((FIX / (source + ".pgn")).read_bytes())
    manifest = {"python": platform.python_version(), "chess": chess.__version__,
                "files": records()}
    MANIFEST.write_bytes((json.dumps(manifest, indent=2) + "\n").encode())


def selftest(large):
    manifest = json.loads(MANIFEST.read_bytes())
    if manifest["chess"] != chess.__version__ or manifest["files"] != records():
        raise ValueError("Fixture hashes or chess version changed")
    for path in FIX.glob("*.pgn"):
        source = path.with_suffix("")
        compare(roundtrip(source), path.read_text("utf8"))
        if decoded(path.read_text("utf8")) != source.read_bytes():
            raise ValueError(f"Golden decode failed: {path}")
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "sample"
        for size in range(33):
            path.write_bytes(bytes(range(size)))
            roundtrip(path)
    for path in sorted(SAMPLES.iterdir()):
        if path.is_file() and (large or path.stat().st_size <= 10000):
            print("Checking", path.name, flush=True)
            roundtrip(path)
    print("OK")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("encode", "decode", "compare"):
        sub = commands.add_parser(name)
        sub.add_argument("input", type=Path)
        sub.add_argument("second" if name == "compare" else "output", type=Path)
    commands.add_parser("generate", help="refresh payloads, PGNs and hashes")
    commands.add_parser("selftest").add_argument(
        "--large", action="store_true", help="include all large legacy media")
    args = parser.parse_args()
    if chess.__version__ != "2.0.0":
        parser.error("Install tools/requirements-oracle.txt")
    if args.command == "generate":
        generate()
    elif args.command == "selftest":
        selftest(args.large)
    elif args.command == "compare":
        compare(args.input.read_text("utf8"), args.second.read_text("utf8"))
    else:
        if args.input.resolve() == args.output.resolve():
            parser.error("Input and output must differ")
        data = (encoded(args.input).encode() if args.command == "encode"
                else decoded(args.input.read_text("utf8")))
        with args.output.open("xb") as stream:
            stream.write(data)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
