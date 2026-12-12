#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    let _ = shachofen_core::pgn::parse(data, |_| Ok(()));
});
