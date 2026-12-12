use crate::{
    Count, EncodeOptions, EncodeStats, Error, add,
    bits::BitReader,
    format::chunk_width,
    rules::{Rules, key, legal},
};
use cozy_chess::util::display_san_move;
use std::io::{BufReader, BufWriter, Read, Write};

pub fn encode(
    input: impl Read,
    output: impl Write,
    opts: &EncodeOptions,
) -> Result<EncodeStats, Error> {
    let mut src = BitReader::new(BufReader::new(input));
    let mut dst = Count(BufWriter::with_capacity(1 << 20, output), 0);
    let mut rules = Rules::default();
    let mut stats = EncodeStats::default();
    let mut ply = 0;
    let mut bits = 0;
    loop {
        let mut moves = legal(&rules.board);
        let terminal = ply > 0 && rules.terminal(&moves);
        let (index, n) = if terminal {
            (0, 0)
        } else {
            src.take_bits(chunk_width(moves.len() as u32) as u8)?
        };
        if ply == 0 {
            if stats.games > 0 {
                if n == 0 {
                    break;
                }
                writeln!(dst)?;
            }
            writeln!(
                dst,
                "[Event \"?\"]\n[Site \"?\"]\n[Date \"????.??.??\"]\n[Round \"?\"]\n[White \"?\"]\n[Black \"?\"]\n[Result \"*\"]\n"
            )?;
        }
        if n == 0 {
            writeln!(dst, "*")?;
            add(&mut stats.games, 1)?;
            if stats.games == 1 {
                dst.flush()?;
            }
            stats.bytes_out = dst.1;
            if let Some(cb) = opts.progress {
                cb(&stats)
            }
            if !terminal {
                break;
            }
            rules.reset();
            ply = 0;
            continue;
        }
        // Only the selected rank is needed, not a fully sorted list.
        let m = *moves
            .select_nth_unstable_by_key(index as usize, |&m| key(&rules.board, m))
            .1;
        if ply % 2 == 0 {
            write!(dst, "{}. ", ply / 2 + 1)?;
        }
        write!(
            dst,
            "{}{}",
            display_san_move(&rules.board, m),
            if ply % 10 == 9 { "\n" } else { " " }
        )?;
        rules.advance(m);
        ply += 1;
        add(&mut stats.moves, 1)?;
        bits += n;
        add(&mut stats.bytes_in, (bits / 8) as u64)?;
        bits %= 8;
    }
    dst.flush()?;
    Ok(stats)
}
