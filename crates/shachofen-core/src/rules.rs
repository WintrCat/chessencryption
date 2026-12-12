use arrayvec::ArrayVec;
use cozy_chess::{BitBoard, Board, File, Move, Piece::*, Square};

pub type Moves = ArrayVec<Move, 256>;
fn square(s: Square) -> u16 {
    (s.file() as u16) * 8 + s.rank() as u16
}
pub fn key(board: &Board, m: Move) -> u16 {
    let to = if board.colors(board.side_to_move()).has(m.to) {
        Square::new(
            if m.to.file() == File::A {
                File::C
            } else {
                File::G
            },
            m.to.rank(),
        )
    } else {
        m.to
    };
    let promo = match m.promotion {
        Some(Bishop) => 0,
        Some(Knight) => 1,
        Some(Queen) => 2,
        _ => 3,
    };
    (square(m.from) * 64 + square(to)) * 4 + promo
}
pub fn legal(b: &Board) -> Moves {
    let mut list = Moves::new();
    b.generate_moves(|moves| {
        list.extend(moves);
        false
    });
    debug_assert!(list.len() <= 218);
    list
}
fn insufficient(b: &Board) -> bool {
    if !(b.pieces(Pawn) | b.pieces(Rook) | b.pieces(Queen)).is_empty() {
        return false;
    }
    if !b.pieces(Knight).is_empty() {
        return b.occupied().len() <= 3;
    }
    let bishops = b.pieces(Bishop);
    let dark = BitBoard(0xaa55aa55aa55aa55);
    (bishops & dark).is_empty() || (bishops & !dark).is_empty()
}

#[derive(Default)]
pub struct Rules {
    pub board: Board,
    // A pawn move or capture makes every earlier position unreachable.
    history: Vec<Board>,
    repeated: bool,
    triple: bool,
}
impl Rules {
    pub fn reset(&mut self) {
        self.board = Board::default();
        self.history.clear();
        self.repeated = false;
        self.triple = false;
    }
    pub fn sorted(&self) -> Moves {
        let mut list = legal(&self.board);
        list.sort_unstable_by_key(|&m| key(&self.board, m));
        list
    }
    pub(crate) fn advance(&mut self, m: Move) {
        let before = self.board.clone();
        self.board.play_unchecked(m);
        if self.board.halfmove_clock() == 0 {
            self.history.clear();
            self.repeated = false;
            self.triple = false;
        } else {
            self.history.push(before);
            let count = self
                .history
                .iter()
                .filter(|b| b.same_position(&self.board))
                .count();
            self.repeated |= count >= 1;
            self.triple = count >= 2;
        }
    }
    pub fn push(&mut self, m: Move) -> Result<(), crate::Error> {
        if !self.board.is_legal(m) {
            return Err(crate::Error::Illegal(m.to_string()));
        }
        self.advance(m);
        Ok(())
    }
    pub fn terminal(&self, moves: &[Move]) -> bool {
        let b = &self.board;
        if moves.len() <= 1 || insufficient(b) || self.triple || b.halfmove_clock() >= 100 {
            return true;
        }
        if !self.repeated && b.halfmove_clock() < 99 {
            return false;
        }
        moves.iter().any(|&m| {
            let mut next = b.clone();
            next.play_unchecked(m);
            if next.halfmove_clock() >= 100 && next.generate_moves(|_| true) {
                return true;
            }
            self.repeated
                && next.halfmove_clock() != 0
                && self
                    .history
                    .iter()
                    .filter(|p| p.same_position(&next))
                    .nth(1)
                    .is_some()
        })
    }
}

/// Rank a move by counting earlier UCI strings, expanding only its source.
pub(crate) fn rank(board: &Board, target: Move) -> Option<(u8, u32)> {
    let mut count = 0;
    let mut index = 0;
    let mut found = false;
    let target_key = key(board, target);
    board.generate_moves(|group| {
        let n = group.len() as u32;
        count += n;
        if square(group.from) < square(target.from) {
            index += n as u8;
        } else if group.from == target.from {
            for m in group {
                found |= m == target;
                index += u8::from(key(board, m) < target_key);
            }
        }
        false
    });
    found.then_some((index, count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cozy_chess::util::display_uci_move;

    #[test]
    fn ranks_match_uci_in_special_positions() {
        for fen in [
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "4k3/P7/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
        ] {
            let b: Board = fen.parse().unwrap();
            let mut list = legal(&b);
            list.sort_by_key(|&m| display_uci_move(&b, m).to_string());
            for (i, &m) in list.iter().enumerate() {
                assert_eq!(rank(&b, m), Some((i as u8, list.len() as u32)));
            }
        }
    }

    #[test]
    fn material_and_terminal_states() {
        for (fen, expected) in [
            ("4k1n1/8/8/8/8/8/8/4K1N1 w - - 0 1", false),
            ("4k3/8/8/8/8/8/8/4K1N1 w - - 0 1", true),
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", true),
            ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", true),
        ] {
            let rules = Rules {
                board: fen.parse().unwrap(),
                ..Default::default()
            };
            assert_eq!(rules.terminal(&rules.sorted()), expected);
        }
    }
}
