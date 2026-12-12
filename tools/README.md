# Format v0 oracle

Run from the repository root with Python 3.12.

```sh
python -m pip install -r tools/requirements-oracle.txt
python tools/oracle.py selftest
python tools/oracle.py encode legacy/test/test.txt example.pgn
python tools/oracle.py compare example.pgn tests/fixtures/test.txt.pgn
python tools/oracle.py decode example.pgn example.decoded
```

Outputs must be new files. Compare checks mainline UCI moves and game
boundaries, ignoring headers and formatting. Decode preserves legacy behavior,
including partial output on malformed input.

Selftest verifies the manifest, golden files, lengths 0–32 and samples up to
10,000 bytes. Use `selftest --large` to include all media. The reference keeps
whole files and games in memory, so the 40 MiB GIF can take hours and many GiB.

Use `generate` to refresh payloads, their PGNs and the manifest. Review changes
against Appendix A before committing. The six rule and malformed games in
`tests/fixtures/pgn` are fixed inputs. Fifty-move and threefold end one ply
before the threshold to test prospective claims. Truncated ends after four bits.

## Rust compatibility and resource checks

```sh
cargo build --locked --release
cargo build --locked --example rules
python tools/check_rules.py target/debug/examples/rules
python tools/differential.py target/release/shachofen --random 10000
python tools/measure.py target/release/shachofen --mib 100
cargo bench -p shachofen-core --bench codec
```

The position check plays 10,000 seeded legal lines of 1–60 plies plus
targeted draw and special-move scenarios. Differential tests compare game
boundaries and UCI moves, then cross-decode payloads. The optional random
cases are 1–24 bytes each. The resource script uses Linux RSS units and
temporary disk space for the PGN (allow about 16 times the payload size).

For sustained fuzzing, install nightly and cargo-fuzz, then run each target
with a seeded corpus. Run each command separately for the full duration.

```sh
rustup toolchain install nightly --profile minimal
cargo +nightly install cargo-fuzz --locked
for t in decode pgn; do
  mkdir -p "fuzz/corpus/$t"
  cp tests/fixtures/*.pgn tests/fixtures/pgn/*.pgn "fuzz/corpus/$t/"
  cargo +nightly fuzz run "$t" -- -max_total_time=86400
done
```

The manual Extended v0 checks workflow also offers six independent four-hour
jobs per target, a 1 GiB streaming test and a larger compatibility suite.

## Dependency checks

The extended workflow runs `cargo audit` and `cargo deny --locked check`.
Use the locked dependency graph when reviewing new licences and sources.
The current graph pulls two versions each of windows-sys and windows-link
through separate upstream packages. Keep duplicate warnings visible until
the upstream version requirements converge. Review the paths with
`cargo tree --locked --target all --duplicates`.

## Candidate verification

Run `python tools/check_candidate.py path/to/shachofen` with Python 3.12.
The script uses the standard library and runs the CLI as a subprocess.
It verifies the decoded payloads of all golden games, file round trips,
overwrite refusal and preservation after a failed forced replacement.
It also records the median and maximum time to the first stdout byte over
ten processes for each direction using the 895-byte PNG. These timings
include process startup. The candidate workflow tests the executable
extracted from the archive before uploading it.
