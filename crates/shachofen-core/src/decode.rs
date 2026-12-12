use crate::{
    Count, DecodeOptions, DecodeStats, Error, add,
    bits::BitWriter,
    format::chunk_width,
    pgn::{self, Event},
    rules::{key, legal},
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
    let mut board = Board::default();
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
    stats.bytes_in = pgn::parse(input, |event| {
        match event {
            Event::Start => {
                emit(pending.take(), false, &mut dst)?;
                board = Board::default();
            }
            Event::Move(san) => {
                let m = parse_san_move(&board, san).map_err(|_| Error::Illegal(san.into()))?;
                let moves = legal(&board);
                if !moves.contains(&m) {
                    return Err(Error::Illegal(san.into()));
                }
                let target = key(&board, m);
                let index = moves
                    .iter()
                    .filter(|&&other| key(&board, other) < target)
                    .count() as u8;
                emit(
                    pending.replace((index, chunk_width(moves.len() as u32) as u8)),
                    false,
                    &mut dst,
                )?;
                board.play_unchecked(m);
                add(&mut stats.moves, 1)?;
            }
            Event::End => {
                add(&mut stats.games, 1)?;
                stats.bytes_out = dst.1;
                if let Some(cb) = opts.progress {
                    cb(&stats)
                }
            }
        }
        Ok(())
    })?;
    emit(pending, true, &mut dst)?;
    dst.flush()?;
    stats.bytes_out = dst.1;
    Ok(stats)
}
