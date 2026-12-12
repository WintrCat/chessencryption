#![no_main]
use libfuzzer_sys::fuzz_target;
use shachofen_core::{DecodeOptions, decode};
fuzz_target!(|data: &[u8]| {
    for strict_v0 in [false, true] {
        let options = DecodeOptions {
            strict_v0,
            ..Default::default()
        };
        let _ = decode(data, std::io::sink(), &options);
    }
});
