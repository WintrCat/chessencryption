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
