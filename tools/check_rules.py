"""Compare complete sorted legal lists and draw predicates after every ply."""
import argparse
import random
import subprocess
from oracle import FIX, get_pgn_games, chess

parser = argparse.ArgumentParser()
parser.add_argument("binary")
parser.add_argument("--games", type=int, default=10000)
args = parser.parse_args()
rng = random.Random(217)
games = []
expected = []


def position(board):
    moves = sorted(board.legal_moves, key=lambda m: m.uci())
    terminal = len(moves) <= 1 or board.is_insufficient_material() or board.can_claim_draw()
    expected.append(" ".join([str(int(terminal)), *(m.uci() for m in moves)]))
    return [] if terminal else moves


def check():
    result = subprocess.run([args.binary], text=True, capture_output=True,
                            input="\n".join(games) + "\n", check=True)
    for i, (actual, wanted) in enumerate(zip(result.stdout.splitlines(), expected, strict=True)):
        if actual != wanted:
            raise ValueError(f"position {i}: {actual} != {wanted}")
    games.clear()
    expected.clear()


for name in ("castling-promotion", "fifty-move", "insufficient", "threefold"):
    board = chess.Board()
    position(board)
    for move in get_pgn_games((FIX / f"pgn/{name}.pgn").read_text())[0].mainline_moves():
        board.push(move)
        position(board)
    games.append(" ".join(m.uci() for m in board.move_stack))
check()
for game in range(args.games):
    board = chess.Board()
    moves = position(board)
    for _ in range(rng.randint(1, 60)):
        if not moves:
            break
        board.push(rng.choice(moves))
        moves = position(board)
    games.append(" ".join(m.uci() for m in board.move_stack))
    if len(games) == 100:
        check()
if games:
    check()
print(args.games, "random games OK")
