use crate::{
    Count, DecodeOptions, DecodeStats, Error, add,
    bits::BitWriter,
    format::chunk_width,
    pgn::{self, Event},
    rules::rank,
};
use cozy_chess::{Board, util::parse_san_move};
use std::io::{BufWriter, Read, Write};

pub fn decode(
    input: impl Read,
    output: impl Write,
    opts: &DecodeOptions,
) -> Result<DecodeStats, Error> {
    let mut dst = Count(BufWriter::with_capacity(1 << 20, output), 0);
    let mut bits = BitWriter::new(Vec::new());

    let mut stats = DecodeStats::default();
    let mut pending = None;
    // Legacy flushes only when a whole move lands on a byte boundary.
    let mut emit = |pending: Option<(u8, u8)>,
                    last: bool,
                    dst: &mut Count<BufWriter<_>>|
     -> Result<(), Error> {
        if let Some((index, width)) = pending {
            let mut n = if last {
                width.min(bits.remaining())
            } else {
                width
            };
            if opts.strict_v0 {
                n = n.max(1).max(8 - index.leading_zeros() as u8);
            }
            if (index as u16) >= 1 << n {
                return Err(Error::Invalid("move index outside v0 alphabet"));
            }
            bits.push(index, n)?;
            if !opts.strict_v0 || bits.remaining() == 8 {
                dst.write_all(&bits.output)?;
                bits.output.clear();
            } else if bits.output.len() > 1 << 20 {
                return Err(Error::Invalid("excessive unaligned stream"));
            }
        }
        if last && !opts.strict_v0 && bits.remaining() != 8 {
            return Err(Error::Invalid("incomplete final byte"));
        }
        Ok(())
    };
    // Each batch contains whole games. Only the ordered writer knows
    // which move is last and how many bits of it belong to the stream.
    let mut batch = Vec::<Game>::new();
    let mut count = 0;
    let mut first = true;
    let mut pool = None;
    let mut consume = |games: &mut Vec<Game>| -> Result<(), Error> {
        if games.len() >= 16 {
            if pool.is_none() {
                let threads = std::thread::available_parallelism()
                    .map_or(1, usize::from)
                    .min(6);
                pool = Some(
                    rayon::ThreadPoolBuilder::new()
                        .num_threads(threads)
                        .build()
                        .map_err(std::io::Error::other)?,
                );
            }
            if let Some(workers) = &pool {
                workers.install(|| games.par_iter_mut().for_each(Game::replay));
            }
        } else {
            games.iter_mut().for_each(Game::replay);
        }
        for game in games.drain(..) {
            if let Some(err) = game.error {
                return Err(err);
            }
            emit(pending.take(), false, &mut dst)?;
            for item in game.ranks {
                emit(pending.replace(item), false, &mut dst)?;
                add(&mut stats.moves, 1)?;
            }
            add(&mut stats.games, 1)?;
            if stats.games == 1 {
                dst.flush()?;
            }
            stats.bytes_out = dst.1;
            if let Some(cb) = opts.progress {
                cb(&stats)
            }
        }
        Ok(())
    };
    let bytes_in = pgn::parse(input, |event| {
        match event {
            Event::Start => batch.push(Game::default()),
            Event::Move(san) => {
                let game = batch
                    .last_mut()
                    .ok_or(Error::Invalid("move outside game"))?;
                if game.moves.len() >= 32768 {
                    return Err(Error::Invalid("game too long"));
                }
                game.moves
                    .push(ArrayString::from(san).map_err(|_| Error::Invalid("long SAN"))?);
                count += 1;
            }
            Event::End => {
                if first || batch.len() >= 256 || count >= 32768 {
                    consume(&mut batch)?;
                    first = false;
                    count = 0;
                }
            }
        }
        Ok(())
    })?;
    consume(&mut batch)?;
    stats.bytes_in = bytes_in;
    emit(pending, true, &mut dst)?;
    dst.flush()?;
    stats.bytes_out = dst.1;
    Ok(stats)
}

use arrayvec::ArrayString;
use rayon::prelude::*;

#[derive(Default)]
struct Game {
    moves: Vec<ArrayString<12>>,
    ranks: Vec<(u8, u8)>,
    error: Option<Error>,
}
impl Game {
    fn replay(&mut self) {
        let mut board = Board::default();
        self.ranks.reserve(self.moves.len());
        for san in &self.moves {
            let Some((m, index, count)) = parse_san_move(&board, san)
                .ok()
                .and_then(|m| rank(&board, m).map(|(i, n)| (m, i, n)))
            else {
                self.error = Some(Error::Illegal(san.to_string()));
                return;
            };
            self.ranks.push((index, chunk_width(count) as u8));
            board.play_unchecked(m);
        }
    }
}
