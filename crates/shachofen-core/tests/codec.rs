use proptest::prelude::*;
use shachofen_core::{decode, encode, format::chunk_width};
#[test]
fn widths() {
    for n in 0..=218 {
        let k = chunk_width(n);
        assert!(n == 0 || ((1 << k) <= n && n < 2 << k));
    }
}
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn c1_roundtrip(data in prop::collection::vec(any::<u8>(), 0..512)) {
        let mut pgn = Vec::new();
        let mut out = Vec::new();
        let enc = encode(&data[..], &mut pgn, &Default::default())?;
        let dec = decode(&pgn[..], &mut out, &Default::default())?;
        prop_assert_eq!(enc.games, dec.games);
        prop_assert_eq!(enc.moves, dec.moves);
        prop_assert_eq!(enc.bytes_out, pgn.len() as u64);
        prop_assert_eq!(dec.bytes_in, enc.bytes_out);
        prop_assert_eq!(enc.bytes_in, dec.bytes_out);
        prop_assert_eq!(out, data);
    }
}

#[test]
fn parallel_batches_preserve_game_order_and_final_width() {
    let data: Vec<u8> = (0..4096).map(|i| (i * 137) as u8).collect();
    let mut pgn = Vec::new();
    let stats = encode(&data[..], &mut pgn, &Default::default()).unwrap();
    assert!(stats.games > 16);
    let mut out = Vec::new();
    decode(&pgn[..], &mut out, &Default::default()).unwrap();
    assert_eq!(data, out);
}

#[test]
fn rejects_oversized_lines() {
    let bytes = vec![b' '; 65537];
    assert!(decode(&bytes[..], std::io::sink(), &Default::default()).is_err());
}

#[test]
fn tags_and_move_numbers() {
    use shachofen_core::pgn::parse;
    for text in [
        "[Event \"x\" \"y\"]\n*",
        "[Site \"unterminated\\\"]\n*",
        "0. a3 a5 *",
        "1... a3 a5 *",
        "1. a3 2... a5 *",
        "1. a3 a5 1. a4 *",
        "4294967296. a3 *",
    ] {
        assert!(parse(text.as_bytes(), |_| Ok(())).is_err(), "{text}");
    }
    let valid = "[Event \"a\\\"b\"]\r\n1.a3 1...a5 *\n\n1. a3 a5 *";
    assert!(parse(valid.as_bytes(), |_| Ok(())).is_ok());
}

#[test]
fn bit_io_retries_interrupts_and_reports_errors() {
    use shachofen_core::bits::{BitReader, BitWriter};
    use std::io::{self, ErrorKind, Read, Write};
    struct Stream(u8);
    impl Read for Stream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0 += 1;
            match self.0 {
                1 => Err(ErrorKind::Interrupted.into()),
                2 => {
                    buf[0] = 0xad;
                    Ok(1)
                }
                _ => Err(ErrorKind::BrokenPipe.into()),
            }
        }
    }
    impl Write for Stream {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(ErrorKind::WriteZero.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut r = BitReader::new(Stream(0));
    assert_eq!(r.take_bits(8).unwrap(), (0xad, 8));
    assert_eq!(r.take_bits(1).unwrap_err().kind(), ErrorKind::BrokenPipe);
    let mut w = BitWriter::new(Stream(0));
    assert_eq!(w.push(0, 8).unwrap_err().kind(), ErrorKind::WriteZero);
}
